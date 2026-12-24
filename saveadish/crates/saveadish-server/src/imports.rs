use crate::auth::photo_name;
use crate::db::Db;
use crate::error::{ApiError, ApiResult};
use crate::netcheck::assert_public_url;
use crate::parse_text::{draft_to_value, heuristic_recipe, normalize_draft};
use crate::reader::{read_recipe, reader_config, reader_ready};
use crate::social::import_social;
use crate::website::{import_website, is_social};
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
                let worker = db.clone();
                let id = import_id.clone();
                let outcome = tokio::task::spawn_blocking(move || run_import(&worker, &id)).await;
                match outcome {
                    Ok(Ok(())) => {}
                    Ok(Err(err)) => {
                        let _ = db.update_import(
                            &import_id,
                            Some("failed"),
                            Some(""),
                            Some(&err.detail),
                            None,
                        );
                    }
                    Err(_) => {
                        let _ = db.update_import(
                            &import_id,
                            Some("failed"),
                            Some(""),
                            Some("The import stopped unexpectedly."),
                            None,
                        );
                    }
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
    db.update_import(
        import_id,
        Some("running"),
        Some("Starting the import"),
        Some(""),
        None,
    )?;
    let draft = match kind.as_str() {
        "url" => import_url(
            db,
            import_id,
            payload.get("url").and_then(Value::as_str).unwrap_or(""),
        )?,
        "text" => import_text(
            db,
            import_id,
            payload.get("text").and_then(Value::as_str).unwrap_or(""),
        )?,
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
    let draft = maybe_clean(db, import_id, draft, None)?;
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
    let draft = if is_social(parsed.as_str()) {
        import_social(db, parsed.as_str(), &|message| {
            let _ = db.update_import(import_id, Some("running"), Some(message), Some(""), None);
        })
        .map_err(ApiError::bad_request)?
    } else {
        db.update_import(
            import_id,
            Some("running"),
            Some("Reading the recipe page"),
            Some(""),
            None,
        )?;
        import_website(db, parsed.as_str()).map_err(ApiError::bad_request)?
    };
    let messy =
        draft.title.trim().is_empty() || draft.ingredients.is_empty() || draft.steps.is_empty();
    let draft = if messy {
        maybe_clean(db, import_id, draft, None)?
    } else {
        draft
    };
    Ok(draft_to_value(&normalize_draft(draft)))
}

fn import_photo(db: &Db, import_id: &str, path: &str) -> ApiResult<Value> {
    let photo_path = Path::new(path);
    if !photo_path.exists() {
        return Err(ApiError::bad_request(
            "The photo did not arrive. Try again.",
        ));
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
    let image = std::fs::read(db.config.photo_dir.join(&saved)).unwrap_or(data);
    let mut draft = RecipeDraft {
        photo_name: saved,
        source_name: "Photo".into(),
        warnings: vec![
            "Read the photo on the review screen and fill in anything the reader missed.".into(),
        ],
        ..RecipeDraft::default()
    };
    if !reader_ready(&reader_config(db)) {
        draft
            .warnings
            .push("No recipe reader is set, so type what the photo says.".into());
        return Ok(draft_to_value(&normalize_draft(draft)));
    }
    draft = maybe_clean(db, import_id, draft, Some(&image))?;
    Ok(draft_to_value(&normalize_draft(draft)))
}

fn maybe_clean(
    db: &Db,
    import_id: &str,
    mut draft: RecipeDraft,
    image: Option<&[u8]>,
) -> ApiResult<RecipeDraft> {
    if !reader_ready(&reader_config(db)) {
        return Ok(draft);
    }
    let label = if reader_config(db).provider == "gemini" {
        "Cleaning up with Google"
    } else {
        "Cleaning up the recipe"
    };
    db.update_import(import_id, Some("running"), Some(label), Some(""), None)?;
    let source = if draft.raw_import.trim().is_empty() {
        [
            draft.title.clone(),
            draft
                .ingredients
                .iter()
                .map(|item| item.display_line())
                .collect::<Vec<_>>()
                .join("\n"),
            draft
                .steps
                .iter()
                .map(|step| step.text.clone())
                .collect::<Vec<_>>()
                .join("\n"),
        ]
        .join("\n")
    } else {
        draft.raw_import.clone()
    };
    match read_recipe(
        db,
        &source.chars().take(20_000).collect::<String>(),
        image,
        "image/jpeg",
        &draft,
    ) {
        Ok(cleaned) => Ok(cleaned),
        Err(_) => {
            draft.warnings.push(
                "The reader could not clean this up. Edit the recipe on this screen before saving."
                    .into(),
            );
            Ok(draft)
        }
    }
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
