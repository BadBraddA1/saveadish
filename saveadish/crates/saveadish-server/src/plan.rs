use crate::db::{today, Db};
use crate::error::{ApiError, ApiResult};
use chrono::{Datelike, Duration, Local, NaiveDate, Weekday};
use serde_json::{json, Value};

const DAY_NAMES: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];
const STALE_DAYS: i64 = 21;

pub fn parse_day(value: Option<&str>) -> ApiResult<NaiveDate> {
    match value.map(str::trim).filter(|item| !item.is_empty()) {
        None => Ok(Local::now().date_naive()),
        Some(text) => NaiveDate::parse_from_str(text, "%Y-%m-%d")
            .map_err(|_| ApiError::bad_request("Use a week date like 2026-12-20.")),
    }
}

pub fn week_start(day: NaiveDate) -> NaiveDate {
    let offset = match day.weekday() {
        Weekday::Sun => 0,
        Weekday::Mon => 1,
        Weekday::Tue => 2,
        Weekday::Wed => 3,
        Weekday::Thu => 4,
        Weekday::Fri => 5,
        Weekday::Sat => 6,
    };
    day - Duration::days(offset)
}

pub fn get_plan(db: &Db, org_id: i64, start: NaiveDate) -> ApiResult<Value> {
    let start = week_start(start);
    let slots = db.meal_slots(org_id, &start.format("%Y-%m-%d").to_string())?;
    let meals_per_day = db.meals_per_day(org_id)?;
    let mut days = Vec::new();
    for (index, name) in DAY_NAMES.iter().enumerate() {
        let day = start + Duration::days(index as i64);
        let mut meals = Vec::new();
        for slot in 0..meals_per_day {
            let recipe_id = slots.get(&(index as i64, slot)).copied().flatten();
            meals.push(json!({
                "slot": slot,
                "label": slot_label(meals_per_day, slot),
                "recipe": recipe_card(db, recipe_id)?,
            }));
        }
        let recipe_id = slots.get(&(index as i64, 0)).copied().flatten();
        days.push(json!({
            "day": index,
            "name": name,
            "date": day.format("%Y-%m-%d").to_string(),
            "recipe": recipe_card(db, recipe_id)?,
            "meals": meals,
        }));
    }
    Ok(json!({
        "week_start": start.format("%Y-%m-%d").to_string(),
        "week_end": (start + Duration::days(6)).format("%Y-%m-%d").to_string(),
        "days": days,
        "org_id": org_id,
        "meals_per_day": meals_per_day,
        "suggestions": suggestions(db, org_id, start)?,
    }))
}

fn slot_label(meals_per_day: i64, slot: i64) -> &'static str {
    match (meals_per_day, slot) {
        (1, _) => "Meal",
        (2, 0) => "Lunch",
        (2, _) => "Dinner",
        (_, 0) => "Breakfast",
        (_, 1) => "Lunch",
        (_, 2) => "Dinner",
        _ => "Snack",
    }
}

pub fn set_slot(
    db: &Db,
    org_id: i64,
    start: NaiveDate,
    day: i64,
    slot: i64,
    recipe_id: Option<i64>,
) -> ApiResult<Value> {
    if !(0..=6).contains(&day) {
        return Err(ApiError::bad_request(
            "Pick a day from Sunday through Saturday.",
        ));
    }
    let meals_per_day = db.meals_per_day(org_id)?;
    if !(0..meals_per_day).contains(&slot) {
        return Err(ApiError::bad_request("That meal slot is not turned on."));
    }
    let start = week_start(start);
    if let Some(recipe_id) = recipe_id {
        if db.get_recipe(recipe_id)?.is_none() {
            return Err(ApiError::not_found("That recipe is not in the book."));
        }
        db.set_slot(
            org_id,
            &start.format("%Y-%m-%d").to_string(),
            day,
            slot,
            recipe_id,
        )?;
    } else {
        db.clear_slot(org_id, &start.format("%Y-%m-%d").to_string(), day, slot)?;
    }
    get_plan(db, org_id, start)
}

pub fn move_slot(
    db: &Db,
    org_id: i64,
    start: NaiveDate,
    from_day: i64,
    to_day: i64,
    slot: i64,
) -> ApiResult<Value> {
    if !(0..=6).contains(&from_day) || !(0..=6).contains(&to_day) {
        return Err(ApiError::bad_request(
            "Pick a day from Sunday through Saturday.",
        ));
    }
    let start = week_start(start);
    let key = start.format("%Y-%m-%d").to_string();
    let current = db.meal_slots(org_id, &key)?;
    let moving = current.get(&(from_day, slot)).copied().flatten();
    let target = current.get(&(to_day, slot)).copied().flatten();
    if moving.is_none() && target.is_none() {
        return get_plan(db, org_id, start);
    }
    db.clear_slot(org_id, &key, from_day, slot)?;
    db.clear_slot(org_id, &key, to_day, slot)?;
    if let Some(recipe_id) = target {
        db.set_slot(org_id, &key, from_day, slot, recipe_id)?;
    }
    if let Some(recipe_id) = moving {
        db.set_slot(org_id, &key, to_day, slot, recipe_id)?;
    }
    get_plan(db, org_id, start)
}

pub fn auto_plan(
    db: &Db,
    user: &crate::db::User,
    org_id: i64,
    start: NaiveDate,
) -> ApiResult<Value> {
    let start = week_start(start);
    let plan = get_plan(db, org_id, start)?;
    let mut empty = Vec::new();
    let mut already = Vec::new();
    for day in plan["days"].as_array().unwrap_or(&Vec::new()) {
        let day_num = day.get("day").and_then(Value::as_i64).unwrap_or(0);
        for meal in day
            .get("meals")
            .and_then(Value::as_array)
            .unwrap_or(&Vec::new())
        {
            let slot = meal.get("slot").and_then(Value::as_i64).unwrap_or(0);
            if let Some(id) = meal.pointer("/recipe/id").and_then(Value::as_i64) {
                already.push(id);
            } else {
                empty.push((day_num, slot));
            }
        }
    }
    let last = db.last_cooked_map()?;
    let today = Local::now().date_naive();
    let mut ranked = Vec::new();
    for recipe in visible_recipes(db, user)? {
        let id = recipe.get("id").and_then(Value::as_i64).unwrap_or(0);
        if already.contains(&id) {
            continue;
        }
        if !db.recipe_counts_as_meal(id)? {
            continue;
        }
        let title = recipe
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_lowercase();
        ranked.push((
            age_days(last.get(&id).map(String::as_str), today),
            title,
            id,
        ));
    }
    ranked.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut filled = Vec::new();
    for ((day, slot), item) in empty.into_iter().zip(ranked.into_iter()) {
        set_slot(db, org_id, start, day, slot, Some(item.2))?;
        filled.push(day);
    }
    let mut result = get_plan(db, org_id, start)?;
    if let Some(obj) = result.as_object_mut() {
        obj.insert("filled_days".into(), json!(filled));
    }
    Ok(result)
}

pub fn log_cook(
    db: &Db,
    recipe_id: i64,
    user_id: i64,
    cooked_on: Option<&str>,
) -> ApiResult<Value> {
    let day = cooked_on
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("");
    let day = if day.is_empty() {
        today()
    } else {
        NaiveDate::parse_from_str(day, "%Y-%m-%d")
            .map_err(|_| ApiError::bad_request("Use a date like 2026-12-23."))?;
        day.to_string()
    };
    db.log_cook(recipe_id, user_id, &day)?;
    db.get_recipe(recipe_id)?
        .ok_or_else(|| ApiError::not_found("That recipe is not in the book."))
}

fn visible_recipes(db: &Db, user: &crate::db::User) -> ApiResult<Vec<Value>> {
    let recipes = db.list_recipes("", "")?;
    let Some(ids) = db.visible_recipe_ids(user)? else {
        return Ok(recipes);
    };
    Ok(recipes
        .into_iter()
        .filter(|recipe| {
            recipe
                .get("id")
                .and_then(Value::as_i64)
                .map(|id| ids.contains(&id))
                .unwrap_or(false)
        })
        .collect())
}

fn suggestions(db: &Db, org_id: i64, start: NaiveDate) -> ApiResult<Vec<Value>> {
    let planned = db.planned_recipe_ids(org_id, &start.format("%Y-%m-%d").to_string())?;
    let last = db.last_cooked_map()?;
    let today = Local::now().date_naive();
    let mut found = Vec::new();
    for recipe in db.list_recipes("", "")? {
        let id = recipe.get("id").and_then(Value::as_i64).unwrap_or(0);
        let share = db.recipe_share_payload(id)?;
        let owner = share.get("org_id").and_then(Value::as_i64);
        let visibility = share
            .get("visibility")
            .and_then(Value::as_str)
            .unwrap_or("org");
        let shared = share
            .get("shared_org_ids")
            .and_then(Value::as_array)
            .map(|items| items.iter().any(|item| item.as_i64() == Some(org_id)))
            .unwrap_or(false);
        if owner != Some(org_id) && visibility != "community" && !shared {
            continue;
        }
        if planned.contains(&id) {
            continue;
        }
        if !db.recipe_counts_as_meal(id)? {
            continue;
        }
        let cooked = last.get(&id).map(String::as_str);
        let age = age_days(cooked, today);
        if age < STALE_DAYS {
            continue;
        }
        let reason = if cooked.is_some() {
            let weeks = (age / 7).max(1);
            format!(
                "You have not cooked this in {weeks} week{}.",
                if weeks != 1 { "s" } else { "" }
            )
        } else {
            "You have not cooked this yet.".to_string()
        };
        found.push(json!({
            "id": id,
            "title": recipe.get("title").cloned().unwrap_or(Value::String(String::new())),
            "photo_url": recipe.get("photo_url").cloned().unwrap_or(Value::String(String::new())),
            "last_cooked": cooked.unwrap_or(""),
            "days_since_cooked": if age >= 10_000 { Value::Null } else { json!(age) },
            "reason": reason,
        }));
    }
    found.sort_by(|a, b| {
        let age_a = a
            .get("days_since_cooked")
            .and_then(Value::as_i64)
            .unwrap_or(10_000);
        let age_b = b
            .get("days_since_cooked")
            .and_then(Value::as_i64)
            .unwrap_or(10_000);
        let title_a = a
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_lowercase();
        let title_b = b
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_lowercase();
        age_b.cmp(&age_a).then(title_a.cmp(&title_b))
    });
    Ok(found)
}

fn recipe_card(db: &Db, recipe_id: Option<i64>) -> ApiResult<Value> {
    let Some(recipe_id) = recipe_id else {
        return Ok(Value::Null);
    };
    let Some(recipe) = db.get_recipe(recipe_id)? else {
        return Ok(Value::Null);
    };
    Ok(json!({
        "id": recipe.get("id").cloned().unwrap_or(Value::Null),
        "title": recipe.get("title").cloned().unwrap_or(Value::String(String::new())),
        "photo_url": recipe.get("photo_url").cloned().unwrap_or(Value::String(String::new())),
        "last_cooked": recipe.get("last_cooked").cloned().unwrap_or(Value::String(String::new())),
        "days_since_cooked": recipe.get("days_since_cooked").cloned().unwrap_or(Value::Null),
    }))
}

fn age_days(cooked_on: Option<&str>, today: NaiveDate) -> i64 {
    let Some(cooked_on) = cooked_on.filter(|value| !value.is_empty()) else {
        return 10_000;
    };
    match NaiveDate::parse_from_str(cooked_on, "%Y-%m-%d") {
        Ok(then) => (today - then).num_days(),
        Err(_) => 10_000,
    }
}
