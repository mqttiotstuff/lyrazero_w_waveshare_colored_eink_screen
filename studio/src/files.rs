//! Choosing and reading files, on the desktop and in a browser.
//!
//! A browser reads files later, so both sides deliver them through a queue that
//! the window empties at each frame.

use eframe::egui;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};

/// What a chosen file is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Picture,
    PanelPhoto,
    Palette,
}

impl Kind {
    fn extensions(self) -> &'static [&'static str] {
        match self {
            Kind::Picture => &["png", "jpg", "jpeg", "bmp", "ppm", "webp", "gif"],
            Kind::PanelPhoto => &["jpg", "jpeg", "png", "webp"],
            Kind::Palette => &["json"],
        }
    }
}

pub struct Chosen {
    pub kind: Kind,
    /// Full path on the desktop, file name in a browser.
    pub path: PathBuf,
    pub data: Result<Vec<u8>, String>,
}

/// Sends a file to the window, and wakes it.
#[derive(Clone)]
struct Delivery {
    queue: Sender<Chosen>,
    ctx: egui::Context,
}

impl Delivery {
    fn send(&self, kind: Kind, path: PathBuf, data: Result<Vec<u8>, String>) {
        let _ = self.queue.send(Chosen { kind, path, data });
        self.ctx.request_repaint();
    }
}

pub struct Files {
    delivery: Delivery,
    arrived: Receiver<Chosen>,
}

impl Files {
    pub fn new(ctx: egui::Context) -> Self {
        let (queue, arrived) = mpsc::channel();
        Self {
            delivery: Delivery { queue, ctx },
            arrived,
        }
    }

    pub fn next(&self) -> Option<Chosen> {
        self.arrived.try_recv().ok()
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Files {
    pub fn choose(&self, kind: Kind, folder: Option<&std::path::Path>) {
        let name = match kind {
            Kind::Picture | Kind::PanelPhoto => "Images",
            Kind::Palette => "JSON",
        };
        let mut dialog = rfd::FileDialog::new().add_filter(name, kind.extensions());
        if let Some(folder) = folder.filter(|folder| folder.is_dir()) {
            dialog = dialog.set_directory(folder);
        }
        if let Some(path) = dialog.pick_file() {
            let data = std::fs::read(&path)
                .map_err(|err| format!("cannot open {}: {err}", path.display()));
            self.delivery.send(kind, path, data);
        }
    }

    pub fn dropped(&self, file: &egui::DroppedFileHandle) {
        self.delivery
            .send(Kind::Picture, file.path().to_path_buf(), file.bytes());
    }
}

#[cfg(target_arch = "wasm32")]
pub use browser::download;

#[cfg(target_arch = "wasm32")]
mod browser {
    use super::{Files, Kind};
    use eframe::egui;
    use eframe::wasm_bindgen::{prelude::*, JsCast};
    use js_sys::{Array, Uint8Array};
    use std::path::{Path, PathBuf};
    use wasm_bindgen_futures::{spawn_local, JsFuture};
    use web_sys::{Blob, HtmlAnchorElement, HtmlInputElement, Url};

    impl Files {
        /// Open the file window of the browser. It gives no folder.
        pub fn choose(&self, kind: Kind, _folder: Option<&Path>) {
            if let Err(err) = self.ask(kind) {
                self.delivery.send(
                    kind,
                    PathBuf::new(),
                    Err(explain("cannot ask for a file", &err)),
                );
            }
        }

        fn ask(&self, kind: Kind) -> Result<(), JsValue> {
            let input: HtmlInputElement = document()?.create_element("input")?.unchecked_into();
            input.set_type("file");
            let accept: Vec<_> = kind.extensions().iter().map(|e| format!(".{e}")).collect();
            input.set_accept(&accept.join(","));
            let delivery = self.delivery.clone();
            let chosen = input.clone();
            let on_change = Closure::once_into_js(move || {
                let Some(file) = chosen.files().and_then(|files| files.get(0)) else {
                    return;
                };
                spawn_local(async move {
                    let data = JsFuture::from(file.array_buffer())
                        .await
                        .map(|buffer| Uint8Array::new(&buffer).to_vec())
                        .map_err(|err| explain("cannot read the file", &err));
                    delivery.send(kind, file.name().into(), data);
                });
            });
            input.set_onchange(Some(on_change.unchecked_ref()));
            input.click();
            Ok(())
        }

        pub fn dropped(&self, file: &egui::DroppedFileHandle) {
            let (delivery, file) = (self.delivery.clone(), file.clone());
            spawn_local(async move {
                let data = file.bytes_async().await;
                delivery.send(Kind::Picture, file.path().to_path_buf(), data);
            });
        }

        /// Deliver a file built into the page.
        pub fn built_in(&self, name: &str, data: &[u8]) {
            self.delivery
                .send(Kind::Picture, name.into(), Ok(data.to_vec()));
        }
    }

    /// Give a file to the user, as a download.
    pub fn download(name: &str, data: &[u8]) -> Result<(), String> {
        let save = || -> Result<(), JsValue> {
            let parts = Array::of1(&Uint8Array::from(data));
            let blob = Blob::new_with_u8_array_sequence(&parts)?;
            let url = Url::create_object_url_with_blob(&blob)?;
            let link: HtmlAnchorElement = document()?.create_element("a")?.unchecked_into();
            link.set_href(&url);
            link.set_download(name);
            link.click();
            Url::revoke_object_url(&url)
        };
        save().map_err(|err| explain("cannot save the file", &err))
    }

    fn document() -> Result<web_sys::Document, JsValue> {
        web_sys::window()
            .and_then(|window| window.document())
            .ok_or_else(|| JsValue::from_str("no page"))
    }

    fn explain(what: &str, err: &JsValue) -> String {
        format!("{what}: {err:?}")
    }
}
