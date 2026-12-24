//! Sending the picture to the device, and the address it is sent to.

use super::StudioApp;
use crate::{device, prefs};
use eframe::egui;
use epd_studio::export::ppm_bytes;
use std::sync::mpsc::{self, TryRecvError};
use std::thread;

impl StudioApp {
    pub(super) fn send_button(&mut self, ui: &mut egui::Ui) {
        if ui
            .add_enabled(
                self.desktop.sending.is_none(),
                egui::Button::new("Send to device"),
            )
            .clicked()
        {
            self.send_to_device();
        }
        if self.desktop.sending.is_some() {
            ui.spinner();
        }
    }

    pub(super) fn send_to_device(&mut self) {
        if self.desktop.sending.is_some() {
            self.status = "A picture is already being sent.".to_string();
            return;
        }
        let Some(prepared) = self.prepared.as_ref() else {
            self.status = "Nothing to send yet.".to_string();
            return;
        };
        let request = device::endpoint(&self.desktop.prefs.device_url)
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
        self.desktop.sending = Some(receiver);
        let ctx = self.desktop.ctx.clone();
        thread::spawn(move || {
            let _ = answer.send(device::send_ppm(&url, &ppm));
            ctx.request_repaint();
        });
    }

    pub(super) fn poll_sending(&mut self) {
        let Some(receiver) = &self.desktop.sending else {
            return;
        };
        self.status = match receiver.try_recv() {
            Ok(Ok(text)) => format!("Device: {text}"),
            Ok(Err(err)) => err,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => "Sending stopped unexpectedly.".to_string(),
        };
        self.desktop.sending = None;
    }
}

pub(super) fn device_controls(ui: &mut egui::Ui, app: &mut StudioApp) {
    ui.heading("Device");
    ui.label("Address of the panel, used by Send to device:");
    let field = egui::TextEdit::singleline(&mut app.desktop.prefs.device_url)
        .hint_text("http://192.168.0.50:8080/image")
        .desired_width(f32::INFINITY);
    if ui.add(field).changed() {
        app.save_prefs();
    }
    if let Ok(path) = prefs::path() {
        ui.weak(format!("Kept in {}", path.display()));
    }
}
