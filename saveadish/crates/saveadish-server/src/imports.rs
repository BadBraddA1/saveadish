use crate::auth::photo_name;
use crate::db::Db;
use crate::error::{ApiError, ApiResult};
use crate::netcheck::assert_public_url;
use crate::parse_text::{draft_to_value, heuristic_recipe, normalize_draft};
use image::ImageReader;
use saveadish_core::RecipeDraft;
use serde_json::Value;
use std::io::Cursor;
use std::path::Path;
use tokio::sync::mpsc;

#[derive(Clone)]
pub struct ImportQueue {
    tx: mpsc::UnboundedSender<String>,
}

impl ImportQueue {
    pub fn start(db: Db) -> Self {
        let (tx, mut rx) = mpsc::unbounded_channel::<String>();
        tokio::spawn(async move {
            while let Some(import_id) = rx.recv().await {
                if let Err(err) = run_import(&db, &import_id) {
                    let _ = db.update_import(
                        &import_id,
                        Some("failed"),
                        Some(""),
                        Some(&err.detail),
                        None,
                    );
                }
            }
        });
        Self { tx }
    }

    pub fn enqueue(&self, import_id: String) {
        let _ = self.tx.send(import_id);
    }
}

pub fn save_payload(db: &Db, import_id: &str, payload: &Value) -> ApiResult<()> {
    let path = db.config.import_dir.join(format!("{import_id}.json"));
    std::fs::write(path, serde_json::to_vec(payload)?)?;
    Ok(())
}

pub fn save_upload(db: &Db, import_id: &str, data: &[u8]) -> ApiResult<String> {
    let path = db.config.import_dir.join(format!("{import_id}.upload"));
    std::fs::write(&path, data)?;
    Ok(path.to_string_lossy().to_string())
}

fn run_import(db: &Db, import_id: &str) -> ApiResult<()> {
    let Some(kind) = db.import_kind(import_id)? else {
        return Ok(());
    };
    let payload_path = db.config.import_dir.join(format!("{import_id}.json"));
    let payload: Value = if payload_path.exists() {
        serde_json::from_slice(&std::fs::read(&payload_path)?)?
    } else {
        Value::Object(Default::default())
    };
    db.update_import(import_id, Some("running"), Some("Starting the import"), Some(""), None)?;
    let draft = match kind.as_str() {
        "url" => import_url(db, import_id, payload.get("url").and_then(Value::as_str).unwrap_or(""))?,
        "text" => import_text(db, import_id, payload.get("text").and_then(Value::as_str).unwrap_or(""))?,
        "photo" => import_photo(
            db,
            import_id,
            payload.get("path").and_then(Value::as_str).unwrap_or(""),
        )?,
        _ => {
            return Err(ApiError::bad_request("That import type is not supported."));
        }
    };
    db.update_import(
        import_id,
        Some("review"),
        Some("Ready to review"),
        Some(""),
        Some(&serde_json::to_string(&draft)?),
    )?;
    Ok(())
}

fn import_text(db: &Db, import_id: &str, text: &str) -> ApiResult<Value> {
    let text = text.trim();
    if text.is_empty() {
        return Err(ApiError::bad_request("Paste the recipe text first."));
    }
    db.update_import(
        import_id,
        Some("running"),
        Some("Reading the pasted text"),
        Some(""),
        None,
    )?;
    let mut draft = heuristic_recipe(text);
    draft.source_name = "Pasted text".into();
    Ok(draft_to_value(&normalize_draft(draft)))
}

fn import_url(db: &Db, import_id: &str, url: &str) -> ApiResult<Value> {
    let url = url.trim();
    if url.is_empty() {
        return Err(ApiError::bad_request("Paste a link first."));
    }
    db.update_import(
        import_id,
        Some("running"),
        Some("Checking the link"),
        Some(""),
        None,
    )?;
    let parsed = assert_public_url(url).map_err(ApiError::bad_request)?;
    let host = parsed.host_str().unwrap_or("").to_string();
    let mut draft = RecipeDraft {
        title: String::new(),
        source_url: parsed.to_string(),
        source_name: host,
        raw_import: url.to_string(),
        warnings: vec![
            "Website import is not finished in this server yet. Paste the recipe text or type it on the review screen.".into(),
        ],
        ..RecipeDraft::default()
    };
    draft = normalize_draft(draft);
    Ok(draft_to_value(&draft))
}

fn import_photo(db: &Db, import_id: &str, path: &str) -> ApiResult<Value> {
    let photo_path = Path::new(path);
    if !photo_path.exists() {
        return Err(ApiError::bad_request("The photo did not arrive. Try again."));
    }
    db.update_import(
        import_id,
        Some("running"),
        Some("Saving the photo"),
        Some(""),
        None,
    )?;
    let data = std::fs::read(photo_path)?;
    let saved = save_image_bytes(db, &data)?;
    let mut warnings = vec![
        "Read the photo on the review screen and fill in anything the reader missed.".into(),
        "Photo reading is not finished in this server yet, so type what the photo says.".into(),
    ];
    if db.setting("ai_provider").unwrap_or_default() == "none"
        || db.setting("gemini_key").unwrap_or_default().is_empty()
    {
        warnings.push("No recipe reader is set, so type what the photo says.".into());
    }
    let draft = RecipeDraft {
        photo_name: saved,
        source_name: "Photo".into(),
        warnings,
        ..RecipeDraft::default()
    };
    Ok(draft_to_value(&normalize_draft(draft)))
}

pub fn save_image_bytes(db: &Db, data: &[u8]) -> ApiResult<String> {
    let reader = ImageReader::new(Cursor::new(data))
        .with_guessed_format()
        .map_err(|_| ApiError::bad_request("That file is not a photo the recipe box can keep."))?;
    let image = reader
        .decode()
        .map_err(|_| ApiError::bad_request("That file is not a photo the recipe box can keep."))?;
    let image = image.thumbnail(1600, 1600).to_rgb8();
    let name = photo_name();
    std::fs::create_dir_all(&db.config.photo_dir)?;
    image
        .save(db.config.photo_dir.join(&name))
        .map_err(|_| ApiError::bad_request("That file is not a photo the recipe box can keep."))?;
    Ok(name)
}
