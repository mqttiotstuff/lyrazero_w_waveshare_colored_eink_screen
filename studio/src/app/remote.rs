//! Control of the window by the test MCP: named elements, status, screenshots.

use super::{right_title, LeftView, StudioApp};
use crate::debug::{self, GuiCommand, GuiElement, GuiSnapshot, ScreenshotPng};
use eframe::egui;
use epd_studio::dither::DitherMethod;
use epd_studio::palette::{Ink, InkSource, LightView, Palette};
use epd_studio::pipeline::Workflow;
use epd_studio::prep::FitMode;
use serde_json::{json, Value};
use std::path::PathBuf;

impl StudioApp {
    pub(super) fn poll_debug(&mut self, ctx: &egui::Context) {
        let wake_ctx = ctx.clone();
        self.desktop
            .debug
            .set_waker(move || wake_ctx.request_repaint());
        while let Some((id, command)) = self.desktop.debug.take_next_command() {
            let result = self.apply_command(command);
            self.desktop.debug.finish_command(id, result);
        }
    }

    pub(super) fn publish_debug(&mut self, ctx: &egui::Context) {
        self.desktop.frame = self.desktop.frame.saturating_add(1);
        self.desktop.debug.publish_snapshot(self.snapshot(ctx));
        if self.desktop.debug.take_screenshot_request() {
            let hub = self.desktop.debug.clone();
            ctx.request_screenshot(move |image| match encode_png(&image) {
                Ok(png) => hub.store_screenshot(png),
                Err(err) => hub.store_screenshot_error(err),
            });
            ctx.request_repaint();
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
                if self.desktop.sending.is_none() {
                    return Err(self.status.clone());
                }
            }
            "device_url" => {
                self.desktop.prefs.device_url = string_value(value)?;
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
            frame: self.desktop.frame,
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
                json!(self.desktop.prefs.device_url),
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
