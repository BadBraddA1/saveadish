use crate::backup::{backup_zip, export_json, printable};
use crate::config::{APP_NAME, COOKIE_NAME, GEMINI_MODEL, MAX_UPLOAD_BYTES};
use crate::db::{public_import, Db, User};
use crate::error::{ApiError, ApiResult};
use crate::grocery;
use crate::imports::{save_payload, save_upload};
use crate::plan;
use crate::AppState;
use axum::body::Bytes;
use axum::extract::{FromRequest, Multipart, Path, Query, Request, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode, Uri};
use axum::response::{Html, IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::Path as FsPath;

#[derive(Deserialize, Default)]
pub struct RecipeListQuery {
    q: Option<String>,
    tag: Option<String>,
    category: Option<String>,
}

#[derive(Deserialize, Default)]
pub struct ServingsQuery {
    servings: Option<String>,
}

#[derive(Deserialize, Default)]
pub struct WeekQuery {
    week: Option<String>,
    org: Option<i64>,
}

#[derive(Deserialize, Default)]
pub struct GroceryQuery {
    org: Option<i64>,
}

pub async fn health() -> Json<Value> {
    Json(json!({"ok": true, "name": APP_NAME}))
}

pub async fn setup_status(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    state.db.init()?;
    Ok(Json(json!({"needed": state.db.user_count()? == 0})))
}

pub async fn setup(
    State(state): State<AppState>,
    headers: HeaderMap,
    uri: Uri,
    body: Bytes,
) -> ApiResult<Response> {
    state.db.init()?;
    if state.db.user_count()? != 0 {
        return Err(ApiError::conflict("This recipe box is already set up."));
    }
    let body = parse_json(&body)?;
    let user = state.db.create_user(
        str_field(&body, "username"),
        display_name(&body),
        str_field(&body, "password"),
        "admin",
    )?;
    state.db.init()?;
    let token = state.db.create_session(user.id)?;
    Ok(session_json(
        &headers,
        &uri,
        &token,
        json!({"user": user, "token": token}),
    ))
}

pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    uri: Uri,
    body: Bytes,
) -> ApiResult<Response> {
    let body = parse_json(&body)?;
    let Some(user) = state
        .db
        .verify_login(str_field(&body, "username"), str_field(&body, "password"))?
    else {
        return Err(ApiError::unauthorized(
            "That username or password did not match.",
        ));
    };
    let token = state.db.create_session(user.id)?;
    let public = state
        .db
        .get_user(user.id)?
        .ok_or_else(|| ApiError::unauthorized("That username or password did not match."))?;
    Ok(session_json(
        &headers,
        &uri,
        &token,
        json!({"user": public, "token": token}),
    ))
}

pub async fn logout(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Response> {
    state
        .db
        .delete_session(request_token(&headers).as_deref())?;
    let mut response = Json(json!({"ok": true})).into_response();
    response.headers_mut().insert(
        header::SET_COOKIE,
        HeaderValue::from_str(&format!(
            "{COOKIE_NAME}=; HttpOnly; SameSite=Lax; Max-Age=0; Path=/"
        ))
        .unwrap(),
    );
    Ok(response)
}

pub async fn me(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let user = current_user(&state.db, &headers)?;
    Ok(Json(json!({
        "user": user,
        "orgs": state.db.list_orgs_for(&user)?,
    })))
}

pub async fn list_recipes(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<RecipeListQuery>,
) -> ApiResult<Json<Value>> {
    let user = current_user(&state.db, &headers)?;
    let mut recipes = state.db.list_recipes_filtered(
        query.q.as_deref().unwrap_or(""),
        query.tag.as_deref().unwrap_or(""),
        query.category.as_deref().unwrap_or(""),
    )?;
    if let Some(ids) = state.db.visible_recipe_ids(&user)? {
        recipes.retain(|recipe| {
            recipe
                .get("id")
                .and_then(Value::as_i64)
                .map(|id| ids.contains(&id))
                .unwrap_or(false)
        });
    }
    for recipe in &mut recipes {
        if let Some(id) = recipe.get("id").and_then(Value::as_i64) {
            if let Some(obj) = recipe.as_object_mut() {
                obj.insert("share".into(), state.db.recipe_share_payload(id)?);
            }
        }
    }
    Ok(Json(json!({
        "recipes": recipes,
        "tags": state.db.list_tags()?,
        "categories": state.db.list_categories_for(&user)?,
    })))
}

pub async fn create_recipe(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<Json<Value>> {
    let user = current_user(&state.db, &headers)?;
    let body = parse_json(&body)?;
    let org_id = body
        .get("org_id")
        .and_then(Value::as_i64)
        .unwrap_or(state.db.default_org_id(&user)?);
    if !state.db.can_manage_org(&user, org_id)? && !state.db.org_ids_for(user.id)?.contains(&org_id)
    {
        return Err(ApiError::forbidden("That family unit is not yours."));
    }
    let recipe = state.db.save_recipe(&body, user.id, None)?;
    if let Some(id) = recipe.get("id").and_then(Value::as_i64) {
        state.db.assign_new_recipe(id, org_id)?;
        if let Some(category_ids) = state.db.category_ids_from_body(&body) {
            state.db.set_recipe_categories(id, &category_ids)?;
        }
    }
    let recipe = state
        .db
        .get_recipe(recipe.get("id").and_then(Value::as_i64).unwrap_or(0))?
        .unwrap_or(recipe);
    if let Some(import_id) = body.get("import_id").and_then(Value::as_str) {
        if !import_id.is_empty() {
            state
                .db
                .update_import(import_id, Some("saved"), Some("Saved"), None, None)?;
        }
    } else if let Some(import_id) = body.get("import_id").and_then(Value::as_i64) {
        state.db.update_import(
            &import_id.to_string(),
            Some("saved"),
            Some("Saved"),
            None,
            None,
        )?;
    }
    Ok(Json(json!({"recipe": recipe})))
}

pub async fn read_recipe(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(recipe_id): Path<i64>,
    Query(query): Query<ServingsQuery>,
) -> ApiResult<Json<Value>> {
    let user = current_user(&state.db, &headers)?;
    require_read(&state.db, &user, recipe_id)?;
    let recipe = if let Some(raw) = query
        .servings
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        let servings = raw
            .parse::<f64>()
            .map_err(|_| ApiError::bad_request("Use a servings number like 8."))?;
        if servings <= 0.0 {
            return Err(ApiError::bad_request("Use a servings number like 8."));
        }
        state.db.get_recipe_scaled(recipe_id, servings)?
    } else {
        state.db.get_recipe(recipe_id)?
    };
    let mut recipe =
        recipe.ok_or_else(|| ApiError::not_found("That recipe is not in the book."))?;
    attach_share(&state.db, &mut recipe)?;
    if let Some(obj) = recipe.as_object_mut() {
        obj.insert(
            "can_edit".into(),
            json!(state.db.recipe_access(&user, recipe_id)?.1),
        );
    }
    Ok(Json(json!({"recipe": recipe})))
}

pub async fn update_recipe(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(recipe_id): Path<i64>,
    body: Bytes,
) -> ApiResult<Json<Value>> {
    let user = current_user(&state.db, &headers)?;
    require_edit(&state.db, &user, recipe_id)?;
    let body = parse_json(&body)?;
    state.db.save_recipe(&body, user.id, Some(recipe_id))?;
    if let Some(category_ids) = state.db.category_ids_from_body(&body) {
        state.db.set_recipe_categories(recipe_id, &category_ids)?;
    }
    let mut recipe = state
        .db
        .get_recipe(recipe_id)?
        .ok_or_else(|| ApiError::not_found("That recipe is not in the book."))?;
    attach_share(&state.db, &mut recipe)?;
    Ok(Json(json!({"recipe": recipe})))
}

pub async fn remove_recipe(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(recipe_id): Path<i64>,
) -> ApiResult<Json<Value>> {
    let user = current_user(&state.db, &headers)?;
    require_edit(&state.db, &user, recipe_id)?;
    state.db.delete_recipe(recipe_id)?;
    Ok(Json(json!({"ok": true})))
}

pub async fn mark_cooked(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(recipe_id): Path<i64>,
    body: Bytes,
) -> ApiResult<Json<Value>> {
    let user = current_user(&state.db, &headers)?;
    require_read(&state.db, &user, recipe_id)?;
    let body = if body.is_empty() {
        json!({})
    } else if headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .starts_with("application/json")
    {
        parse_json(&body)?
    } else {
        json!({})
    };
    let recipe = plan::log_cook(
        &state.db,
        recipe_id,
        user.id,
        body.get("cooked_on").and_then(Value::as_str),
    )?;
    Ok(Json(json!({"recipe": recipe})))
}

pub async fn read_plan(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<WeekQuery>,
) -> ApiResult<Json<Value>> {
    let user = current_user(&state.db, &headers)?;
    let org_id = plan_org(&state.db, &user, query.org)?;
    let start = plan::parse_day(query.week.as_deref())?;
    Ok(Json(
        json!({"plan": plan::get_plan(&state.db, org_id, start)?}),
    ))
}

pub async fn write_slot(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<Json<Value>> {
    let user = current_user(&state.db, &headers)?;
    let body = parse_json(&body)?;
    let org_id = plan_org(&state.db, &user, body.get("org_id").and_then(Value::as_i64))?;
    let start = plan::parse_day(body.get("week_start").and_then(Value::as_str))?;
    let day = json_i64(body.get("day"))
        .ok_or_else(|| ApiError::bad_request("That meal could not be placed."))?;
    let slot = json_i64(body.get("slot")).unwrap_or(0);
    let recipe_id = match body.get("recipe_id") {
        None | Some(Value::Null) => None,
        Some(Value::String(text)) if text.trim().is_empty() => None,
        Some(Value::Number(number)) => number.as_i64(),
        Some(Value::String(text)) => text.parse().ok(),
        _ => return Err(ApiError::bad_request("That meal could not be placed.")),
    };
    if let Some(recipe_id) = recipe_id {
        require_read(&state.db, &user, recipe_id)?;
    }
    let plan = plan::set_slot(&state.db, org_id, start, day, slot, recipe_id)?;
    Ok(Json(json!({"plan": plan})))
}

pub async fn move_meal(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<Json<Value>> {
    let user = current_user(&state.db, &headers)?;
    let body = parse_json(&body)?;
    let org_id = plan_org(&state.db, &user, body.get("org_id").and_then(Value::as_i64))?;
    let start = plan::parse_day(body.get("week_start").and_then(Value::as_str))?;
    let from_day = json_i64(body.get("from_day"))
        .ok_or_else(|| ApiError::bad_request("That meal could not be moved."))?;
    let to_day = json_i64(body.get("to_day"))
        .ok_or_else(|| ApiError::bad_request("That meal could not be moved."))?;
    let slot = json_i64(body.get("slot")).unwrap_or(0);
    let plan = plan::move_slot(&state.db, org_id, start, from_day, to_day, slot)?;
    Ok(Json(json!({"plan": plan})))
}

pub async fn auto_meal_plan(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<Json<Value>> {
    let user = current_user(&state.db, &headers)?;
    let body = if body.is_empty() {
        json!({})
    } else {
        parse_json(&body)?
    };
    let org_id = plan_org(&state.db, &user, body.get("org_id").and_then(Value::as_i64))?;
    let start = plan::parse_day(body.get("week_start").and_then(Value::as_str))?;
    Ok(Json(
        json!({"plan": plan::auto_plan(&state.db, &user, org_id, start)?}),
    ))
}

pub async fn list_grocery(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<GroceryQuery>,
) -> ApiResult<Json<Value>> {
    let user = current_user(&state.db, &headers)?;
    let org_id = plan_org(&state.db, &user, query.org)?;
    Ok(Json(json!({
        "org_id": org_id,
        "items": state.db.list_grocery(org_id)?,
    })))
}

pub async fn add_grocery(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<Json<Value>> {
    let user = current_user(&state.db, &headers)?;
    let body = parse_json(&body)?;
    let org_id = plan_org(&state.db, &user, body.get("org_id").and_then(Value::as_i64))?;
    let item = state.db.add_grocery(
        org_id,
        user.id,
        str_field(&body, "text"),
        "",
        str_field(&body, "quantity"),
        str_field(&body, "store"),
    )?;
    Ok(Json(json!({
        "item": item,
        "items": state.db.list_grocery(org_id)?,
        "org_id": org_id,
    })))
}

pub async fn grocery_from_week(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<Json<Value>> {
    let user = current_user(&state.db, &headers)?;
    let body = if body.is_empty() {
        json!({})
    } else {
        parse_json(&body)?
    };
    let org_id = plan_org(&state.db, &user, body.get("org_id").and_then(Value::as_i64))?;
    let start = plan::parse_day(body.get("week_start").and_then(Value::as_str))?;
    let (items, added) = grocery::add_from_week(&state.db, org_id, user.id, start)?;
    Ok(Json(json!({
        "org_id": org_id,
        "items": items,
        "added": added,
    })))
}

pub async fn clear_checked_grocery(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<Json<Value>> {
    let user = current_user(&state.db, &headers)?;
    let body = if body.is_empty() {
        json!({})
    } else {
        parse_json(&body)?
    };
    let org_id = plan_org(&state.db, &user, body.get("org_id").and_then(Value::as_i64))?;
    let cleared = state.db.clear_checked_grocery(org_id)?;
    Ok(Json(json!({
        "org_id": org_id,
        "items": state.db.list_grocery(org_id)?,
        "cleared": cleared,
    })))
}

pub async fn update_grocery(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(item_id): Path<i64>,
    body: Bytes,
) -> ApiResult<Json<Value>> {
    let user = current_user(&state.db, &headers)?;
    let current = state.db.grocery_item(item_id)?;
    let org_id = current.get("org_id").and_then(Value::as_i64).unwrap_or(0);
    plan_org(&state.db, &user, Some(org_id))?;
    let body = parse_json(&body)?;
    let text = body.get("text").and_then(Value::as_str);
    let checked = body.get("checked").and_then(Value::as_bool);
    let quantity = body.get("quantity").and_then(Value::as_str);
    let store = body.get("store").and_then(Value::as_str);
    let item = state
        .db
        .update_grocery(item_id, text, checked, quantity, store)?;
    Ok(Json(json!({
        "item": item,
        "items": state.db.list_grocery(org_id)?,
        "org_id": org_id,
    })))
}

pub async fn remove_grocery(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(item_id): Path<i64>,
) -> ApiResult<Json<Value>> {
    let user = current_user(&state.db, &headers)?;
    let current = state.db.grocery_item(item_id)?;
    let org_id = current.get("org_id").and_then(Value::as_i64).unwrap_or(0);
    plan_org(&state.db, &user, Some(org_id))?;
    state.db.delete_grocery(item_id)?;
    Ok(Json(json!({
        "ok": true,
        "items": state.db.list_grocery(org_id)?,
        "org_id": org_id,
    })))
}

pub async fn photo(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(name): Path<String>,
) -> ApiResult<Response> {
    let user = current_user(&state.db, &headers)?;
    if let Some(recipe_id) = state.db.photo_recipe_id(&name)? {
        require_read(&state.db, &user, recipe_id)?;
    }
    let path = state.db.photo_path(&name)?;
    if !path.exists() {
        return Err(ApiError::not_found("Photo not found."));
    }
    let bytes = std::fs::read(path)?;
    let mut response = bytes.into_response();
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("image/jpeg"));
    Ok(response)
}

pub async fn start_import(
    State(state): State<AppState>,
    headers: HeaderMap,
    request: Request,
) -> ApiResult<Json<Value>> {
    let user = current_user(&state.db, &headers)?;
    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_string();
    if content_type.contains("application/json") {
        let bytes = axum::body::to_bytes(request.into_body(), MAX_UPLOAD_BYTES + 1024)
            .await
            .map_err(|_| ApiError::bad_request("That request was not valid JSON."))?;
        let body = parse_json(&bytes)?;
        if let Some(url) = body
            .get("url")
            .and_then(Value::as_str)
            .filter(|v| !v.is_empty())
        {
            return Ok(Json(
                json!({"import": queue_import(&state, user.id, "url", json!({"url": url}))?}),
            ));
        }
        if let Some(text) = body
            .get("text")
            .and_then(Value::as_str)
            .filter(|v| !v.is_empty())
        {
            return Ok(Json(
                json!({"import": queue_import(&state, user.id, "text", json!({"text": text}))?}),
            ));
        }
        return Err(ApiError::bad_request(
            "Paste a link, paste text, or choose a photo.",
        ));
    }

    if content_type.contains("application/x-www-form-urlencoded") {
        let bytes = axum::body::to_bytes(request.into_body(), MAX_UPLOAD_BYTES + 1024)
            .await
            .map_err(|_| ApiError::bad_request("Paste a link, paste text, or choose a photo."))?;
        let fields = parse_urlencoded(&bytes);
        if let Some(url) = fields
            .get("url")
            .map(String::as_str)
            .filter(|v| !v.is_empty())
        {
            return Ok(Json(
                json!({"import": queue_import(&state, user.id, "url", json!({"url": url}))?}),
            ));
        }
        if let Some(text) = fields
            .get("text")
            .map(String::as_str)
            .filter(|v| !v.is_empty())
        {
            return Ok(Json(
                json!({"import": queue_import(&state, user.id, "text", json!({"text": text}))?}),
            ));
        }
        return Err(ApiError::bad_request(
            "Paste a link, paste text, or choose a photo.",
        ));
    }

    let mut multipart = Multipart::from_request(request, &state)
        .await
        .map_err(|_| ApiError::bad_request("Paste a link, paste text, or choose a photo."))?;
    let mut url = None;
    let mut text = None;
    let mut photo = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| ApiError::bad_request("Paste a link, paste text, or choose a photo."))?
    {
        let name = field.name().unwrap_or("").to_string();
        if name == "photo" {
            let data = field
                .bytes()
                .await
                .map_err(|_| ApiError::bad_request("The photo did not arrive. Try again."))?;
            if data.len() > MAX_UPLOAD_BYTES {
                return Err(ApiError::bad_request("That photo is too large."));
            }
            photo = Some(data.to_vec());
        } else if name == "url" {
            url = Some(
                field
                    .text()
                    .await
                    .map_err(|_| ApiError::bad_request("Paste a link first."))?,
            );
        } else if name == "text" {
            text = Some(
                field
                    .text()
                    .await
                    .map_err(|_| ApiError::bad_request("Paste the recipe text first."))?,
            );
        }
    }
    if let Some(data) = photo {
        let import_id = state.db.create_import(user.id, "photo")?;
        let path = save_upload(&state.db, &import_id, &data)?;
        save_payload(&state.db, &import_id, &json!({"path": path}))?;
        state.imports.enqueue(import_id.clone());
        let job = state
            .db
            .get_import(&import_id)?
            .ok_or_else(|| ApiError::internal("The import could not be loaded."))?;
        return Ok(Json(json!({"import": public_import(&job)})));
    }
    if let Some(url) = url.filter(|value| !value.trim().is_empty()) {
        return Ok(Json(
            json!({"import": queue_import(&state, user.id, "url", json!({"url": url}))?}),
        ));
    }
    if let Some(text) = text.filter(|value| !value.trim().is_empty()) {
        return Ok(Json(
            json!({"import": queue_import(&state, user.id, "text", json!({"text": text}))?}),
        ));
    }
    Err(ApiError::bad_request(
        "Paste a link, paste text, or choose a photo.",
    ))
}

pub async fn read_import(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(import_id): Path<String>,
) -> ApiResult<Json<Value>> {
    let user = current_user(&state.db, &headers)?;
    let job = state.db.get_import(&import_id)?;
    let owner = state.db.import_owner(&import_id)?;
    match (job, owner) {
        (Some(job), Some(owner)) if owner == user.id || user.role == "admin" => {
            Ok(Json(json!({"import": public_import(&job)})))
        }
        _ => Err(ApiError::not_found("That import was not found.")),
    }
}

pub async fn list_imports(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    admin_user(&state.db, &headers)?;
    let imports = state
        .db
        .list_imports()?
        .iter()
        .map(public_import)
        .collect::<Vec<_>>();
    Ok(Json(json!({"imports": imports})))
}

pub async fn export(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    current_user(&state.db, &headers)?;
    Ok(Json(export_json(&state.db)?))
}

pub async fn print_recipe(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(recipe_id): Path<i64>,
) -> ApiResult<Html<String>> {
    let user = current_user(&state.db, &headers)?;
    require_read(&state.db, &user, recipe_id)?;
    let recipe = state
        .db
        .get_recipe(recipe_id)?
        .ok_or_else(|| ApiError::not_found("That recipe is not in the book."))?;
    Ok(Html(printable(&recipe)))
}

pub async fn download_backup(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    admin_user(&state.db, &headers)?;
    let data = backup_zip(&state.db)?;
    let mut response = data.into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/zip"),
    );
    response.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=saveadish-backup.zip"),
    );
    Ok(response)
}

pub async fn settings(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    admin_user(&state.db, &headers)?;
    Ok(Json(settings_payload(&state.db)?))
}

pub async fn save_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<Json<Value>> {
    admin_user(&state.db, &headers)?;
    let body = parse_json(&body)?;
    let allowed = [
        "ai_provider",
        "gemini_key",
        "gemini_model",
        "openai_key",
        "openai_model",
        "anthropic_key",
        "anthropic_model",
        "local_url",
        "local_model",
        "custom_url",
        "custom_key",
        "custom_model",
        "public_url",
        "instagram_cookies",
        "whisper_model",
    ];
    if let Some(obj) = body.as_object() {
        for (key, value) in obj {
            if !allowed.contains(&key.as_str()) {
                continue;
            }
            let text = match value {
                Value::Null => String::new(),
                Value::String(text) => text.clone(),
                other => other.to_string(),
            };
            if key.ends_with("_key") && text.is_empty() {
                continue;
            }
            state.db.set_setting(key, &text)?;
        }
    }
    if state.db.setting("ai_provider")?.is_empty() {
        state.db.set_setting("ai_provider", "gemini")?;
    }
    Ok(Json(settings_payload(&state.db)?))
}

pub async fn users(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let user = current_user(&state.db, &headers)?;
    if user.role != "admin" && !manages_any_org(&state.db, &user)? {
        return Err(ApiError::forbidden("Only a family admin can do that."));
    }
    Ok(Json(json!({
        "users": state.db.list_people(&user)?,
        "orgs": state.db.list_orgs_for(&user)?,
    })))
}

pub async fn add_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<Json<Value>> {
    let actor = current_user(&state.db, &headers)?;
    let body = parse_json(&body)?;
    let org_id = body
        .get("org_id")
        .and_then(Value::as_i64)
        .unwrap_or(state.db.default_org_id(&actor)?);
    if !state.db.can_manage_org(&actor, org_id)? {
        return Err(ApiError::forbidden("Only a family admin can do that."));
    }
    let role = if actor.role == "admin" && str_field(&body, "role") == "admin" {
        "admin"
    } else {
        "member"
    };
    let user = state.db.create_user(
        str_field(&body, "username"),
        str_field(&body, "display_name"),
        str_field(&body, "password"),
        role,
    )?;
    let org_role = if str_field(&body, "org_role") == "admin" {
        "admin"
    } else {
        "member"
    };
    state.db.set_member(org_id, user.id, org_role)?;
    Ok(Json(json!({"user": user})))
}

pub async fn update_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(user_id): Path<i64>,
    body: Bytes,
) -> ApiResult<Json<Value>> {
    let actor = current_user(&state.db, &headers)?;
    if actor.role != "admin" && !shares_managed_org(&state.db, &actor, user_id)? {
        return Err(ApiError::forbidden("Only a family admin can do that."));
    }
    let body = parse_json(&body)?;
    let role = if actor.role == "admin" {
        body.get("role").and_then(Value::as_str)
    } else {
        None
    };
    let user = state.db.update_person(
        user_id,
        body.get("display_name").and_then(Value::as_str),
        role,
        body.get("password").and_then(Value::as_str),
        body.get("disabled").and_then(Value::as_bool),
    )?;
    if let Some(org_id) = body.get("org_id").and_then(Value::as_i64) {
        if !state.db.can_manage_org(&actor, org_id)? {
            return Err(ApiError::forbidden("Only a family admin can do that."));
        }
        state.db.set_member(
            org_id,
            user_id,
            body.get("org_role")
                .and_then(Value::as_str)
                .unwrap_or("member"),
        )?;
    }
    Ok(Json(json!({"user": user})))
}

pub async fn list_orgs(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let user = current_user(&state.db, &headers)?;
    Ok(Json(json!({"orgs": state.db.list_orgs_for(&user)?})))
}

pub async fn add_org(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<Json<Value>> {
    admin_user(&state.db, &headers)?;
    let body = parse_json(&body)?;
    let org = state.db.create_org(str_field(&body, "name"))?;
    Ok(Json(json!({"org": org})))
}

pub async fn rename_org(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(org_id): Path<i64>,
    body: Bytes,
) -> ApiResult<Json<Value>> {
    let user = current_user(&state.db, &headers)?;
    if !state.db.can_manage_org(&user, org_id)? {
        return Err(ApiError::forbidden("Only a family admin can do that."));
    }
    let body = parse_json(&body)?;
    if !str_field(&body, "name").is_empty() {
        state.db.rename_org(org_id, str_field(&body, "name"))?;
    }
    if let Some(count) = body.get("meals_per_day").and_then(Value::as_i64) {
        state.db.set_meals_per_day(org_id, count)?;
    }
    Ok(Json(json!({"ok": true})))
}

pub async fn list_categories(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let user = current_user(&state.db, &headers)?;
    Ok(Json(
        json!({"categories": state.db.list_categories_for(&user)?}),
    ))
}

pub async fn add_category(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<Json<Value>> {
    let user = current_user(&state.db, &headers)?;
    let body = parse_json(&body)?;
    let org_id = body
        .get("org_id")
        .and_then(Value::as_i64)
        .unwrap_or(state.db.default_org_id(&user)?);
    require_category_org(&state.db, &user, org_id)?;
    let category = state.db.create_category(
        org_id,
        str_field(&body, "name"),
        body.get("meal_plan")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    )?;
    Ok(Json(json!({"category": category})))
}

pub async fn update_category(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(category_id): Path<i64>,
    body: Bytes,
) -> ApiResult<Json<Value>> {
    let user = current_user(&state.db, &headers)?;
    let current = state.db.category(category_id)?;
    let org_id = current.get("org_id").and_then(Value::as_i64).unwrap_or(0);
    require_category_org(&state.db, &user, org_id)?;
    let body = parse_json(&body)?;
    let name = body.get("name").and_then(Value::as_str);
    let meal_plan = body.get("meal_plan").and_then(Value::as_bool);
    let category = state.db.update_category(category_id, name, meal_plan)?;
    Ok(Json(json!({"category": category})))
}

pub async fn remove_category(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(category_id): Path<i64>,
) -> ApiResult<Json<Value>> {
    let user = current_user(&state.db, &headers)?;
    let current = state.db.category(category_id)?;
    let org_id = current.get("org_id").and_then(Value::as_i64).unwrap_or(0);
    require_category_org(&state.db, &user, org_id)?;
    state.db.delete_category(category_id)?;
    Ok(Json(json!({"ok": true})))
}

fn require_category_org(db: &Db, user: &User, org_id: i64) -> ApiResult<()> {
    if user.role == "admin" || db.org_ids_for(user.id)?.contains(&org_id) {
        return Ok(());
    }
    Err(ApiError::forbidden("That family unit is not yours."))
}

pub async fn share_recipe(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(recipe_id): Path<i64>,
    body: Bytes,
) -> ApiResult<Json<Value>> {
    let user = current_user(&state.db, &headers)?;
    require_edit(&state.db, &user, recipe_id)?;
    let body = parse_json(&body)?;
    let shared = body
        .get("shared_org_ids")
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(Value::as_i64).collect::<Vec<_>>())
        .unwrap_or_default();
    state.db.set_recipe_share(
        recipe_id,
        body.get("org_id").and_then(Value::as_i64),
        str_field(&body, "visibility"),
        &shared,
    )?;
    let mut recipe = state
        .db
        .get_recipe(recipe_id)?
        .ok_or_else(|| ApiError::not_found("That recipe is not in the book."))?;
    attach_share(&state.db, &mut recipe)?;
    Ok(Json(json!({"recipe": recipe})))
}

pub async fn invite(
    State(state): State<AppState>,
    headers: HeaderMap,
    uri: Uri,
    body: Bytes,
) -> ApiResult<Json<Value>> {
    let user = current_user(&state.db, &headers)?;
    let body = if body.is_empty() {
        json!({})
    } else {
        parse_json(&body)?
    };
    let org_id = body
        .get("org_id")
        .and_then(Value::as_i64)
        .unwrap_or(state.db.default_org_id(&user)?);
    if !state.db.can_manage_org(&user, org_id)? {
        return Err(ApiError::forbidden("Only a family admin can do that."));
    }
    let token = if let Some(user_id) = body.get("user_id").and_then(Value::as_i64) {
        state.db.create_signin_invite(user.id, org_id, user_id)?
    } else {
        state.db.create_join_invite(
            user.id,
            org_id,
            str_field(&body, "display_name"),
            str_field(&body, "username"),
        )?
    };
    let base = family_base(&state.db, &headers, &uri)?;
    Ok(Json(json!({
        "token": token,
        "link": format!("{base}/invite/{token}"),
        "app_link": format!("saveadish://invite/{token}?server={}", urlencoding_lite(&base)),
        "server": base,
    })))
}

pub async fn invite_info(
    State(state): State<AppState>,
    headers: HeaderMap,
    uri: Uri,
    Path(token): Path<String>,
) -> ApiResult<Json<Value>> {
    match state.db.invite_record(&token)? {
        Some(invite) if !invite.spent => Ok(Json(json!({
            "ok": true,
            "kind": invite.kind,
            "display_name": invite.display_name,
            "username": invite.username,
            "server": family_base(&state.db, &headers, &uri)?,
        }))),
        _ => Err(ApiError::not_found("That invite is no longer good.")),
    }
}

pub async fn accept_invite(
    State(state): State<AppState>,
    headers: HeaderMap,
    uri: Uri,
    Path(token): Path<String>,
    body: Bytes,
) -> ApiResult<Response> {
    let invite = match state.db.invite_record(&token)? {
        Some(invite) if !invite.spent => invite,
        _ => return Err(ApiError::not_found("That invite is no longer good.")),
    };
    let body = parse_json(&body)?;
    let password = str_field(&body, "password");
    let user = if invite.kind == "signin" {
        let user_id = invite
            .user_id
            .ok_or_else(|| ApiError::not_found("That invite is no longer good."))?;
        match state.db.verify_login(&invite.username, password)? {
            Some(user) if user.id == user_id => user,
            _ => {
                return Err(ApiError::unauthorized(
                    "That password does not match this invite.",
                ))
            }
        }
    } else {
        state.db.create_user(
            &invite.username,
            &invite.display_name,
            password,
            "member",
        )?
    };
    state.db.use_invite(&token, user.id)?;
    if invite.kind != "signin" {
        if let Some(org_id) = invite.org_id.or(state.db.invite_org(&token)?) {
            state.db.set_member(org_id, user.id, "member")?;
        } else {
            state.db.init()?;
        }
    }
    let session = state.db.create_session(user.id)?;
    Ok(session_json(
        &headers,
        &uri,
        &session,
        json!({"user": user, "token": session}),
    ))
}

pub async fn apple_app_site_association() -> Response {
    let body = json!({
        "applinks": {
            "apps": [],
            "details": [{
                "appIDs": ["F5HPRRCC5H.us.saveadish.app"],
                "components": [
                    { "/": "/invite/*", "comment": "One-time invite links open the iPhone app" }
                ]
            }]
        }
    });
    let mut response = Json(body).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    response
}

pub async fn spa(State(state): State<AppState>, uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    if let Some(web_dir) = &state.web_dir {
        if !path.is_empty() {
            if let Some(file) = safe_join(web_dir, path) {
                if file.is_file() {
                    return file_response(&file);
                }
            }
        }
        let index = web_dir.join("index.html");
        if index.is_file() {
            return file_response(&index);
        }
    }
    Html(placeholder_html()).into_response()
}

fn queue_import(state: &AppState, user_id: i64, kind: &str, payload: Value) -> ApiResult<Value> {
    let import_id = state.db.create_import(user_id, kind)?;
    save_payload(&state.db, &import_id, &payload)?;
    state.imports.enqueue(import_id.clone());
    let job = state
        .db
        .get_import(&import_id)?
        .ok_or_else(|| ApiError::internal("The import could not be loaded."))?;
    Ok(public_import(&job))
}

fn settings_payload(db: &Db) -> ApiResult<Value> {
    let provider = {
        let value = db.setting("ai_provider")?;
        if value.is_empty() {
            "gemini".into()
        } else {
            value
        }
    };
    let gemini_key = db.setting("gemini_key")?;
    let openai_key = db.setting("openai_key")?;
    let anthropic_key = db.setting("anthropic_key")?;
    let custom_key = db.setting("custom_key")?;
    let gemini_model = nonempty(db.setting("gemini_model")?, GEMINI_MODEL);
    let openai_model = nonempty(db.setting("openai_model")?, "gpt-4.1-mini");
    let anthropic_model = nonempty(db.setting("anthropic_model")?, "claude-sonnet-4-5");
    let local_url = nonempty(db.setting("local_url")?, "http://127.0.0.1:11434");
    let local_model = nonempty(db.setting("local_model")?, "llama3.2");
    let custom_url = db.setting("custom_url")?;
    let custom_model = db.setting("custom_model")?;
    let ready = match provider.as_str() {
        "none" => false,
        "gemini" => !gemini_key.is_empty(),
        "openai" => !openai_key.is_empty(),
        "anthropic" => !anthropic_key.is_empty(),
        "local" => !local_url.is_empty() && !local_model.is_empty(),
        "custom" => !custom_url.is_empty() && !custom_model.is_empty(),
        _ => false,
    };
    Ok(json!({
        "reader": {
            "provider": provider,
            "ready": ready,
            "favorite": "gemini",
            "gemini_model": gemini_model,
            "gemini_key_set": !gemini_key.is_empty(),
            "openai_key_set": !openai_key.is_empty(),
            "anthropic_key_set": !anthropic_key.is_empty(),
            "local_url": local_url,
            "local_model": local_model,
            "custom_url": custom_url,
            "custom_model": custom_model,
            "custom_key_set": !custom_key.is_empty(),
            "openai_model": openai_model,
            "anthropic_model": anthropic_model,
        },
        "public_url": db.setting("public_url")?,
        "instagram_cookies_set": !db.setting("instagram_cookies")?.is_empty(),
    }))
}

fn current_user(db: &Db, headers: &HeaderMap) -> ApiResult<User> {
    db.session_user(request_token(headers).as_deref())?
        .ok_or_else(|| ApiError::unauthorized("Sign in first."))
}

fn admin_user(db: &Db, headers: &HeaderMap) -> ApiResult<User> {
    let user = current_user(db, headers)?;
    if user.role != "admin" {
        return Err(ApiError::forbidden("Only the server admin can do that."));
    }
    Ok(user)
}

fn require_read(db: &Db, user: &User, recipe_id: i64) -> ApiResult<()> {
    if db.recipe_access(user, recipe_id)?.0 {
        Ok(())
    } else {
        Err(ApiError::not_found("That recipe is not in the book."))
    }
}

fn require_edit(db: &Db, user: &User, recipe_id: i64) -> ApiResult<()> {
    let (can_read, can_edit) = db.recipe_access(user, recipe_id)?;
    if can_edit {
        Ok(())
    } else if can_read {
        Err(ApiError::forbidden(
            "That recipe belongs to another family unit.",
        ))
    } else {
        Err(ApiError::not_found("That recipe is not in the book."))
    }
}

fn attach_share(db: &Db, recipe: &mut Value) -> ApiResult<()> {
    if let Some(id) = recipe.get("id").and_then(Value::as_i64) {
        if let Some(obj) = recipe.as_object_mut() {
            obj.insert("share".into(), db.recipe_share_payload(id)?);
        }
    }
    Ok(())
}

fn plan_org(db: &Db, user: &User, org_id: Option<i64>) -> ApiResult<i64> {
    let org_id = match org_id {
        Some(id) => id,
        None => db.default_org_id(user)?,
    };
    if user.role == "admin" || db.org_ids_for(user.id)?.contains(&org_id) {
        Ok(org_id)
    } else {
        Err(ApiError::forbidden("That family unit is not yours."))
    }
}

fn manages_any_org(db: &Db, user: &User) -> ApiResult<bool> {
    for org in db.list_orgs_for(user)? {
        if org.get("role").and_then(Value::as_str) == Some("admin") {
            return Ok(true);
        }
    }
    Ok(false)
}

fn shares_managed_org(db: &Db, actor: &User, user_id: i64) -> ApiResult<bool> {
    let theirs = db.org_ids_for(user_id)?;
    for org_id in db.org_ids_for(actor.id)? {
        if theirs.contains(&org_id) && db.can_manage_org(actor, org_id)? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn request_token(headers: &HeaderMap) -> Option<String> {
    if let Some(header) = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
    {
        if header.to_lowercase().starts_with("bearer ") {
            return Some(header[7..].trim().to_string());
        }
    }
    cookie_value(headers, COOKIE_NAME)
}

fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    let cookie = headers.get(header::COOKIE)?.to_str().ok()?;
    for part in cookie.split(';') {
        let part = part.trim();
        if let Some(value) = part.strip_prefix(&format!("{name}=")) {
            return Some(value.to_string());
        }
    }
    None
}

fn session_json(headers: &HeaderMap, uri: &Uri, token: &str, body: Value) -> Response {
    let mut response = Json(body).into_response();
    let secure = is_secure(headers, uri);
    let mut cookie = format!(
        "{COOKIE_NAME}={token}; HttpOnly; SameSite=Lax; Max-Age={}; Path=/",
        60 * 60 * 24 * 30
    );
    if secure {
        cookie.push_str("; Secure");
    }
    if let Ok(value) = HeaderValue::from_str(&cookie) {
        response.headers_mut().insert(header::SET_COOKIE, value);
    }
    response
}

fn is_secure(headers: &HeaderMap, uri: &Uri) -> bool {
    if uri.scheme_str() == Some("https") {
        return true;
    }
    headers
        .get("x-forwarded-proto")
        .and_then(|value| value.to_str().ok())
        .map(|value| value.eq_ignore_ascii_case("https"))
        .unwrap_or(false)
}

fn family_base(db: &Db, headers: &HeaderMap, uri: &Uri) -> ApiResult<String> {
    let public = db.setting("public_url")?;
    if !public.trim().is_empty() && !marketing_host(&public) {
        return Ok(public.trim().trim_end_matches('/').to_string());
    }
    let host = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("")
        .to_lowercase();
    if host == crate::config::PUBLIC_HOST || host == crate::config::OLD_HOST {
        return Ok(format!("https://{}", crate::config::PUBLIC_HOST));
    }
    Ok(request_base(headers, uri).trim_end_matches('/').to_string())
}

fn marketing_host(url: &str) -> bool {
    let host = url
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .split('/')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("")
        .to_lowercase();
    matches!(
        host.as_str(),
        "saveadish.com" | "www.saveadish.com" | "saveadish.app" | "www.saveadish.app"
    )
}

fn urlencoding_lite(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn request_base(headers: &HeaderMap, uri: &Uri) -> String {
    let scheme = if is_secure(headers, uri) {
        "https"
    } else {
        "http"
    };
    let host = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("127.0.0.1:8000");
    format!("{scheme}://{host}")
}

fn parse_json(body: &[u8]) -> ApiResult<Value> {
    if body.is_empty() {
        return Ok(json!({}));
    }
    serde_json::from_slice(body)
        .map_err(|_| ApiError::bad_request("That request was not valid JSON."))
}

fn parse_urlencoded(body: &[u8]) -> std::collections::HashMap<String, String> {
    let mut fields = std::collections::HashMap::new();
    let text = String::from_utf8_lossy(body);
    for pair in text.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        fields.insert(decode_form(key), decode_form(value));
    }
    fields
}

fn decode_form(value: &str) -> String {
    let replaced = value.replace('+', " ");
    let bytes = replaced.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = u8::from_str_radix(&replaced[i + 1..i + 3], 16) {
                out.push(hex);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn str_field<'a>(body: &'a Value, key: &str) -> &'a str {
    body.get(key).and_then(Value::as_str).unwrap_or("")
}

fn display_name(body: &Value) -> &str {
    let display = str_field(body, "display_name");
    if display.is_empty() {
        str_field(body, "username")
    } else {
        display
    }
}

fn json_i64(value: Option<&Value>) -> Option<i64> {
    match value {
        Some(Value::Number(number)) => number
            .as_i64()
            .or_else(|| number.as_f64().map(|v| v as i64)),
        Some(Value::String(text)) => text.parse().ok(),
        _ => None,
    }
}

fn nonempty(value: String, fallback: &str) -> String {
    if value.is_empty() {
        fallback.to_string()
    } else {
        value
    }
}

fn safe_join(root: &FsPath, rel: &str) -> Option<std::path::PathBuf> {
    if rel.contains("..") {
        return None;
    }
    Some(root.join(rel))
}

fn file_response(path: &FsPath) -> Response {
    match std::fs::read(path) {
        Ok(bytes) => {
            let mut response = bytes.into_response();
            let mime = mime_for(path);
            if let Ok(value) = HeaderValue::from_str(mime) {
                response.headers_mut().insert(header::CONTENT_TYPE, value);
            }
            response
        }
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

fn mime_for(path: &FsPath) -> &'static str {
    match path.extension().and_then(|ext| ext.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "ttf" => "font/ttf",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "wasm" => "application/wasm",
        "ico" => "image/x-icon",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn placeholder_html() -> &'static str {
    r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Saveadish</title>
  <style>
    body { font-family: Georgia, serif; background: #e7eee9; color: #12211c; margin: 0; }
    main { max-width: 40rem; margin: 12vh auto; padding: 0 1.5rem; }
    h1 { color: #1a3830; }
  </style>
</head>
<body>
  <main>
    <h1>Saveadish</h1>
    <p>The family recipe book server is running. The web app files are not installed yet.</p>
  </main>
</body>
</html>
"#
}
