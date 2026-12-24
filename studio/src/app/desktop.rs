//! Parts of the window that need a desktop: files by path, and kept settings.

use super::StudioApp;
use crate::debug::{self, DebugHub};
use crate::files::Kind;
use crate::prefs::Preferences;
use eframe::egui;
use epd_studio::palette::Palette;
use epd_studio::pipeline::export_ppm_and_preview;
use epd_studio::prep::load_rgb;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

pub struct Desktop {
    pub debug: DebugHub,
    pub frame: u64,
    pub prefs: Preferences,
    prefs_error: Option<String>,
    /// Answer of the device, while a picture is being sent.
    pub sending: Option<Receiver<Result<String, String>>>,
    pub ctx: egui::Context,
}

impl Desktop {
    pub fn new(ctx: &egui::Context) -> Self {
        let debug = DebugHub::new();
        if let Err(err) = debug::start_server(debug.clone()) {
            eprintln!("studio debug socket: {err}");
        }
        let (prefs, prefs_error) = match Preferences::load() {
            Ok(prefs) => (prefs, None),
            Err(err) => (Preferences::default(), Some(err)),
        };
        Self {
            debug,
            frame: 0,
            prefs,
            prefs_error,
            sending: None,
            ctx: ctx.clone(),
        }
    }
}

impl StudioApp {
    pub(super) fn start(&mut self) {
        self.palette = load_default_palette();
        if let Some(demo) = find_demo() {
            if let Ok(img) = load_rgb(&demo) {
                self.show_picture(&demo, img);
            }
        }
        if let Some(err) = self.desktop.prefs_error.take() {
            self.status = err;
        }
    }

    pub(super) fn choose_picture(&self) {
        let folder = self.desktop.prefs.last_folder.as_deref();
        self.files.choose(Kind::Picture, folder);
    }

    /// Open a picture by path, and remember its folder.
    pub(super) fn open_path(&mut self, path: &Path) -> Result<(), String> {
        let img = load_rgb(path).inspect_err(|err| self.status = err.clone())?;
        self.show_picture(path, img);
        self.remember_folder(path);
        Ok(())
    }

    pub(super) fn open_panel_photo(&mut self, path: &Path) -> Result<(), String> {
        let img = load_rgb(path).inspect_err(|err| self.status = err.clone())?;
        self.show_panel_photo(path, img);
        Ok(())
    }

    pub(super) fn remember_folder(&mut self, path: &Path) {
        let folder = std::path::absolute(path)
            .ok()
            .and_then(|path| path.parent().map(Path::to_path_buf));
        if folder.is_some() && folder != self.desktop.prefs.last_folder {
            self.desktop.prefs.last_folder = folder;
            self.save_prefs();
        }
    }

    pub(super) fn save_prefs(&mut self) {
        if let Err(err) = self.desktop.prefs.save() {
            self.status = err;
        }
    }

    pub(super) fn export_ppm(&mut self) {
        if self.prepared.is_none() {
            self.status = "Nothing to export yet.".to_string();
            return;
        }
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name(format!("{}.ppm", self.export_name()))
            .add_filter("PPM", &["ppm"])
            .save_file()
        {
            let preview = path.with_extension("preview.png");
            self.export_to(&path, Some(&preview));
        }
    }

    pub(super) fn export_to(&mut self, ppm: &Path, preview: Option<&Path>) {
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

    pub(super) fn save_palette(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name("panel_feedback.json")
            .add_filter("JSON", &["json"])
            .save_file()
        {
            self.status = match self.palette.save_json(&path) {
                Ok(()) => format!("Saved {}", path.display()),
                Err(err) => err,
            };
        }
    }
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
