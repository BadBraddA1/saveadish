use crate::netcheck::assert_public_url;
use reqwest::blocking::Client;
use reqwest::redirect::Policy;
use std::time::Duration;
use url::Url;

pub const MAX_HTML_BYTES: usize = 4_000_000;
pub const MAX_IMAGE_BYTES: usize = 12_000_000;
const USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Saveadish/1.0";

pub struct Fetched {
    pub body: Vec<u8>,
    pub content_type: String,
    pub final_url: String,
}

pub fn fetch_html(url: &str) -> Result<(String, String), String> {
    let fetched = fetch_bytes(url, MAX_HTML_BYTES, "text/html,application/xhtml+xml")?;
    let content_type = fetched.content_type.as_str();
    if !content_type.is_empty()
        && !content_type.contains("html")
        && !content_type.contains("xml")
        && content_type != "text/plain"
    {
        return Err("That link did not return a web page.".into());
    }
    Ok((
        String::from_utf8_lossy(&fetched.body).into_owned(),
        fetched.final_url,
    ))
}

pub fn fetch_image(url: &str) -> Result<Vec<u8>, String> {
    let fetched = fetch_bytes(url, MAX_IMAGE_BYTES, "image/*")?;
    if !fetched.content_type.is_empty() && !fetched.content_type.starts_with("image/") {
        return Err("The photo link did not return an image.".into());
    }
    Ok(fetched.body)
}

pub fn fetch_text(url: &str, limit: usize) -> Result<String, String> {
    let fetched = fetch_bytes(url, limit, "text/plain,*/*")?;
    Ok(String::from_utf8_lossy(&fetched.body).into_owned())
}

pub fn fetch_bytes(url: &str, limit: usize, accept: &str) -> Result<Fetched, String> {
    let client = Client::builder()
        .redirect(Policy::none())
        .timeout(Duration::from_secs(25))
        .user_agent(USER_AGENT)
        .build()
        .map_err(|_| "The website did not answer.".to_string())?;
    let mut current = assert_public_url(url).map_err(|err| err)?.to_string();
    for _ in 0..6 {
        let parsed = assert_public_url(&current)?;
        let response = client
            .get(parsed.as_str())
            .header("Accept", accept)
            .send()
            .map_err(|_| "The website did not answer.".to_string())?;
        let status = response.status();
        if status.is_redirection() {
            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|value| value.to_str().ok())
                .ok_or_else(|| "The website redirected without a new address.".to_string())?;
            current = join_url(parsed.as_str(), location)?;
            continue;
        }
        if !status.is_success() {
            return Err(format!(
                "The website answered with status {}.",
                status.as_u16()
            ));
        }
        if let Some(length) = response.content_length() {
            if length as usize > limit {
                return Err("That page is too large to import.".into());
            }
        }
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("")
            .split(';')
            .next()
            .unwrap_or("")
            .trim()
            .to_lowercase();
        let final_url = response.url().to_string();
        let body = response
            .bytes()
            .map_err(|_| "The website did not answer.".to_string())?;
        if body.len() > limit {
            return Err("That page is too large to import.".into());
        }
        return Ok(Fetched {
            body: body.to_vec(),
            content_type,
            final_url,
        });
    }
    Err("The website redirected too many times.".into())
}

fn join_url(base: &str, location: &str) -> Result<String, String> {
    let base = Url::parse(base)
        .map_err(|_| "The website redirected without a new address.".to_string())?;
    base.join(location)
        .map(|url| url.to_string())
        .map_err(|_| "The website redirected without a new address.".to_string())
}
