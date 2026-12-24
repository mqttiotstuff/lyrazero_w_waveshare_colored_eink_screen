//! Entry point in a browser. The page gives a canvas and shows failures.

use crate::app::StudioApp;
use eframe::wasm_bindgen::{prelude::*, JsCast};

pub fn main() {
    wasm_bindgen_futures::spawn_local(async {
        let started = start().await;
        let page = web_sys::window().and_then(|window| window.document());
        let Some(message) = page.and_then(|page| page.get_element_by_id("loading")) else {
            return;
        };
        match started {
            Ok(()) => message.remove(),
            Err(err) => {
                message.set_text_content(Some(&format!("The studio could not start: {err:?}")))
            }
        }
    });
}

async fn start() -> Result<(), JsValue> {
    let canvas = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|page| page.get_element_by_id("studio"))
        .ok_or("the page has no canvas")?
        .dyn_into::<web_sys::HtmlCanvasElement>()?;
    eframe::WebRunner::new()
        .start(
            canvas,
            eframe::WebOptions::default(),
            Box::new(|cc| Ok(Box::new(StudioApp::new(cc)))),
        )
        .await
}
