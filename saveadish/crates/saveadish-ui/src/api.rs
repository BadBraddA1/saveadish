use gloo_net::http::{Request, Response};
use saveadish_ui::models::CookTimer;
use serde::de::DeserializeOwned;
use serde::Serialize;
use wasm_bindgen::JsValue;
use web_sys::{Blob, BlobPropertyBag, FormData, RequestCredentials};

const TOKEN_KEY: &str = "rb_token";
const TIMER_KEY: &str = "rb_timers";

#[derive(Debug, Clone)]
pub struct ApiError {
    pub status: u16,
    pub message: String,
}

impl ApiError {
    pub fn new(status: u16, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

fn window() -> Option<web_sys::Window> {
    web_sys::window()
}

pub fn token() -> String {
    window()
        .and_then(|window| window.session_storage().ok().flatten())
        .and_then(|storage| storage.get_item(TOKEN_KEY).ok().flatten())
        .unwrap_or_default()
}

pub fn set_token(value: &str) {
    if let Some(storage) = window().and_then(|window| window.session_storage().ok().flatten()) {
        if value.is_empty() {
            let _ = storage.remove_item(TOKEN_KEY);
        } else {
            let _ = storage.set_item(TOKEN_KEY, value);
        }
    }
}

fn with_auth(builder: gloo_net::http::RequestBuilder) -> gloo_net::http::RequestBuilder {
    let builder = builder.credentials(RequestCredentials::Include);
    let token = token();
    if token.is_empty() {
        builder
    } else {
        builder.header("Authorization", &format!("Bearer {token}"))
    }
}

async fn read_error(response: Response) -> ApiError {
    let status = response.status();
    if let Ok(value) = response.json::<serde_json::Value>().await {
        if let Some(detail) = value.get("detail").and_then(|item| item.as_str()) {
            return ApiError::new(status, detail);
        }
    }
    ApiError::new(status, "The server could not complete that request.")
}

async fn parse_json<T: DeserializeOwned>(response: Response) -> Result<T, ApiError> {
    if !response.ok() {
        return Err(read_error(response).await);
    }
    response
        .json::<T>()
        .await
        .map_err(|_| ApiError::new(response_status_fallback(), "The server sent a reply Saveadish could not read."))
}

fn response_status_fallback() -> u16 {
    500
}

pub async fn get<T: DeserializeOwned>(path: &str) -> Result<T, ApiError> {
    let response = with_auth(Request::get(path))
        .send()
        .await
        .map_err(|_| ApiError::new(0, "The recipe box could not be reached."))?;
    parse_json(response).await
}

pub async fn send_json<T: DeserializeOwned, B: Serialize>(
    method: &str,
    path: &str,
    body: &B,
) -> Result<T, ApiError> {
    let builder = match method {
        "POST" => Request::post(path),
        "PUT" => Request::put(path),
        "DELETE" => Request::delete(path),
        _ => Request::post(path),
    };
    let request = with_auth(builder)
        .json(body)
        .map_err(|_| ApiError::new(0, "That request could not be packed."))?;
    let response = request
        .send()
        .await
        .map_err(|_| ApiError::new(0, "The recipe box could not be reached."))?;
    parse_json(response).await
}

pub async fn post_empty<T: DeserializeOwned>(path: &str) -> Result<T, ApiError> {
    let response = with_auth(Request::post(path))
        .send()
        .await
        .map_err(|_| ApiError::new(0, "The recipe box could not be reached."))?;
    parse_json(response).await
}

pub async fn delete(path: &str) -> Result<(), ApiError> {
    let response = with_auth(Request::delete(path))
        .send()
        .await
        .map_err(|_| ApiError::new(0, "The recipe box could not be reached."))?;
    if response.ok() {
        Ok(())
    } else {
        Err(read_error(response).await)
    }
}

pub async fn post_photo(bytes: &[u8], filename: &str, mime: &str) -> Result<saveadish_ui::ImportWrap, ApiError> {
    let form = FormData::new().map_err(|_| ApiError::new(0, "The photo could not be packed."))?;
    let array = js_sys::Uint8Array::from(bytes);
    let parts = js_sys::Array::new();
    parts.push(&array);
    let opts = BlobPropertyBag::new();
    if !mime.is_empty() {
        opts.set_type(mime);
    }
    let blob = Blob::new_with_u8_array_sequence_and_options(&parts, &opts)
        .map_err(|_| ApiError::new(0, "The photo could not be packed."))?;
    form.append_with_blob_and_filename("photo", &blob, filename)
        .map_err(|_| ApiError::new(0, "The photo could not be packed."))?;
    let request = with_auth(Request::post("/api/imports"))
        .body(JsValue::from(form))
        .map_err(|_| ApiError::new(0, "The photo could not be packed."))?;
    let response = request
        .send()
        .await
        .map_err(|_| ApiError::new(0, "The recipe box could not be reached."))?;
    parse_json(response).await
}

pub async fn download(path: &str, filename: &str) -> Result<(), ApiError> {
    let response = with_auth(Request::get(path))
        .send()
        .await
        .map_err(|_| ApiError::new(0, "The recipe box could not be reached."))?;
    if !response.ok() {
        return Err(read_error(response).await);
    }
    let bytes = response
        .binary()
        .await
        .map_err(|_| ApiError::new(0, "The download failed."))?;
    trigger_download(&bytes, filename);
    Ok(())
}

fn trigger_download(bytes: &[u8], filename: &str) {
    let array = js_sys::Uint8Array::from(bytes);
    let parts = js_sys::Array::new();
    parts.push(&array);
    if let Ok(blob) = Blob::new_with_u8_array_sequence(&parts) {
        if let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob) {
            let script = format!(
                "const a=document.createElement('a');a.href={url:?};a.download={filename:?};document.body.appendChild(a);a.click();a.remove();"
            );
            let _ = js_sys::eval(&script);
            let _ = web_sys::Url::revoke_object_url(&url);
        }
    }
}

pub fn load_timers() -> Vec<CookTimer> {
    window()
        .and_then(|window| window.local_storage().ok().flatten())
        .and_then(|storage| storage.get_item(TIMER_KEY).ok().flatten())
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

pub fn save_timers(timers: &[CookTimer]) {
    if let Some(storage) = window().and_then(|window| window.local_storage().ok().flatten()) {
        if let Ok(raw) = serde_json::to_string(timers) {
            let _ = storage.set_item(TIMER_KEY, &raw);
        }
    }
}

pub fn now_ms() -> f64 {
    js_sys::Date::now()
}

pub async fn request_wake_lock() -> Result<(), String> {
    let mut eval = dioxus::document::eval(
        r#"
        try {
          if (!navigator.wakeLock) { dioxus.send("unavailable"); return; }
          window.__saveadishWake = await navigator.wakeLock.request("screen");
          dioxus.send("ok");
        } catch (err) {
          dioxus.send("fail");
        }
        "#,
    );
    match eval.recv::<String>().await {
        Ok(value) if value == "ok" => Ok(()),
        Ok(value) if value == "unavailable" => Err(
            "This browser cannot keep the screen on. Leave the phone unlocked if you need it to stay awake."
                .into(),
        ),
        _ => Err("The screen could not be kept on. Leave the phone unlocked if you need it to stay awake.".into()),
    }
}

pub async fn release_wake_lock() {
    let _ = dioxus::document::eval(
        r#"
        if (window.__saveadishWake) {
          try { window.__saveadishWake.release(); } catch (err) {}
          window.__saveadishWake = null;
        }
        "#,
    )
    .await;
}

pub fn ring_timer(label: &str) {
    let _ = js_sys::eval(
        r#"
        try {
          const audio = new AudioContext();
          const osc = audio.createOscillator();
          const gain = audio.createGain();
          osc.frequency.value = 880;
          gain.gain.value = 0.05;
          osc.connect(gain);
          gain.connect(audio.destination);
          osc.start();
          osc.stop(audio.currentTime + 0.4);
        } catch (err) {}
        "#,
    );
    let body = serde_json::to_string(label).unwrap_or_else(|_| "\"Timer done\"".into());
    let _ = js_sys::eval(&format!(
        "if (window.Notification && Notification.permission === 'granted') {{ new Notification('Timer done', {{ body: {body} }}); }}"
    ));
}

pub fn ask_notification_permission() {
    let _ = js_sys::eval(
        "if (window.Notification && Notification.permission === 'default') { Notification.requestPermission(); }",
    );
}

pub async fn copy_text(value: &str) -> bool {
    let encoded = serde_json::to_string(value).unwrap_or_else(|_| "\"\"".into());
    let mut eval = dioxus::document::eval(&format!(
        "try {{ await navigator.clipboard.writeText({encoded}); dioxus.send(true); }} catch (err) {{ dioxus.send(false); }}"
    ));
    eval.recv::<bool>().await.unwrap_or(false)
}
