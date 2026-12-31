//! Web (WASM) entry point: the same JeraSim app running in the browser,
//! so it opens in Safari on an iPhone or iPad (and any other browser) with no store.
//! On every other target this is an empty program; the real app is built by `trunk`.

#[cfg(not(target_arch = "wasm32"))]
fn main() {}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast as _;

    // Panics show up in the browser console instead of a silent stop.
    console_error_panic_hook::set_once();

    let web_options = eframe::WebOptions::default();
    wasm_bindgen_futures::spawn_local(async {
        let document = web_sys::window().expect("no window").document().expect("no document");
        let canvas = document
            .get_element_by_id("jerasim_canvas")
            .expect("no <canvas id=\"jerasim_canvas\">")
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .expect("the element is not a canvas");
        eframe::WebRunner::new()
            .start(
                canvas,
                web_options,
                Box::new(|cc| {
                    let platform = Box::new(web::WebPlatform::new(cc.egui_ctx.clone()));
                    let mut app = jerasim::App::new(cc, platform, std::path::PathBuf::from("jerasim"));
                    // A link from the guides names the example to open: ?ejemplo=Divisor de tensión
                    let query = web_sys::window().and_then(|w| w.location().search().ok()).unwrap_or_default();
                    for pair in query.trim_start_matches('?').split('&') {
                        if let Some(value) = pair.strip_prefix("ejemplo=") {
                            let name = js_sys::decode_uri_component(&value.replace('+', " ")).map(String::from).unwrap_or_default();
                            app.open_example(&name);
                        }
                    }
                    Ok(Box::new(app))
                }),
            )
            .await
            .expect("failed to start JeraSim on the web");
    });
}

/// The browser platform: in a web page there is no device chrome or shared Downloads folder, but
/// the browser can download a file and open its file chooser, which is how projects get in
/// and out of the web build.
#[cfg(target_arch = "wasm32")]
mod web {
    use std::cell::RefCell;
    use wasm_bindgen::JsCast as _;
    use wasm_bindgen::prelude::*;

    thread_local! {
        /// A file the user picked, waiting for the next frame to be taken by `take_opened_file`.
        static PENDING: RefCell<Option<(String, Vec<u8>)>> = const { RefCell::new(None) };
    }

    pub struct WebPlatform {
        ctx: egui::Context,
    }

    impl WebPlatform {
        pub fn new(ctx: egui::Context) -> Self {
            Self { ctx }
        }
    }

    impl jerasim::Platform for WebPlatform {
        fn has_downloads(&self) -> bool {
            true
        }

        // «Guardar» downloads the file through the browser (there is no folder on a web page).
        fn export_to_downloads(&self, name: &str, bytes: &[u8]) -> Result<String, String> {
            download(name, bytes).map_err(|e| format!("{e:?}"))?;
            Ok(format!("Descargado {name}"))
        }

        fn can_pick_file(&self) -> bool {
            true
        }

        // «Abrir» opens the browser's file chooser; the chosen file is read asynchronously and
        // picked up by `take_opened_file` on a later frame.
        fn pick_file(&self) {
            if let Err(e) = open_chooser(self.ctx.clone()) {
                web_sys::console::error_1(&e);
            }
        }

        fn take_opened_file(&self) -> Option<(String, Vec<u8>)> {
            PENDING.with(|p| p.borrow_mut().take())
        }

        // On a web page nothing comes back by itself: only what was saved (downloaded).
        fn keeps_session(&self) -> bool {
            false
        }

        // The page reads this flag to ask before it is closed with changes not saved.
        fn set_unsaved(&self, unsaved: bool) {
            if let Some(w) = web_sys::window() {
                js_sys::Reflect::set(&w, &JsValue::from_str("__jsSinGuardar"), &JsValue::from_bool(unsaved)).ok();
            }
        }
    }

    /// Triggers a browser download of `bytes` under the file name `name`.
    fn download(name: &str, bytes: &[u8]) -> Result<(), JsValue> {
        let array = js_sys::Uint8Array::from(bytes);
        let parts = js_sys::Array::new();
        parts.push(&array);
        let blob = web_sys::Blob::new_with_u8_array_sequence(&parts)?;
        let url = web_sys::Url::create_object_url_with_blob(&blob)?;

        let document = web_sys::window().ok_or("no window")?.document().ok_or("no document")?;
        let anchor = document.create_element("a")?.dyn_into::<web_sys::HtmlAnchorElement>()?;
        anchor.set_href(&url);
        anchor.set_download(name);
        // Appending makes the click reliable across browsers (Firefox in particular).
        if let Some(body) = document.body() {
            body.append_child(&anchor)?;
        }
        anchor.click();
        if let Some(body) = document.body() {
            let _ = body.remove_child(&anchor);
        }
        web_sys::Url::revoke_object_url(&url)?;
        Ok(())
    }

    /// Opens a hidden `<input type=file>` and, on a choice, reads the file and stashes its bytes
    /// for `take_opened_file`, waking egui so the app loads it.
    fn open_chooser(ctx: egui::Context) -> Result<(), JsValue> {
        let document = web_sys::window().ok_or("no window")?.document().ok_or("no document")?;
        let input = document.create_element("input")?.dyn_into::<web_sys::HtmlInputElement>()?;
        input.set_type("file");
        input.set_accept(".jsim,.json,.asc,.cir,.net,.sp,.lib,.sub,.mod,.txt");

        let on_change = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
            let Some(target) = e.target() else { return };
            let Ok(input) = target.dyn_into::<web_sys::HtmlInputElement>() else { return };
            let Some(files) = input.files() else { return };
            let Some(file) = files.get(0) else { return };
            let name = file.name();
            let Ok(reader) = web_sys::FileReader::new() else { return };
            let reader_for_load = reader.clone();
            let ctx = ctx.clone();
            let on_load = Closure::<dyn FnMut()>::new(move || {
                if let Ok(buf) = reader_for_load.result() {
                    let array = js_sys::Uint8Array::new(&buf);
                    let mut bytes = vec![0u8; array.length() as usize];
                    array.copy_to(&mut bytes);
                    PENDING.with(|p| *p.borrow_mut() = Some((name.clone(), bytes)));
                    ctx.request_repaint();
                }
            });
            reader.set_onloadend(Some(on_load.as_ref().unchecked_ref()));
            on_load.forget();
            let _ = reader.read_as_array_buffer(&file);
        });
        input.set_onchange(Some(on_change.as_ref().unchecked_ref()));
        on_change.forget();
        input.click();
        Ok(())
    }
}
