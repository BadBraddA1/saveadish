use crate::db::Db;
use crate::fetch::{fetch_image, fetch_text};
use crate::imports::save_image_bytes;
use crate::parse_text::{heuristic_recipe, normalize_draft};
use saveadish_core::RecipeDraft;
use serde_json::Value;
use std::process::Command;
use url::Url;

pub fn import_social(db: &Db, url: &str, progress: &dyn Fn(&str)) -> Result<RecipeDraft, String> {
    progress("Opening the video");
    let info = extract_info(db, url)?;
    let title = info
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let description = info
        .get("description")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let mut source_text = description.clone();
    let mut draft = if description.is_empty() {
        RecipeDraft::default()
    } else {
        heuristic_recipe(&description)
    };
    if draft.ingredients.is_empty() || draft.steps.is_empty() {
        progress("Reading the captions");
        if let Some(caption_url) = subtitle_url(&info) {
            if let Ok(captions) = fetch_text(&caption_url, 1_500_000) {
                let captions = clean_captions(&captions);
                if !captions.is_empty() {
                    source_text = format!("{description}\n\n{captions}").trim().to_string();
                    draft = merge_spoken(draft, &captions);
                }
            }
        }
    }
    if source_text.trim().is_empty() {
        return Err(
            "The video opened, but it had no caption. Paste the caption or add a screenshot."
                .into(),
        );
    }
    if !title.is_empty() {
        draft.title = title;
    }
    let final_url = info
        .get("webpage_url")
        .and_then(Value::as_str)
        .unwrap_or(url)
        .to_string();
    draft.source_url = final_url.clone();
    draft.source_name = Url::parse(&final_url)
        .ok()
        .and_then(|parsed| parsed.host_str().map(str::to_string))
        .unwrap_or_default();
    draft.raw_import = source_text.chars().take(20_000).collect();
    if let Some(thumb) = info.get("thumbnail").and_then(Value::as_str) {
        progress("Saving the photo");
        if let Ok(bytes) = fetch_image(thumb) {
            if let Ok(name) = save_image_bytes(db, &bytes) {
                draft.photo_name = name;
            }
        }
    }
    draft.warnings.push(
        "Social videos often leave amounts out. Check every ingredient before saving.".into(),
    );
    Ok(normalize_draft(draft))
}

fn extract_info(db: &Db, url: &str) -> Result<Value, String> {
    let yt_dlp = which_yt_dlp().ok_or_else(|| {
        "The video importer is not installed on this server. Paste the caption or add a screenshot."
            .to_string()
    })?;
    let mut command = Command::new(yt_dlp);
    command.args([
        "--dump-single-json",
        "--no-warnings",
        "--skip-download",
        "--no-playlist",
    ]);
    if let Some(cookie_path) = cookie_file(db) {
        command.args(["--cookies", &cookie_path]);
    }
    command.arg(url);
    let output = command
        .output()
        .map_err(|_| "That social link could not be opened.".to_string())?;
    if !output.status.success() || output.stdout.is_empty() {
        return Err(
            "That social link could not be opened. Instagram and TikTok block downloads often. Take a screenshot or paste the caption instead.".into(),
        );
    }
    serde_json::from_slice(&output.stdout)
        .map_err(|_| "The video importer returned something that was not a recipe.".to_string())
}

fn which_yt_dlp() -> Option<String> {
    for candidate in [
        "yt-dlp",
        "/usr/local/bin/yt-dlp",
        "/opt/homebrew/bin/yt-dlp",
    ] {
        if Command::new(candidate)
            .arg("--version")
            .output()
            .map(|output| output.status.success())
            .unwrap_or(false)
        {
            return Some(candidate.to_string());
        }
    }
    None
}

fn cookie_file(db: &Db) -> Option<String> {
    let text = db.setting("instagram_cookies").unwrap_or_default();
    if text.trim().is_empty() {
        return None;
    }
    let path = db.config.import_dir.join("cookies.txt");
    std::fs::write(&path, text).ok()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Some(path.to_string_lossy().to_string())
}

fn subtitle_url(info: &Value) -> Option<String> {
    for bucket_name in ["subtitles", "automatic_captions"] {
        let Some(bucket) = info.get(bucket_name).and_then(Value::as_object) else {
            continue;
        };
        let mut langs: Vec<&String> = bucket
            .keys()
            .filter(|lang| *lang == "en" || lang.starts_with("en"))
            .collect();
        langs.sort();
        for lang in langs {
            let Some(tracks) = bucket.get(lang).and_then(Value::as_array) else {
                continue;
            };
            let preferred = tracks.iter().find(|track| {
                matches!(
                    track.get("ext").and_then(Value::as_str),
                    Some("vtt" | "srt")
                ) && track.get("url").and_then(Value::as_str).is_some()
            });
            let fallback = tracks
                .iter()
                .find(|track| track.get("url").and_then(Value::as_str).is_some());
            if let Some(track) = preferred.or(fallback) {
                return track.get("url").and_then(Value::as_str).map(str::to_string);
            }
        }
    }
    None
}

fn clean_captions(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.starts_with('{') {
        if let Ok(payload) = serde_json::from_str::<Value>(trimmed) {
            if let Some(events) = payload.get("events").and_then(Value::as_array) {
                let mut parts = Vec::new();
                for event in events {
                    let piece = event
                        .get("segs")
                        .and_then(Value::as_array)
                        .map(|segs| {
                            segs.iter()
                                .filter_map(|seg| seg.get("utf8").and_then(Value::as_str))
                                .collect::<String>()
                        })
                        .unwrap_or_default();
                    let piece = piece.split_whitespace().collect::<Vec<_>>().join(" ");
                    if !piece.is_empty() {
                        parts.push(piece);
                    }
                }
                return parts.join(" ");
            }
        }
    }
    trimmed
        .lines()
        .map(str::trim)
        .filter(|line| {
            !line.is_empty()
                && !line.starts_with("WEBVTT")
                && !line.contains("-->")
                && !line.chars().all(|ch| ch.is_ascii_digit())
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn merge_spoken(mut draft: RecipeDraft, spoken: &str) -> RecipeDraft {
    let spoken_draft = heuristic_recipe(spoken);
    if draft.ingredients.is_empty() && !spoken_draft.ingredients.is_empty() {
        draft.ingredients = spoken_draft.ingredients;
    }
    if draft.steps.is_empty() {
        if !spoken_draft.steps.is_empty() {
            draft.steps = spoken_draft.steps;
        } else {
            draft.steps = spoken
                .replace('\n', " ")
                .split(". ")
                .map(str::trim)
                .filter(|sentence| sentence.len() > 24)
                .map(|sentence| {
                    let mut step = saveadish_core::parse_step_line(sentence);
                    if !step.text.ends_with('.') {
                        step.text.push('.');
                    }
                    step
                })
                .collect();
        }
    }
    draft
}
