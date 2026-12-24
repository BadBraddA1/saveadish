#[cfg(target_arch = "wasm32")]
mod api;
#[cfg(target_arch = "wasm32")]
mod app;
#[cfg(target_arch = "wasm32")]
mod form;
#[cfg(target_arch = "wasm32")]
mod pages;
#[cfg(target_arch = "wasm32")]
mod state;

fn main() {
    #[cfg(target_arch = "wasm32")]
    {
        console_error_panic_hook::set_once();
        app::launch();
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        eprintln!("saveadish-ui is a web app. Build it with: dx bundle --web --release --out-dir dist");
    }
}
