//! Parts of the window for the web demonstration: built-in pictures, downloads.

use super::StudioApp;
use crate::files::{download, Kind};
use eframe::egui;
use epd_studio::export::{png_bytes, ppm_bytes};

const PICTURES: [(&str, &str, &[u8]); 3] = [
    (
        "Photograph: red leaves",
        "red_acer.jpg",
        include_bytes!("../../web/samples/red_acer.jpg"),
    ),
    (
        "Photograph: bluebells",
        "bluebells.jpg",
        include_bytes!("../../web/samples/bluebells.jpg"),
    ),
    (
        "Designed image: seven inks",
        "demo.png",
        include_bytes!("../../../screen_sw/assets/demo.png"),
    ),
];

impl StudioApp {
    pub(super) fn start(&mut self) {
        let (_, name, data) = PICTURES[0];
        self.files.built_in(name, data);
    }

    pub(super) fn choose_picture(&self) {
        self.files.choose(Kind::Picture, None);
    }

    pub(super) fn demo_pictures(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("Examples", |ui| {
            for (label, name, data) in PICTURES {
                if ui.button(label).clicked() {
                    self.files.built_in(name, data);
                    ui.close();
                }
            }
        });
    }

    pub(super) fn export_ppm(&mut self) {
        let Some(prepared) = &self.prepared else {
            return;
        };
        let file = ppm_bytes(&prepared.result.device);
        self.save(format!("{}.ppm", self.export_name()), file);
    }

    pub(super) fn preview_button(&mut self, ui: &mut egui::Ui) {
        if ui.button("Save preview PNG").clicked() {
            if let Some(prepared) = &self.prepared {
                let file = png_bytes(&prepared.result.preview(&self.palette, self.light));
                self.save(format!("{}.preview.png", self.export_name()), file);
            }
        }
    }

    pub(super) fn save_palette(&mut self) {
        let file = self.palette.to_json().map(String::into_bytes);
        self.save("panel_feedback.json".to_string(), file);
    }

    fn save(&mut self, name: String, file: Result<Vec<u8>, String>) {
        self.status = match file.and_then(|file| download(&name, &file)) {
            Ok(()) => format!("Saved {name}."),
            Err(err) => err,
        };
    }
}
