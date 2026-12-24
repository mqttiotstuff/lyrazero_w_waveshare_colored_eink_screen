use crate::debug::{self, DebugHub, GuiCommand, GuiElement, GuiSnapshot, ScreenshotPng};
use crate::device;
use crate::prefs::{self, Preferences};
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use epd_studio::color::linear_to_srgb_u8;
use epd_studio::dither::DitherMethod;
use epd_studio::export::ppm_bytes;
use epd_studio::palette::{Ink, InkSource, LightView, Palette, INK_COUNT};
use epd_studio::pipeline::{
    detect_workflow, export_ppm_and_preview, process_fitted, Prepared, StudioSettings, Workflow,
};
use epd_studio::prep::{fit_source, load_rgb, resize_linear, FitMode, PrepSettings};
use epd_studio::score::auto_fit;
use epd_studio::{HEIGHT, WIDTH};
use image::imageops::FilterType;
use image::RgbImage;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

/// What the left side shows next to the panel preview.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LeftView {
    Fitted,
    Original,
    Target,
    PanelPhoto,
}

impl LeftView {
    const ALL: [LeftView; 4] = [
        LeftView::Fitted,
        LeftView::Original,
        LeftView::Target,
        LeftView::PanelPhoto,
    ];

    fn label(self) -> &'static str {
        match self {
            LeftView::Fitted => "Picture, fitted 800 x 480",
            LeftView::Original => "Original picture",
            LeftView::Target => "Closest colours the inks can reach",
            LeftView::PanelPhoto => "Photo of the real panel",
        }
    }
}

/// A picture drawn at the exact size it takes on the monitor. Shrinking averages
/// light, so the dots blend as they do for the eye in front of the panel.
#[derive(Default)]
struct Shown {
    image: Option<RgbImage>,
    texture: Option<TextureHandle>,
}

impl Shown {
    fn set(&mut self, image: RgbImage) {
        self.image = Some(image);
        self.texture = None;
    }

    fn show(&mut self, ui: &mut egui::Ui, name: &str, empty: &str) {
        let Some(image) = self.image.as_ref() else {
            ui.centered_and_justified(|ui| ui.label(empty));
            return;
        };
        let avail = ui.available_size() - egui::vec2(0.0, 8.0);
        let ppp = ui.ctx().pixels_per_point();
        let (w, h) = (image.width() as f32, image.height() as f32);
        let scale = (avail.x * ppp / w).min(avail.y * ppp / h).max(0.01);
        let size = [((w * scale) as usize).max(1), ((h * scale) as usize).max(1)];
        // Enlarging keeps the dots visible, so the picture is uploaded as it is.
        let pixels = if scale < 1.0 {
            size
        } else {
            [w as usize, h as usize]
        };
        let texture = match self.texture.take() {
            Some(texture) if texture.resolution() == pixels => texture,
            _ => {
                let small = resize_linear(
                    image,
                    pixels[0] as u32,
                    pixels[1] as u32,
                    FilterType::Triangle,
                );
                ui.ctx().load_texture(
                    name,
                    ColorImage::from_rgb(pixels, small.as_raw()),
                    TextureOptions::NEAREST,
                )
            }
        };
        let points = egui::vec2(size[0] as f32 / ppp, size[1] as f32 / ppp);
        ui.add(egui::Image::from_texture(&texture).fit_to_exact_size(points));
        self.texture = Some(texture);
    }
}

pub struct StudioApp {
    source: Option<RgbImage>,
    source_path: Option<PathBuf>,
    palette: Palette,
    settings: StudioSettings,
    prepared: Option<Prepared>,
    /// Fitted picture and the settings that produced it. Resizing a phone photo is
    /// the slowest step, so it is not repeated for each slider move.
    fitted: Option<(PrepSettings, RgbImage)>,
    panel_photo: Option<RgbImage>,
    left: Shown,
    right: Shown,
    left_view: LeftView,
    light: LightView,
    status: String,
    dirty: bool,
    debug: DebugHub,
    frame: u64,
    prefs: Preferences,
    /// Answer of the device, while a picture is being sent.
    sending: Option<Receiver<Result<String, String>>>,
    ctx: egui::Context,
}

impl StudioApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        let debug = DebugHub::new();
        if let Err(err) = debug::start_server(debug.clone()) {
            eprintln!("studio debug socket: {err}");
        }
        let (prefs, prefs_error) = match Preferences::load() {
            Ok(prefs) => (prefs, None),
            Err(err) => (Preferences::default(), Some(err)),
        };
        let mut app = Self {
            source: None,
            source_path: None,
            palette: load_default_palette(),
            settings: StudioSettings::default(),
            prepared: None,
            fitted: None,
            panel_photo: None,
            left: Shown::default(),
            right: Shown::default(),
            left_view: LeftView::Fitted,
            light: LightView::Eye,
            status: "Open a designed image or a photograph.".to_string(),
            dirty: false,
            debug,
            frame: 0,
            prefs,
            sending: None,
            ctx: cc.egui_ctx.clone(),
        };
        if let Some(demo) = find_demo() {
            let _ = app.load_picture(&demo);
        }
        if let Some(err) = prefs_error {
            app.status = err;
        }
        app
    }

    /// Open a picture chosen by the user, and remember its folder.
    fn open_path(&mut self, path: &Path) -> Result<(), String> {
        self.load_picture(path)?;
        let folder = std::path::absolute(path)
            .ok()
            .and_then(|path| path.parent().map(Path::to_path_buf));
        if folder.is_some() && folder != self.prefs.last_folder {
            self.prefs.last_folder = folder;
            self.save_prefs();
        }
        Ok(())
    }

    fn save_prefs(&mut self) {
        if let Err(err) = self.prefs.save() {
            self.status = err;
        }
    }

    fn load_picture(&mut self, path: &Path) -> Result<(), String> {
        let img = load_rgb(path).inspect_err(|err| self.status = err.clone())?;
        let workflow = detect_workflow(&img, &self.settings.prep);
        self.settings.workflow = workflow;
        self.settings.prep.fit = match workflow {
            Workflow::Designed => FitMode::Contain,
            Workflow::Photograph => FitMode::Cover,
        };
        self.source = Some(img);
        self.fitted = None;
        self.source_path = Some(path.to_path_buf());
        self.dirty = true;
        match workflow {
            Workflow::Designed => {
                self.status = format!("Loaded {} as a designed image.", path.display());
            }
            Workflow::Photograph => {
                self.run_auto_fit();
                self.status = format!(
                    "Loaded {} as a photograph and fitted its tones.",
                    path.display()
                );
            }
        }
        Ok(())
    }

    fn fitted(&mut self) -> Option<RgbImage> {
        let src = self.source.as_ref()?;
        let prep = &self.settings.prep;
        let current = self.fitted.as_ref().is_some_and(|(used, _)| {
            used.fit == prep.fit && used.rotate_portrait == prep.rotate_portrait
        });
        if !current {
            self.fitted = Some((prep.clone(), fit_source(src, prep)));
        }
        self.fitted.as_ref().map(|(_, img)| img.clone())
    }

    fn run_auto_fit(&mut self) {
        let Some(fitted) = self.fitted() else {
            self.status = "Open a picture first.".to_string();
            return;
        };
        let (prep, shadows) = auto_fit(&fitted, &self.palette, &self.settings.prep);
        self.settings.prep = prep;
        self.settings.dither.shadows = shadows;
        self.status = "Auto fit: tones set to the closest result.".to_string();
        self.dirty = true;
    }

    fn reset_photograph(&mut self) {
        self.settings.prep = PrepSettings {
            fit: self.settings.prep.fit,
            rotate_portrait: self.settings.prep.rotate_portrait,
            ..PrepSettings::default()
        };
        self.settings.dither = Default::default();
        self.dirty = true;
    }

    fn open_panel_photo(&mut self, path: &Path) -> Result<(), String> {
        let img = load_rgb(path).inspect_err(|err| self.status = err.clone())?;
        // The panel is wider than high, so a portrait photo holds it on its side.
        let img = if img.height() > img.width() {
            image::imageops::rotate270(&img)
        } else {
            img
        };
        // Enough for any monitor, and quick to redraw.
        let scale = (1600.0 / img.width() as f32).min(1.0);
        self.panel_photo = Some(resize_linear(
            &img,
            (img.width() as f32 * scale) as u32,
            (img.height() as f32 * scale) as u32,
            FilterType::Triangle,
        ));
        self.left_view = LeftView::PanelPhoto;
        self.light = LightView::Photo;
        self.status = format!("Comparing with the panel photo {}.", path.display());
        self.dirty = true;
        Ok(())
    }

    fn turn_panel_photo(&mut self) {
        if let Some(photo) = self.panel_photo.as_mut() {
            *photo = image::imageops::rotate180(photo);
            self.dirty = true;
        }
    }

    fn recompute(&mut self) {
        let Some(fitted) = self.fitted() else {
            return;
        };
        let prepared = process_fitted(fitted, &self.palette, &self.settings);
        self.right
            .set(prepared.result.preview(&self.palette, self.light));
        let left = match self.left_view {
            LeftView::Fitted => Some(prepared.source_fitted.clone()),
            LeftView::Original => self.source.clone(),
            LeftView::Target => Some(match &prepared.target {
                Some(target) => RgbImage::from_fn(WIDTH, HEIGHT, |x, y| {
                    image::Rgb(linear_to_srgb_u8(target[(y * WIDTH + x) as usize]))
                }),
                None => prepared.result.preview(&self.palette, LightView::Eye),
            }),
            LeftView::PanelPhoto => self.panel_photo.clone(),
        };
        match left {
            Some(image) => self.left.set(image),
            None => self.left = Shown::default(),
        }
        self.prepared = Some(prepared);
        self.dirty = false;
    }

    /// Closeness of the current result, for photographs only.
    fn score(&self) -> Option<epd_studio::score::Score> {
        self.prepared
            .as_ref()
            .filter(|p| p.workflow == Workflow::Photograph)
            .map(|p| p.score)
    }

    fn export_ppm(&mut self) {
        if self.prepared.is_none() {
            self.status = "Nothing to export yet.".to_string();
            return;
        }
        let default_name = self
            .source_path
            .as_ref()
            .and_then(|p| p.file_stem())
            .and_then(|s| s.to_str())
            .unwrap_or("panel");
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name(format!("{default_name}_800x480.ppm"))
            .add_filter("PPM", &["ppm"])
            .save_file()
        {
            let preview = path.with_extension("preview.png");
            self.export_to(&path, Some(&preview));
        }
    }

    fn export_to(&mut self, ppm: &Path, preview: Option<&Path>) {
        let Some(prepared) = self.prepared.as_ref() else {
            self.status = "Nothing to export yet.".to_string();
            return;
        };
        match export_ppm_and_preview(prepared, &self.palette, self.light, ppm, preview) {
            Ok(()) => {
                self.status = if let Some(preview) = preview {
                    format!(
                        "Wrote {} for the panel, and its preview {}.",
                        ppm.display(),
                        preview.display()
                    )
                } else {
                    format!("Wrote {} for the panel.", ppm.display())
                };
            }
            Err(err) => self.status = err,
        }
    }

    fn send_to_device(&mut self) {
        if self.sending.is_some() {
            self.status = "A picture is already being sent.".to_string();
            return;
        }
        let Some(prepared) = self.prepared.as_ref() else {
            self.status = "Nothing to send yet.".to_string();
            return;
        };
        let request = device::endpoint(&self.prefs.device_url)
            .and_then(|url| Ok((url, ppm_bytes(&prepared.result.device)?)));
        let (url, ppm) = match request {
            Ok(request) => request,
            Err(err) => {
                self.status = err;
                return;
            }
        };
        self.status = format!("Sending to {url}. The refresh takes about 35 s.");
        let (answer, receiver) = mpsc::channel();
        self.sending = Some(receiver);
        let ctx = self.ctx.clone();
        thread::spawn(move || {
            let _ = answer.send(device::send_ppm(&url, &ppm));
            ctx.request_repaint();
        });
    }

    fn poll_sending(&mut self) {
        let Some(receiver) = &self.sending else {
            return;
        };
        self.status = match receiver.try_recv() {
            Ok(Ok(text)) => format!("Device: {text}"),
            Ok(Err(err)) => err,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => "Sending stopped unexpectedly.".to_string(),
        };
        self.sending = None;
    }

    fn set_workflow(&mut self, workflow: Workflow) {
        if self.settings.workflow != workflow {
            self.settings.workflow = workflow;
            self.dirty = true;
            self.status = workflow.summary().to_string();
        }
    }
}

impl eframe::App for StudioApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_sending();
        self.poll_debug(&ctx);
        if self.dirty {
            self.recompute();
        }

        if let Some(path) =
            ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()))
        {
            let _ = self.open_path(&path);
        }

        egui::Panel::top("toolbar").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("E-Paper studio");
                ui.separator();
                if ui.button("Open picture").clicked() {
                    let mut dialog = rfd::FileDialog::new().add_filter(
                        "Images",
                        &["png", "jpg", "jpeg", "bmp", "ppm", "webp", "gif"],
                    );
                    if let Some(folder) = self.prefs.last_folder.as_ref().filter(|f| f.is_dir()) {
                        dialog = dialog.set_directory(folder);
                    }
                    if let Some(path) = dialog.pick_file() {
                        let _ = self.open_path(&path);
                    }
                }
                if ui.button("Export PPM for the panel").clicked() {
                    self.export_ppm();
                }
                if ui
                    .add_enabled(self.sending.is_none(), egui::Button::new("Send to device"))
                    .clicked()
                {
                    self.send_to_device();
                }
                if self.sending.is_some() {
                    ui.spinner();
                }
                ui.separator();
                ui.label(&self.status);
            });
        });

        egui::Panel::left("controls")
            .default_size(400.0)
            .min_size(360.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.heading("Two questions");
                    ui.label("Choose the job that matches the picture.");
                    ui.add_space(4.0);

                    workflow_choice(
                        ui,
                        self.settings.workflow,
                        Workflow::Designed,
                        "1. Designed image",
                        "See what a drawing such as demo.png will look like on the real panel.",
                        &mut |w| self.set_workflow(w),
                    );
                    ui.add_space(4.0);
                    workflow_choice(
                        ui,
                        self.settings.workflow,
                        Workflow::Photograph,
                        "2. Photograph",
                        "Find the dots that bring the panel closest to a picture, then write the file to send.",
                        &mut |w| self.set_workflow(w),
                    );

                    ui.add_space(10.0);
                    match self.settings.workflow {
                        Workflow::Designed => designed_controls(ui, self),
                        Workflow::Photograph => photograph_controls(ui, self),
                    }

                    ui.add_space(10.0);
                    device_controls(ui, self);

                    ui.add_space(10.0);
                    view_controls(ui, self);

                    ui.add_space(10.0);
                    palette_controls(ui, self);
                });
            });

        egui::CentralPanel::default().show(ui, |ui| {
            ui.columns(2, |cols| {
                cols[0].vertical_centered(|ui| ui.strong(self.left_view.label()));
                self.left.show(
                    &mut cols[0],
                    "left",
                    "Load a photo of the panel to compare.",
                );
                cols[1].vertical_centered(|ui| ui.strong(right_title(self.light)));
                self.right.show(&mut cols[1], "right", "No picture");
            });
        });

        self.frame = self.frame.saturating_add(1);
        self.debug.publish_snapshot(self.snapshot(ui.ctx()));
        if self.debug.take_screenshot_request() {
            let hub = self.debug.clone();
            ctx.request_screenshot(move |image| match encode_png(&image) {
                Ok(png) => hub.store_screenshot(png),
                Err(err) => hub.store_screenshot_error(err),
            });
            ctx.request_repaint();
        }
    }
}

impl StudioApp {
    fn poll_debug(&mut self, ctx: &egui::Context) {
        let wake_ctx = ctx.clone();
        self.debug.set_waker(move || wake_ctx.request_repaint());
        while let Some((id, command)) = self.debug.take_next_command() {
            let result = self.apply_command(command);
            self.debug.finish_command(id, result);
        }
    }

    fn apply_command(&mut self, command: GuiCommand) -> Result<Value, String> {
        match command {
            GuiCommand::OpenPath { path } => {
                self.open_path(&path)?;
                self.recompute();
                Ok(json!({ "opened": path, "status": self.status }))
            }
            GuiCommand::ExportPpm { ppm, preview } => {
                if self.dirty {
                    self.recompute();
                }
                self.export_to(&ppm, preview.as_deref());
                if self.status.starts_with("Wrote ") {
                    Ok(json!({ "ppm": ppm, "preview": preview, "status": self.status }))
                } else {
                    Err(self.status.clone())
                }
            }
            GuiCommand::LoadPalette { path } => match Palette::load_json(&path) {
                Ok(palette) => {
                    self.palette = palette;
                    self.dirty = true;
                    self.recompute();
                    self.status = format!("Loaded palette {}", path.display());
                    Ok(json!({ "status": self.status }))
                }
                Err(err) => Err(err),
            },
            GuiCommand::SavePalette { path } => match self.palette.save_json(&path) {
                Ok(()) => {
                    self.status = format!("Saved {}", path.display());
                    Ok(json!({ "status": self.status }))
                }
                Err(err) => Err(err),
            },
            GuiCommand::Activate { id, value } => self.activate(&id, value),
        }
    }

    fn activate(&mut self, id: &str, value: Option<Value>) -> Result<Value, String> {
        match id {
            "workflow.designed" => self.set_workflow(Workflow::Designed),
            "workflow.photograph" => self.set_workflow(Workflow::Photograph),
            "open_picture" => {
                let path = path_value(value)?;
                return self.apply_command(GuiCommand::OpenPath { path });
            }
            "export_ppm" => {
                let path = path_value(value)?;
                let preview = path.with_extension("preview.png");
                return self.apply_command(GuiCommand::ExportPpm {
                    ppm: path,
                    preview: Some(preview),
                });
            }
            "send_to_device" => {
                if self.dirty {
                    self.recompute();
                }
                self.send_to_device();
                if self.sending.is_none() {
                    return Err(self.status.clone());
                }
            }
            "device_url" => {
                self.prefs.device_url = string_value(value)?;
                self.save_prefs();
            }
            "fit" => {
                self.settings.prep.fit = parse_fit(value)?;
                self.dirty = true;
            }
            "rotate_portrait" => {
                self.settings.prep.rotate_portrait =
                    bool_or_toggle(value, self.settings.prep.rotate_portrait)?;
                self.dirty = true;
            }
            "left_view" => {
                self.left_view = parse_left_view(value)?;
                self.dirty = true;
            }
            "light_view" => {
                self.light = parse_light(value)?;
                self.dirty = true;
            }
            "ink_source" => {
                let source = match string_value(value)?.as_str() {
                    "datasheet" => InkSource::Datasheet,
                    "photo" => InkSource::Photo,
                    other => {
                        return Err(format!(
                            "unknown ink source {other}: use datasheet or photo"
                        ))
                    }
                };
                self.palette = self.palette.with_source(source);
                self.dirty = true;
            }
            "open_panel_photo" => {
                let path = path_value(value)?;
                self.open_panel_photo(&path)?;
            }
            "turn_panel_photo" => self.turn_panel_photo(),
            "auto_fit" => self.run_auto_fit(),
            "brightness" => {
                self.settings.prep.brightness = f32_value(value, -0.4, 0.4)?;
                self.dirty = true;
            }
            "contrast" => {
                self.settings.prep.contrast = f32_value(value, 0.5, 2.0)?;
                self.dirty = true;
            }
            "saturation" => {
                self.settings.prep.saturation = f32_value(value, 0.0, 2.0)?;
                self.dirty = true;
            }
            "gamma" => {
                self.settings.prep.gamma = f32_value(value, 0.4, 2.2)?;
                self.dirty = true;
            }
            "sharpen" => {
                self.settings.prep.sharpen = f32_value(value, 0.0, 1.5)?;
                self.dirty = true;
            }
            "dither.method" => {
                self.settings.dither.method = parse_method(value)?;
                self.dirty = true;
            }
            "dither.serpentine" => {
                self.settings.dither.serpentine =
                    bool_or_toggle(value, self.settings.dither.serpentine)?;
                self.dirty = true;
            }
            "dither.shadows" => {
                self.settings.dither.shadows = f32_value(value, 0.0, 1.0)?;
                self.dirty = true;
            }
            "dither.error_strength" => {
                self.settings.dither.error_strength = f32_value(value, 0.0, 1.0)?;
                self.dirty = true;
            }
            "reset_photograph" => self.reset_photograph(),
            "reset_palette" => {
                self.palette = Palette::default();
                self.dirty = true;
            }
            "load_palette" => {
                let path = path_value(value)?;
                return self.apply_command(GuiCommand::LoadPalette { path });
            }
            "save_palette" => {
                let path = path_value(value)?;
                return self.apply_command(GuiCommand::SavePalette { path });
            }
            other if other.starts_with("palette.") => {
                let name = other.trim_start_matches("palette.");
                let index = Ink::ALL
                    .iter()
                    .position(|ink| ink.name().eq_ignore_ascii_case(name))
                    .ok_or_else(|| format!("unknown palette ink {name}"))?;
                let rgb = rgb_value(value)?;
                let mut photo = self.palette.photo;
                photo[index] = rgb;
                self.palette = self.palette.with_photo(photo);
                self.dirty = true;
            }
            other => return Err(format!("unknown element {other}")),
        }
        if self.dirty {
            self.recompute();
        }
        Ok(json!({
            "id": id,
            "status": self.status,
            "workflow": workflow_id(self.settings.workflow),
        }))
    }

    fn snapshot(&self, ctx: &egui::Context) -> GuiSnapshot {
        let photo = self.settings.workflow == Workflow::Photograph;
        GuiSnapshot {
            status: self.status.clone(),
            workflow: workflow_id(self.settings.workflow).to_string(),
            source_path: self
                .source_path
                .as_ref()
                .map(|path| path.display().to_string()),
            fit: fit_id(self.settings.prep.fit).to_string(),
            rotate_portrait: self.settings.prep.rotate_portrait,
            left_view: left_view_id(self.left_view).to_string(),
            dirty: self.dirty,
            has_preview: self.right.image.is_some(),
            left_title: self.left_view.label().to_string(),
            right_title: right_title(self.light).to_string(),
            brightness: self.settings.prep.brightness,
            contrast: self.settings.prep.contrast,
            saturation: self.settings.prep.saturation,
            gamma: self.settings.prep.gamma,
            sharpen: self.settings.prep.sharpen,
            dither_method: method_id(self.settings.dither.method).to_string(),
            serpentine: self.settings.dither.serpentine,
            shadows: self.settings.dither.shadows,
            error_strength: self.settings.dither.error_strength,
            light_view: light_id(self.light).to_string(),
            ink_source: ink_source_id(self.palette.source).to_string(),
            colour_distance: self.score().map(|s| s.colour),
            detail_kept: self.score().map(|s| s.detail),
            window: [ctx.content_rect().width(), ctx.content_rect().height()],
            pixels_per_point: ctx.pixels_per_point(),
            frame: self.frame,
            elements: self.elements(photo),
        }
    }

    fn elements(&self, photo: bool) -> Vec<GuiElement> {
        let mut elements = vec![
            element(
                "workflow.designed",
                "radio",
                "1. Designed image",
                true,
                json!(self.settings.workflow == Workflow::Designed),
            ),
            element(
                "workflow.photograph",
                "radio",
                "2. Photograph",
                true,
                json!(self.settings.workflow == Workflow::Photograph),
            ),
            element("open_picture", "button", "Open picture", true, json!(null)),
            element(
                "export_ppm",
                "button",
                "Export PPM for the panel",
                true,
                json!(null),
            ),
            element(
                "send_to_device",
                "button",
                "Send to device",
                true,
                json!(null),
            ),
            element(
                "device_url",
                "text",
                "Device URL",
                true,
                json!(self.prefs.device_url),
            ),
            element(
                "fit",
                "combo",
                "Fit",
                true,
                json!(fit_id(self.settings.prep.fit)),
            ),
            element(
                "rotate_portrait",
                "checkbox",
                "Rotate portrait pictures",
                true,
                json!(self.settings.prep.rotate_portrait),
            ),
            element(
                "left_view",
                "combo",
                "Left side",
                true,
                json!(left_view_id(self.left_view)),
            ),
            element(
                "light_view",
                "combo",
                "Light",
                true,
                json!(light_id(self.light)),
            ),
            element(
                "open_panel_photo",
                "button",
                "Load panel photo",
                true,
                json!(null),
            ),
            element(
                "turn_panel_photo",
                "button",
                "Turn panel photo",
                self.panel_photo.is_some(),
                json!(null),
            ),
            element(
                "ink_source",
                "combo",
                "Ink values",
                true,
                json!(ink_source_id(self.palette.source)),
            ),
            element("auto_fit", "button", "Auto fit", photo, json!(null)),
            element(
                "brightness",
                "slider",
                "Brightness",
                photo,
                json!(self.settings.prep.brightness),
            ),
            element(
                "contrast",
                "slider",
                "Contrast",
                photo,
                json!(self.settings.prep.contrast),
            ),
            element(
                "saturation",
                "slider",
                "Saturation",
                photo,
                json!(self.settings.prep.saturation),
            ),
            element(
                "gamma",
                "slider",
                "Gamma",
                photo,
                json!(self.settings.prep.gamma),
            ),
            element(
                "sharpen",
                "slider",
                "Sharpen",
                photo,
                json!(self.settings.prep.sharpen),
            ),
            element(
                "dither.method",
                "combo",
                "Method",
                photo,
                json!(method_id(self.settings.dither.method)),
            ),
            element(
                "dither.serpentine",
                "checkbox",
                "Serpentine scan",
                photo,
                json!(self.settings.dither.serpentine),
            ),
            element(
                "dither.shadows",
                "slider",
                "Shadow detail",
                photo,
                json!(self.settings.dither.shadows),
            ),
            element(
                "dither.error_strength",
                "slider",
                "Error strength",
                photo,
                json!(self.settings.dither.error_strength),
            ),
            element(
                "reset_photograph",
                "button",
                "Reset photograph defaults",
                photo,
                json!(null),
            ),
            element(
                "reset_palette",
                "button",
                "Reset palette",
                true,
                json!(null),
            ),
            element(
                "load_palette",
                "button",
                "Load palette JSON",
                true,
                json!(null),
            ),
            element(
                "save_palette",
                "button",
                "Save palette JSON",
                true,
                json!(null),
            ),
        ];
        for (i, ink) in Ink::ALL.iter().enumerate() {
            elements.push(element(
                &format!("palette.{}", ink.name().to_ascii_lowercase()),
                "color",
                ink.name(),
                true,
                json!(self.palette.photo[i]),
            ));
        }
        elements
    }
}

fn workflow_choice(
    ui: &mut egui::Ui,
    current: Workflow,
    workflow: Workflow,
    title: &str,
    body: &str,
    set_workflow: &mut impl FnMut(Workflow),
) {
    let selected = current == workflow;
    let fill = if selected {
        ui.visuals().selection.bg_fill
    } else {
        ui.visuals().widgets.inactive.bg_fill
    };
    egui::Frame::new()
        .fill(fill)
        .inner_margin(8.0)
        .corner_radius(4.0)
        .show(ui, |ui| {
            if ui.radio(selected, title).clicked() {
                set_workflow(workflow);
            }
            ui.label(body);
        });
}

fn designed_controls(ui: &mut egui::Ui, app: &mut StudioApp) {
    ui.heading("Designed image");
    ui.label(
        "Solid seven-colour artwork. No dithering. The right side shows each area in the real ink.",
    );
    ui.add_space(6.0);
    ui.strong("Fit to 800 x 480");
    fit_combo(ui, &mut app.settings.prep.fit, &mut app.dirty);
    ui.checkbox(
        &mut app.settings.prep.rotate_portrait,
        "Rotate portrait pictures",
    )
    .changed()
    .then(|| app.dirty = true);
    ui.add_space(6.0);
    ui.label("Export writes the PPM in driver colours. That file is what screen_sw sends to the panel. The preview PNG uses the light chosen below.");
}

fn photograph_controls(ui: &mut egui::Ui, app: &mut StudioApp) {
    ui.heading("Photograph");
    ui.label("Auto fit searches the tones that bring the panel closest to the picture. Adjust from there if you like.");
    ui.add_space(6.0);
    if ui.button("Auto fit").clicked() {
        app.run_auto_fit();
    }
    if let Some(score) = app.score() {
        ui.label(format!(
            "Colour distance {:.3} (0 is identical). Detail kept {:.0} %.",
            score.colour,
            score.detail * 100.0
        ));
    }
    ui.add_space(6.0);

    ui.strong("Fit");
    fit_combo(ui, &mut app.settings.prep.fit, &mut app.dirty);
    ui.checkbox(
        &mut app.settings.prep.rotate_portrait,
        "Rotate portrait pictures",
    )
    .changed()
    .then(|| app.dirty = true);

    ui.add_space(8.0);
    ui.strong("Tone");
    ui.label("The black ink still reflects light. More shadow detail keeps dark tones apart, but makes the picture paler.");
    slider(
        ui,
        "Shadow detail",
        &mut app.settings.dither.shadows,
        0.0..=1.0,
        &mut app.dirty,
    );
    slider(
        ui,
        "Brightness",
        &mut app.settings.prep.brightness,
        -0.4..=0.4,
        &mut app.dirty,
    );
    slider(
        ui,
        "Contrast",
        &mut app.settings.prep.contrast,
        0.5..=2.0,
        &mut app.dirty,
    );
    slider(
        ui,
        "Saturation",
        &mut app.settings.prep.saturation,
        0.0..=2.0,
        &mut app.dirty,
    );
    slider(
        ui,
        "Gamma",
        &mut app.settings.prep.gamma,
        0.4..=2.2,
        &mut app.dirty,
    );
    slider(
        ui,
        "Sharpen",
        &mut app.settings.prep.sharpen,
        0.0..=1.5,
        &mut app.dirty,
    );

    ui.add_space(8.0);
    ui.strong("Dither");
    egui::ComboBox::from_label("Method")
        .selected_text(app.settings.dither.method.label())
        .show_ui(ui, |ui| {
            for method in DitherMethod::ALL {
                if ui
                    .selectable_value(&mut app.settings.dither.method, method, method.label())
                    .changed()
                {
                    app.dirty = true;
                }
            }
        });
    ui.checkbox(&mut app.settings.dither.serpentine, "Serpentine scan")
        .changed()
        .then(|| app.dirty = true);
    slider(
        ui,
        "Error strength",
        &mut app.settings.dither.error_strength,
        0.0..=1.0,
        &mut app.dirty,
    );
    ui.add_space(6.0);
    if ui.button("Reset photograph defaults").clicked() {
        app.reset_photograph();
    }
    ui.label("Export writes the PPM that screen_sw can display, plus a preview PNG.");
}

fn device_controls(ui: &mut egui::Ui, app: &mut StudioApp) {
    ui.heading("Device");
    ui.label("Address of the panel, used by Send to device:");
    let field = egui::TextEdit::singleline(&mut app.prefs.device_url)
        .hint_text("http://192.168.0.50:8080/image")
        .desired_width(f32::INFINITY);
    if ui.add(field).changed() {
        app.save_prefs();
    }
    if let Ok(path) = prefs::path() {
        ui.weak(format!("Kept in {}", path.display()));
    }
}

fn view_controls(ui: &mut egui::Ui, app: &mut StudioApp) {
    ui.heading("View");
    ui.label("The panel only reflects light, while this monitor emits it. Choose the light to draw the panel in. This never changes the exported file.");
    egui::ComboBox::from_label("Light")
        .width(260.0)
        .selected_text(app.light.label())
        .show_ui(ui, |ui| {
            for light in LightView::ALL {
                if ui
                    .selectable_value(&mut app.light, light, light.label())
                    .changed()
                {
                    app.dirty = true;
                }
            }
        });
    egui::ComboBox::from_label("Left side")
        .width(260.0)
        .selected_text(app.left_view.label())
        .show_ui(ui, |ui| {
            for view in LeftView::ALL {
                if ui
                    .selectable_value(&mut app.left_view, view, view.label())
                    .changed()
                {
                    app.dirty = true;
                }
            }
        });
    ui.horizontal(|ui| {
        if ui.button("Load panel photo").clicked() {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Images", &["jpg", "jpeg", "png", "webp"])
                .pick_file()
            {
                let _ = app.open_panel_photo(&path);
            }
        }
        if app.panel_photo.is_some() && ui.button("Turn upside down").clicked() {
            app.turn_panel_photo();
        }
    });
}

fn palette_controls(ui: &mut egui::Ui, app: &mut StudioApp) {
    ui.heading("Panel palette");
    ui.label("Shared by both workflows. Ink values decide which dots are chosen.");
    for (source, text) in [
        (
            InkSource::Datasheet,
            "Datasheet, measured with an instrument",
        ),
        (InkSource::Photo, "Panel photo, relative to its white"),
    ] {
        if ui.radio(app.palette.source == source, text).clicked() {
            app.palette = app.palette.with_source(source);
            app.dirty = true;
        }
    }
    ui.add_space(4.0);
    ui.label("Look of each ink in the panel photo:");
    if ui.button("Reset palette").clicked() {
        app.palette = Palette::default();
        app.dirty = true;
    }
    for i in 0..INK_COUNT {
        let ink = Ink::ALL[i];
        ui.horizontal(|ui| {
            let mut rgb = app.palette.photo[i];
            if ui.color_edit_button_srgb(&mut rgb).changed() {
                let mut photo = app.palette.photo;
                photo[i] = rgb;
                app.palette = app.palette.with_photo(photo);
                app.dirty = true;
            }
            ui.label(ink.name());
            ui.monospace(format!(
                "{:3} {:3} {:3}",
                app.palette.photo[i][0], app.palette.photo[i][1], app.palette.photo[i][2]
            ));
        });
    }
    if ui.button("Load palette JSON").clicked() {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .pick_file()
        {
            match Palette::load_json(&path) {
                Ok(palette) => {
                    app.palette = palette;
                    app.dirty = true;
                    app.status = format!("Loaded palette {}", path.display());
                }
                Err(err) => app.status = err,
            }
        }
    }
    if ui.button("Save palette JSON").clicked() {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name("panel_feedback.json")
            .add_filter("JSON", &["json"])
            .save_file()
        {
            match app.palette.save_json(&path) {
                Ok(()) => app.status = format!("Saved {}", path.display()),
                Err(err) => app.status = err,
            }
        }
    }
}

fn right_title(light: LightView) -> &'static str {
    match light {
        LightView::Eye => "Panel, as the eye sees it",
        LightView::Photo => "Panel, as photographed",
        LightView::BesideWhite => "Panel, beside a white sheet",
    }
}

fn slider(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    dirty: &mut bool,
) {
    if ui
        .add(egui::Slider::new(value, range).text(label))
        .changed()
    {
        *dirty = true;
    }
}

fn fit_combo(ui: &mut egui::Ui, fit: &mut FitMode, dirty: &mut bool) {
    egui::ComboBox::from_label("Fit")
        .selected_text(fit.label())
        .show_ui(ui, |ui| {
            for mode in [FitMode::Cover, FitMode::Contain, FitMode::Stretch] {
                if ui.selectable_value(fit, mode, mode.label()).changed() {
                    *dirty = true;
                }
            }
        });
}

fn load_default_palette() -> Palette {
    let candidates = [
        PathBuf::from("palettes/panel_feedback.json"),
        PathBuf::from("studio/palettes/panel_feedback.json"),
        PathBuf::from("../studio/palettes/panel_feedback.json"),
    ];
    for path in candidates {
        if path.exists() {
            if let Ok(palette) = Palette::load_json(&path) {
                return palette;
            }
        }
    }
    Palette::default()
}

fn find_demo() -> Option<PathBuf> {
    let candidates = [
        PathBuf::from("../screen_sw/assets/demo.png"),
        PathBuf::from("screen_sw/assets/demo.png"),
        PathBuf::from("assets/demo.png"),
    ];
    candidates.into_iter().find(|p| p.exists())
}

fn element(id: &str, role: &str, label: &str, visible: bool, value: Value) -> GuiElement {
    GuiElement {
        id: id.to_string(),
        role: role.to_string(),
        label: label.to_string(),
        visible,
        value,
    }
}

fn workflow_id(workflow: Workflow) -> &'static str {
    match workflow {
        Workflow::Designed => "designed",
        Workflow::Photograph => "photograph",
    }
}

fn fit_id(fit: FitMode) -> &'static str {
    match fit {
        FitMode::Cover => "cover",
        FitMode::Contain => "contain",
        FitMode::Stretch => "stretch",
    }
}

fn left_view_id(view: LeftView) -> &'static str {
    match view {
        LeftView::Fitted => "fitted",
        LeftView::Original => "original",
        LeftView::Target => "target",
        LeftView::PanelPhoto => "panel-photo",
    }
}

fn parse_left_view(value: Option<Value>) -> Result<LeftView, String> {
    let id = string_value(value)?;
    LeftView::ALL
        .into_iter()
        .find(|view| left_view_id(*view) == id)
        .ok_or_else(|| {
            format!("unknown left view {id}: use fitted, original, target or panel-photo")
        })
}

fn light_id(light: LightView) -> &'static str {
    match light {
        LightView::Eye => "eye",
        LightView::Photo => "photo",
        LightView::BesideWhite => "beside-white",
    }
}

fn parse_light(value: Option<Value>) -> Result<LightView, String> {
    let id = string_value(value)?;
    LightView::ALL
        .into_iter()
        .find(|light| light_id(*light) == id)
        .ok_or_else(|| format!("unknown light {id}: use eye, photo or beside-white"))
}

fn ink_source_id(source: InkSource) -> &'static str {
    match source {
        InkSource::Datasheet => "datasheet",
        InkSource::Photo => "photo",
    }
}

fn method_id(method: DitherMethod) -> &'static str {
    match method {
        DitherMethod::Stucki => "stucki",
        DitherMethod::Jarvis => "jarvis",
        DitherMethod::FloydSteinberg => "floyd-steinberg",
        DitherMethod::Sierra => "sierra",
        DitherMethod::Atkinson => "atkinson",
        DitherMethod::Burkes => "burkes",
        DitherMethod::Bayer => "bayer",
        DitherMethod::Nearest => "nearest",
    }
}

fn parse_fit(value: Option<Value>) -> Result<FitMode, String> {
    match string_value(value)?.as_str() {
        "cover" => Ok(FitMode::Cover),
        "contain" => Ok(FitMode::Contain),
        "stretch" => Ok(FitMode::Stretch),
        other => Err(format!(
            "unknown fit {other}: use cover, contain or stretch"
        )),
    }
}

fn parse_method(value: Option<Value>) -> Result<DitherMethod, String> {
    match string_value(value)?.as_str() {
        "stucki" => Ok(DitherMethod::Stucki),
        "jarvis" => Ok(DitherMethod::Jarvis),
        "floyd-steinberg" | "floyd" => Ok(DitherMethod::FloydSteinberg),
        "sierra" => Ok(DitherMethod::Sierra),
        "atkinson" => Ok(DitherMethod::Atkinson),
        "burkes" => Ok(DitherMethod::Burkes),
        "bayer" => Ok(DitherMethod::Bayer),
        "nearest" => Ok(DitherMethod::Nearest),
        other => Err(format!("unknown dither method {other}")),
    }
}

fn path_value(value: Option<Value>) -> Result<PathBuf, String> {
    Ok(PathBuf::from(string_value(value)?))
}

fn string_value(value: Option<Value>) -> Result<String, String> {
    match value {
        Some(Value::String(text)) if !text.trim().is_empty() => Ok(text),
        Some(other) => Ok(other.to_string().trim_matches('"').to_string()),
        None => Err("this element needs a value".into()),
    }
}

fn bool_or_toggle(value: Option<Value>, current: bool) -> Result<bool, String> {
    match value {
        None => Ok(!current),
        Some(Value::Bool(flag)) => Ok(flag),
        Some(other) => Err(format!("expected a boolean, got {other}")),
    }
}

fn f32_value(value: Option<Value>, min: f32, max: f32) -> Result<f32, String> {
    let number = match value {
        Some(Value::Number(n)) => n.as_f64().ok_or("invalid number")? as f32,
        Some(Value::String(text)) => text.parse::<f32>().map_err(|err| err.to_string())?,
        Some(other) => return Err(format!("expected a number, got {other}")),
        None => return Err("this element needs a numeric value".into()),
    };
    Ok(number.clamp(min, max))
}

fn rgb_value(value: Option<Value>) -> Result<[u8; 3], String> {
    let Some(Value::Array(items)) = value else {
        return Err("palette colours need [r, g, b]".into());
    };
    if items.len() != 3 {
        return Err("palette colours need [r, g, b]".into());
    }
    let mut rgb = [0u8; 3];
    for (i, item) in items.iter().enumerate() {
        rgb[i] = item
            .as_u64()
            .ok_or("palette channels must be 0-255")?
            .min(255) as u8;
    }
    Ok(rgb)
}

fn encode_png(image: &egui::ColorImage) -> Result<ScreenshotPng, String> {
    let [width, height] = image.resolution();
    let png = image::RgbaImage::from_raw(width as u32, height as u32, image.as_raw().to_vec())
        .ok_or("screenshot buffer size mismatch")?;
    let mut bytes = Vec::new();
    png.write_to(
        &mut std::io::Cursor::new(&mut bytes),
        image::ImageFormat::Png,
    )
    .map_err(|err| err.to_string())?;
    Ok(ScreenshotPng {
        width,
        height,
        png_base64: debug::encode_base64(&bytes),
    })
}
