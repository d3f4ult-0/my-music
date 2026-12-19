use gloo_net::http::Request;
use gloo_storage::{LocalStorage, Storage};
use serde::{de::DeserializeOwned, Serialize};
use wasm_bindgen::JsCast;
use web_sys::{FormData, Headers, RequestInit, Response};

const SERVER_URL_KEY: &str = "mymusic_server_url";
const TOKEN_KEY: &str = "mymusic_token";
const REFRESH_TOKEN_KEY: &str = "mymusic_refresh_token";

#[allow(dead_code)]
pub fn is_capacitor_app() -> bool {
    let Some(win) = web_sys::window() else {
        return false;
    };
    let cap = js_sys::Reflect::get(&win, &"Capacitor".into()).ok();
    if let Some(c) = cap {
        if !c.is_undefined() && !c.is_null() {
            if let Ok(func) = js_sys::Reflect::get(&c, &"isNativePlatform".into()) {
                if let Some(f) = func.dyn_ref::<js_sys::Function>() {
                    if let Ok(res) = f.call0(&c) {
                        return res.as_bool().unwrap_or(false);
                    }
                }
            }
        }
    }
    false
}

pub fn get_server_url() -> String {
    LocalStorage::get::<String>(SERVER_URL_KEY)
        .unwrap_or_default()
        .trim()
        .trim_end_matches('/')
        .to_string()
}

pub fn set_server_url(url: &str) {
    let cleaned = url.trim().trim_end_matches('/');
    if cleaned.is_empty() {
        LocalStorage::delete(SERVER_URL_KEY);
    } else {
        let _ = LocalStorage::set(SERVER_URL_KEY, cleaned);
    }
}

pub fn get_api_base() -> String {
    let s = get_server_url();
    if s.is_empty() {
        "/api/v1".to_string()
    } else {
        format!("{}/api/v1", s)
    }
}

pub fn resolve_asset_url(url: Option<&str>) -> String {
    let Some(u) = url else {
        return String::new();
    };
    let u = u.trim();
    if u.is_empty() {
        return String::new();
    }
    if u.starts_with("http://")
        || u.starts_with("https://")
        || u.starts_with("blob:")
        || u.starts_with("data:")
    {
        return u.to_string();
    }
    let server = get_server_url();
    if !server.is_empty() {
        if u.starts_with('/') {
            format!("{}{}", server, u)
        } else {
            format!("{}/{}", server, u)
        }
    } else {
        u.to_string()
    }
}

pub fn build_url(endpoint: &str) -> String {
    if endpoint.starts_with("http://") || endpoint.starts_with("https://") {
        endpoint.to_string()
    } else if endpoint.starts_with('/') {
        format!("{}{}", get_api_base(), endpoint)
    } else {
        format!("{}/{}", get_api_base(), endpoint)
    }
}

fn auth_token() -> Option<String> {
    LocalStorage::get::<String>(TOKEN_KEY)
        .ok()
        .filter(|s| !s.is_empty())
}

pub async fn api_get<T: DeserializeOwned>(endpoint: &str) -> Result<T, String> {
    let url = build_url(endpoint);
    let mut builder = Request::get(&url);
    if let Some(tok) = auth_token() {
        builder = builder.header("Authorization", &format!("Bearer {}", tok));
    }
    let resp = builder
        .send()
        .await
        .map_err(|_| "Network unavailable".to_string())?;
    if !resp.ok() {
        return Err(parse_error_status(resp).await);
    }
    resp.json::<T>()
        .await
        .map_err(|e| format!("Invalid JSON response: {}", e))
}

pub async fn api_post_json<B: Serialize, T: DeserializeOwned>(
    endpoint: &str,
    body: &B,
) -> Result<T, String> {
    let url = build_url(endpoint);
    let mut builder = Request::post(&url);
    if let Some(tok) = auth_token() {
        builder = builder.header("Authorization", &format!("Bearer {}", tok));
    }
    let resp = builder
        .json(body)
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|_| "Network unavailable".to_string())?;
    if !resp.ok() {
        return Err(parse_error_status(resp).await);
    }
    resp.json::<T>()
        .await
        .map_err(|e| format!("Invalid JSON response: {}", e))
}

pub async fn api_put_json<B: Serialize, T: DeserializeOwned>(
    endpoint: &str,
    body: &B,
) -> Result<T, String> {
    let url = build_url(endpoint);
    let mut builder = Request::put(&url);
    if let Some(tok) = auth_token() {
        builder = builder.header("Authorization", &format!("Bearer {}", tok));
    }
    let resp = builder
        .json(body)
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|_| "Network unavailable".to_string())?;
    if !resp.ok() {
        return Err(parse_error_status(resp).await);
    }
    resp.json::<T>()
        .await
        .map_err(|e| format!("Invalid JSON response: {}", e))
}

pub async fn api_patch_empty(endpoint: &str) -> Result<serde_json::Value, String> {
    let url = build_url(endpoint);
    let mut builder = Request::patch(&url);
    if let Some(tok) = auth_token() {
        builder = builder.header("Authorization", &format!("Bearer {}", tok));
    }
    let resp = builder
        .send()
        .await
        .map_err(|_| "Network unavailable".to_string())?;
    if !resp.ok() {
        return Err(parse_error_status(resp).await);
    }
    resp.json::<serde_json::Value>()
        .await
        .map_err(|e| e.to_string())
}

pub async fn api_post_empty(endpoint: &str) -> Result<serde_json::Value, String> {
    let url = build_url(endpoint);
    let mut builder = Request::post(&url);
    if let Some(tok) = auth_token() {
        builder = builder.header("Authorization", &format!("Bearer {}", tok));
    }
    let resp = builder
        .send()
        .await
        .map_err(|_| "Network unavailable".to_string())?;
    if !resp.ok() {
        return Err(parse_error_status(resp).await);
    }
    resp.json::<serde_json::Value>()
        .await
        .map_err(|e| e.to_string())
}

pub async fn api_delete(endpoint: &str) -> Result<(), String> {
    let url = build_url(endpoint);
    let mut builder = Request::delete(&url);
    if let Some(tok) = auth_token() {
        builder = builder.header("Authorization", &format!("Bearer {}", tok));
    }
    let resp = builder
        .send()
        .await
        .map_err(|_| "Network unavailable".to_string())?;
    if !resp.ok() {
        return Err(parse_error_status(resp).await);
    }
    Ok(())
}

pub async fn api_post_form_data<T: DeserializeOwned>(
    endpoint: &str,
    form: &FormData,
) -> Result<T, String> {
    let url = build_url(endpoint);
    let win = web_sys::window().ok_or("No window")?;
    let init = RequestInit::new();
    init.set_method("POST");
    init.set_body(form);
    if let Some(tok) = auth_token() {
        let headers = Headers::new().map_err(|e| format!("{:?}", e))?;
        let _ = headers.set("Authorization", &format!("Bearer {}", tok));
        init.set_headers(&headers);
    }

    let js_resp = wasm_bindgen_futures::JsFuture::from(win.fetch_with_str_and_init(&url, &init))
        .await
        .map_err(|_| "Network unavailable".to_string())?;
    let resp: Response = js_resp.dyn_into().map_err(|_| "Invalid response")?;
    let text = wasm_bindgen_futures::JsFuture::from(resp.text().map_err(|_| "Read failed")?)
        .await
        .map_err(|_| "Read failed")?
        .as_string()
        .unwrap_or_default();

    if !resp.ok() {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
            if let Some(d) = v.get("detail").and_then(|d| d.as_str()) {
                return Err(d.to_string());
            }
        }
        return Err(format!("HTTP {}", resp.status()));
    }

    serde_json::from_str::<T>(&text).map_err(|e| format!("Invalid JSON response: {}", e))
}

async fn parse_error_status(resp: gloo_net::http::Response) -> String {
    let status = resp.status();
    if let Ok(val) = resp.json::<serde_json::Value>().await {
        if let Some(detail) = val.get("detail").and_then(|d| d.as_str()) {
            return detail.to_string();
        }
    }
    let _ = REFRESH_TOKEN_KEY;
    format!("HTTP error {}", status)
}

pub fn url_encode(input: &str) -> String {
    js_sys::encode_uri_component(input)
        .as_string()
        .unwrap_or_else(|| input.to_string())
}
