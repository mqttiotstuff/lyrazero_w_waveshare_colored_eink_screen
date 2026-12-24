use crate::files::{Chosen, Files, Kind};
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use epd_studio::color::linear_to_srgb_u8;
use epd_studio::dither::DitherMethod;
use epd_studio::palette::{Ink, InkSource, LightView, Palette, INK_COUNT};
use epd_studio::pipeline::{detect_workflow, process_fitted, Prepared, StudioSettings, Workflow};
use epd_studio::prep::{decode_rgb, fit_source, resize_linear, FitMode, PrepSettings};
use epd_studio::score::auto_fit;
use epd_studio::{HEIGHT, WIDTH};
use image::imageops::FilterType;
use image::RgbImage;
use std::path::{Path, PathBuf};

#[cfg(target_arch = "wasm32")]
mod demo;
#[cfg(not(target_arch = "wasm32"))]
mod desktop;
#[cfg(not(target_arch = "wasm32"))]
mod remote;
#[cfg(not(target_arch = "wasm32"))]
mod send;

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
    files: Files,
    /// File to open at the next frame, so that this one can announce it.
    waiting: Option<Chosen>,
    #[cfg(not(target_arch = "wasm32"))]
    desktop: desktop::Desktop,
}

impl StudioApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        let mut app = Self {
            source: None,
            source_path: None,
            palette: Palette::default(),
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
            files: Files::new(cc.egui_ctx.clone()),
            waiting: None,
            #[cfg(not(target_arch = "wasm32"))]
            desktop: desktop::Desktop::new(&cc.egui_ctx),
        };
        app.start();
        app
    }

    /// Use a file that the user has chosen or dropped.
    fn open_chosen(&mut self, chosen: Chosen) {
        let Chosen { kind, path, data } = chosen;
        let opened = data.and_then(|data| match kind {
            Kind::Picture => {
                self.show_picture(&path, decode_rgb(&path, &data)?);
                #[cfg(not(target_arch = "wasm32"))]
                self.remember_folder(&path);
                Ok(())
            }
            Kind::PanelPhoto => {
                self.show_panel_photo(&path, decode_rgb(&path, &data)?);
                Ok(())
            }
            Kind::Palette => {
                self.palette = Palette::from_json(&data)?;
                self.dirty = true;
                self.status = format!("Loaded palette {}", path.display());
                Ok(())
            }
        });
        if let Err(err) = opened {
            self.status = err;
        }
    }

    fn show_picture(&mut self, path: &Path, img: RgbImage) {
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

    fn show_panel_photo(&mut self, path: &Path, img: RgbImage) {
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

    /// Name given to the exported file, without its extension.
    fn export_name(&self) -> String {
        let name = self
            .source_path
            .as_ref()
            .and_then(|p| p.file_stem())
            .and_then(|s| s.to_str())
            .unwrap_or("panel");
        format!("{name}_800x480")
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
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.poll_sending();
            self.poll_debug(&ctx);
        }
        if let Some(chosen) = self.waiting.take() {
            self.open_chosen(chosen);
        }
        if let Some(chosen) = self.files.next() {
            self.status = format!("Preparing {}...", chosen.path.display());
            self.waiting = Some(chosen);
            ctx.request_repaint();
        }
        if self.dirty {
            self.recompute();
        }

        if let Some(file) = ctx.input(|i| i.raw.dropped_files.first().cloned()) {
            self.files.dropped(&file);
        }

        egui::Panel::top("toolbar").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("E-Paper studio");
                ui.separator();
                if ui.button("Open picture").clicked() {
                    self.choose_picture();
                }
                #[cfg(target_arch = "wasm32")]
                self.demo_pictures(ui);
                if ui.button("Export PPM for the panel").clicked() {
                    self.export_ppm();
                }
                #[cfg(not(target_arch = "wasm32"))]
                self.send_button(ui);
                #[cfg(target_arch = "wasm32")]
                self.preview_button(ui);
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

                    #[cfg(not(target_arch = "wasm32"))]
                    {
                        ui.add_space(10.0);
                        send::device_controls(ui, self);
                    }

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

        #[cfg(not(target_arch = "wasm32"))]
        self.publish_debug(&ctx);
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
    ui.label(if cfg!(target_arch = "wasm32") {
        "Export writes the PPM that screen_sw can display."
    } else {
        "Export writes the PPM that screen_sw can display, plus a preview PNG."
    });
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
            app.files.choose(Kind::PanelPhoto, None);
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
        app.files.choose(Kind::Palette, None);
    }
    if ui.button("Save palette JSON").clicked() {
        app.save_palette();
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
