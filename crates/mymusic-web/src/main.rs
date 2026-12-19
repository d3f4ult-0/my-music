mod api;
mod app;
mod audio;
mod components;
mod pages;
mod state;
mod storage;

fn main() {
    console_error_panic_hook::set_once();

    if let Some(win) = web_sys::window() {
        if let Some(doc) = win.document() {
            if let Some(splash) = doc.get_element_by_id("boot-splash") {
                splash.remove();
            }
        }
    }

    leptos::mount::mount_to_body(app::App);
}
