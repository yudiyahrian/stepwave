#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use stepwave::app::Stepwave;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1280.0, 800.0]).with_min_inner_size([320.0, 360.0]),
        ..Default::default()
    };
    eframe::run_native("Stepwave", options, Box::new(|cc| Ok(Box::new(Stepwave::new(cc)))))
}

/// Starts the app inside the canvas of `index.html`.
#[cfg(target_arch = "wasm32")]
fn main() {
    use eframe::wasm_bindgen::JsCast as _;
    use eframe::web_sys;

    web_sys::js_sys::futures::spawn_local(async {
        let document = web_sys::window().and_then(|window| window.document()).expect("a page");
        let canvas = document.get_element_by_id("app").expect("a canvas with the id app");
        let canvas = canvas.dyn_into::<web_sys::HtmlCanvasElement>().expect("a canvas");
        let result = eframe::WebRunner::new()
            .start(canvas, eframe::WebOptions::default(), Box::new(|cc| Ok(Box::new(Stepwave::new(cc)))))
            .await;
        if let Some(note) = document.get_element_by_id("note") {
            match result {
                Ok(()) => note.remove(),
                Err(_) => note.set_text_content(Some("Stepwave needs WebGL, and this browser has it switched off.")),
            }
        }
    });
}
