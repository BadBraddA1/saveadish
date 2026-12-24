use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use http_body_util::BodyExt;
use saveadish_server::config::Config;
use saveadish_server::{app, AppState};
use serde_json::{json, Value};
use std::time::Duration;
use tower::ServiceExt;

const PASSWORD: &str = "family-test-pass";
const PYTHON_HASH: &str =
    "pbkdf2$0123456789abcdef0123456789abcdef$2da384ad4c3dab491f2e70557feaccbf7e4917e5e0708b315daaa790441b9fca";

struct TestApp {
    router: axum::Router,
    _dir: tempfile::TempDir,
}

impl TestApp {
    async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let config = Config::new(dir.path().to_path_buf(), None, 0);
        let state = AppState::new(config).unwrap();
        Self {
            router: app(state),
            _dir: dir,
        }
    }

    async fn json(
        &self,
        method: &str,
        path: &str,
        body: Option<Value>,
        token: Option<&str>,
    ) -> (StatusCode, Value, axum::http::HeaderMap) {
        let mut builder = Request::builder().method(method).uri(path);
        if body.is_some() {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
        }
        if let Some(token) = token {
            builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        let request = builder
            .body(match body {
                Some(value) => Body::from(serde_json::to_vec(&value).unwrap()),
                None => Body::empty(),
            })
            .unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let value = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap_or(Value::String(
                String::from_utf8_lossy(&bytes).to_string(),
            ))
        };
        (status, value, headers)
    }
}

async fn setup_admin(app: &TestApp) -> String {
    let (status, body, headers) = app
        .json(
            "POST",
            "/api/setup",
            Some(json!({
                "username": "adin",
                "display_name": "Adin",
                "password": PASSWORD
            })),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(headers.get(header::SET_COOKIE).is_some());
    body["token"].as_str().unwrap().to_string()
}

async fn wait_for_import(app: &TestApp, token: &str, import_id: &str) -> Value {
    for _ in 0..160 {
        let (status, body, _) = app
            .json("GET", &format!("/api/imports/{import_id}"), None, Some(token))
            .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let job = body["import"].clone();
        let state = job["status"].as_str().unwrap_or("");
        if matches!(state, "review" | "failed" | "saved") {
            return job;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("import {import_id} did not finish");
}

#[tokio::test]
async fn health_and_placeholder() {
    let app = TestApp::new().await;
    let (status, body, _) = app.json("GET", "/api/health", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({"ok": true, "name": "Saveadish"}));

    let request = Request::builder()
        .uri("/")
        .body(Body::empty())
        .unwrap();
    let response = app.router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers().get(header::CACHE_CONTROL).unwrap(),
        "no-store"
    );
}

#[tokio::test]
async fn setup_login_and_auth() {
    let app = TestApp::new().await;
    let (status, body, _) = app.json("GET", "/api/setup", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({"needed": true}));

    let token = setup_admin(&app).await;
    let (status, body, _) = app.json("GET", "/api/setup", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({"needed": false}));

    let (status, _, _) = app
        .json(
            "POST",
            "/api/setup",
            Some(json!({"username":"nina","display_name":"Nina","password": PASSWORD})),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (status, body, _) = app.json("GET", "/api/recipes", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(body["detail"].as_str().unwrap().len() > 0);

    let (status, body, _) = app
        .json(
            "POST",
            "/api/login",
            Some(json!({"username":"adin","password":"wrong-password"})),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["detail"], "That username or password did not match.");

    let (status, body, headers) = app
        .json(
            "POST",
            "/api/login",
            Some(json!({"username":"adin","password": PASSWORD})),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let cookie = headers
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    assert!(cookie.contains("rb_session="));

    let (status, body, _) = app.json("GET", "/api/me", None, Some(&token)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["user"]["username"], "adin");

    let cookie_pair = cookie.split(';').next().unwrap();
    let request = Request::builder()
        .uri("/api/me")
        .header(header::COOKIE, cookie_pair)
        .body(Body::empty())
        .unwrap();
    let response = app.router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn recipes_structured_and_legacy_and_scale() {
    let app = TestApp::new().await;
    let token = setup_admin(&app).await;

    let (status, body, _) = app
        .json(
            "POST",
            "/api/recipes",
            Some(json!({
                "title": "Tomato Soup",
                "servings": "4",
                "ingredients": ["2 cups tomatoes", "1 cup water"],
                "steps": ["Simmer the tomatoes.", "Serve hot."],
                "tags": ["soup"]
            })),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let recipe = &body["recipe"];
    assert_eq!(recipe["title"], "Tomato Soup");
    assert!(recipe["ingredients"].as_array().unwrap()[0].is_object());
    assert_eq!(recipe["ingredient_lines"].as_array().unwrap().len(), 2);
    assert_eq!(recipe["step_lines"][0], "Simmer the tomatoes.");
    let id = recipe["id"].as_i64().unwrap();

    let (status, body, _) = app
        .json(
            "POST",
            "/api/recipes",
            Some(json!({
                "title": "Cornbread",
                "ingredients": [{
                    "amount": "1",
                    "unit": "cup",
                    "item": "cornmeal",
                    "prep": "",
                    "optional": false,
                    "original": "1 cup cornmeal"
                }],
                "steps": [{"text": "Bake until golden.", "timer_minutes": null}],
                "tags": ["bread"]
            })),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (status, body, _) = app.json("GET", "/api/recipes?q=tomato", None, Some(&token)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["recipes"].as_array().unwrap().len(), 1);
    assert_eq!(body["recipes"][0]["title"], "Tomato Soup");

    let (status, body, _) = app
        .json("GET", &format!("/api/recipes/{id}?servings=8"), None, Some(&token))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["recipe"]["servings_count"], 8.0);
    let (status, saved, _) = app
        .json("GET", &format!("/api/recipes/{id}"), None, Some(&token))
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(saved["recipe"]["servings"], "4");
}

#[tokio::test]
async fn pasted_text_import_and_plan() {
    let app = TestApp::new().await;
    let token = setup_admin(&app).await;
    let pasted = "Tomato Soup\n\nIngredients\n2 cups tomatoes\n1 cup water\n\nSteps\nSimmer the tomatoes.\nServe hot.\n";
    let (status, body, _) = app
        .json(
            "POST",
            "/api/imports",
            Some(json!({"text": pasted})),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let job = wait_for_import(&app, &token, body["import"]["id"].as_str().unwrap()).await;
    assert_eq!(job["status"], "review", "{job}");
    assert_eq!(job["draft"]["title"], "Tomato Soup");
    assert_eq!(job["draft"]["source_name"], "Pasted text");
    assert!(job["draft"]["ingredient_lines"]
        .as_array()
        .unwrap()
        .iter()
        .any(|line| line.as_str().unwrap_or("").contains("tomatoes")));

    let request = Request::builder()
        .method("POST")
        .uri("/api/imports")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(
            "text=Oatmeal%0A%0AIngredients%0A1%20cup%20oats%0A%0ASteps%0ACook%20the%20oats.",
        ))
        .unwrap();
    let response = app.router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let started: Value = serde_json::from_slice(&bytes).unwrap();
    let form_job = wait_for_import(&app, &token, started["import"]["id"].as_str().unwrap()).await;
    assert_eq!(form_job["status"], "review", "{form_job}");
    assert_eq!(form_job["draft"]["title"], "Oatmeal");

    let (status, body, _) = app
        .json(
            "POST",
            "/api/recipes",
            Some(json!({
                "title": "Tomato Soup",
                "ingredients": ["tomatoes"],
                "steps": ["Simmer."]
            })),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let soup_id = body["recipe"]["id"].as_i64().unwrap();
    let (_status, body, _) = app
        .json(
            "POST",
            "/api/recipes",
            Some(json!({
                "title": "Cornbread",
                "ingredients": ["cornmeal"],
                "steps": ["Bake."]
            })),
            Some(&token),
        )
        .await;
    let bread_id = body["recipe"]["id"].as_i64().unwrap();

    let (status, body, _) = app
        .json(
            "POST",
            &format!("/api/recipes/{soup_id}/cooked"),
            Some(json!({"cooked_on": "2026-12-01"})),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["recipe"]["last_cooked"], "2026-12-01");

    let (status, body, _) = app
        .json("GET", "/api/plan?week=2026-12-23", None, Some(&token))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["plan"]["week_start"], "2026-12-20");
    assert_eq!(body["plan"]["days"].as_array().unwrap().len(), 7);

    let (status, _, _) = app
        .json(
            "PUT",
            "/api/plan/slot",
            Some(json!({"week_start": "2026-12-20", "day": 1, "recipe_id": bread_id})),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, body, _) = app
        .json(
            "POST",
            "/api/plan/move",
            Some(json!({"week_start": "2026-12-20", "from_day": 1, "to_day": 3})),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body["plan"]["days"][1]["recipe"].is_null());
    assert_eq!(body["plan"]["days"][3]["recipe"]["title"], "Cornbread");
}

#[tokio::test]
async fn python_password_hash_still_works() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("recipes.sqlite");
    {
        let conn = rusqlite::Connection::open(&db_path).unwrap();
        conn.execute_batch(
            "CREATE TABLE users (
                id INTEGER PRIMARY KEY,
                username TEXT NOT NULL UNIQUE,
                display_name TEXT NOT NULL,
                password_hash TEXT NOT NULL,
                role TEXT NOT NULL DEFAULT 'member',
                created_at TEXT NOT NULL
            );",
        )
        .unwrap();
        conn.execute(
            "INSERT INTO users (username, display_name, password_hash, role, created_at)
             VALUES ('adin', 'Adin', ?1, 'admin', '2026-12-01T00:00:00+00:00')",
            [PYTHON_HASH],
        )
        .unwrap();
    }
    let config = Config::new(dir.path().to_path_buf(), None, 0);
    let state = AppState::new(config).unwrap();
    let router = app(state);
    let request = Request::builder()
        .method("POST")
        .uri("/api/login")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            serde_json::to_vec(&json!({"username":"adin","password": PASSWORD})).unwrap(),
        ))
        .unwrap();
    let response = router.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn migrates_legacy_ingredient_text() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("recipes.sqlite");
    {
        let conn = rusqlite::Connection::open(&db_path).unwrap();
        conn.execute_batch(
            r#"
            CREATE TABLE users (
              id INTEGER PRIMARY KEY, username TEXT NOT NULL UNIQUE, display_name TEXT NOT NULL,
              password_hash TEXT NOT NULL, role TEXT NOT NULL DEFAULT 'member', created_at TEXT NOT NULL
            );
            CREATE TABLE recipes (
              id INTEGER PRIMARY KEY, title TEXT NOT NULL, servings TEXT NOT NULL DEFAULT '',
              prep_time TEXT NOT NULL DEFAULT '', cook_time TEXT NOT NULL DEFAULT '',
              total_time TEXT NOT NULL DEFAULT '', notes TEXT NOT NULL DEFAULT '',
              source_url TEXT NOT NULL DEFAULT '', source_name TEXT NOT NULL DEFAULT '',
              raw_import TEXT NOT NULL DEFAULT '', photo_name TEXT NOT NULL DEFAULT '',
              created_by INTEGER, created_at TEXT NOT NULL, updated_at TEXT NOT NULL
            );
            CREATE TABLE ingredients (
              id INTEGER PRIMARY KEY, recipe_id INTEGER NOT NULL, position INTEGER NOT NULL, text TEXT NOT NULL
            );
            CREATE TABLE steps (
              id INTEGER PRIMARY KEY, recipe_id INTEGER NOT NULL, position INTEGER NOT NULL, text TEXT NOT NULL
            );
            INSERT INTO users VALUES (1, 'adin', 'Adin', 'x', 'admin', '2026-12-01T00:00:00+00:00');
            INSERT INTO recipes (id, title, servings, created_at, updated_at)
              VALUES (1, 'Soup', '4 servings', '2026-12-01T00:00:00+00:00', '2026-12-01T00:00:00+00:00');
            INSERT INTO ingredients (recipe_id, position, text) VALUES (1, 0, '2 cups tomatoes');
            INSERT INTO steps (recipe_id, position, text) VALUES (1, 0, 'Bake uncovered for 45 min');
            "#,
        )
        .unwrap();
    }
    let config = Config::new(dir.path().to_path_buf(), None, 0);
    let db = saveadish_server::db::Db::open(config).unwrap();
    let recipe = db.get_recipe(1).unwrap().unwrap();
    assert_eq!(recipe["ingredients"][0]["original"], "2 cups tomatoes");
    assert_eq!(recipe["ingredient_lines"][0], recipe["ingredients"][0]["original"].as_str().unwrap_or(""));
    let conn = rusqlite::Connection::open(dir.path().join("recipes.sqlite")).unwrap();
    let text: String = conn
        .query_row("SELECT text FROM ingredients WHERE id = 1", [], |row| row.get(0))
        .unwrap();
    assert_eq!(text, "2 cups tomatoes");
    let original: String = conn
        .query_row("SELECT original FROM ingredients WHERE id = 1", [], |row| row.get(0))
        .unwrap();
    assert_eq!(original, "2 cups tomatoes");
}

#[tokio::test]
async fn orgs_keep_family_books_apart_until_shared() {
    let app = TestApp::new().await;
    let admin = setup_admin(&app).await;
    let (status, body, _) = app
        .json(
            "POST",
            "/api/recipes",
            Some(json!({"title": "Family soup", "ingredients": ["salt"], "steps": ["Simmer."]})),
            Some(&admin),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let recipe_id = body["recipe"]["id"].as_i64().unwrap();

    let (status, body, _) = app
        .json("POST", "/api/orgs", Some(json!({"name": "Other family"})), Some(&admin))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let other_org = body["org"]["id"].as_i64().unwrap();

    let (status, body, _) = app
        .json(
            "POST",
            "/api/users",
            Some(json!({
                "username": "other",
                "display_name": "Other",
                "password": "other-family-pass",
                "org_id": other_org
            })),
            Some(&admin),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (status, body, _) = app
        .json(
            "POST",
            "/api/login",
            Some(json!({"username": "other", "password": "other-family-pass"})),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let other = body["token"].as_str().unwrap().to_string();

    let (status, body, _) = app.json("GET", "/api/recipes", None, Some(&other)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body["recipes"].as_array().unwrap().is_empty());

    let (status, _, _) = app
        .json("GET", &format!("/api/recipes/{recipe_id}"), None, Some(&other))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, body, _) = app
        .json(
            "PUT",
            &format!("/api/recipes/{recipe_id}/share"),
            Some(json!({"visibility": "community", "shared_org_ids": []})),
            Some(&admin),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (status, body, _) = app
        .json("GET", &format!("/api/recipes/{recipe_id}"), None, Some(&other))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["recipe"]["title"], "Family soup");
    assert_eq!(body["recipe"]["can_edit"], false);
}

#[tokio::test]
async fn admin_can_turn_on_more_meals_a_day() {
    let app = TestApp::new().await;
    let admin = setup_admin(&app).await;

    let (status, body, _) = app.json("GET", "/api/plan?week=2026-12-23", None, Some(&admin)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["plan"]["meals_per_day"], 1);
    assert_eq!(body["plan"]["days"][0]["meals"].as_array().unwrap().len(), 1);
    assert_eq!(body["plan"]["days"][0]["meals"][0]["label"], "Meal");

    let (status, body, _) = app
        .json(
            "PUT",
            "/api/orgs/1",
            Some(json!({"meals_per_day": 3})),
            Some(&admin),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (status, body, _) = app.json("GET", "/api/users", None, Some(&admin)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["orgs"][0]["meals_per_day"], 3);

    let (status, body, _) = app.json("GET", "/api/plan?week=2026-12-23", None, Some(&admin)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["plan"]["meals_per_day"], 3);
    let meals = body["plan"]["days"][0]["meals"].as_array().unwrap();
    assert_eq!(meals.len(), 3);
    assert_eq!(meals[0]["label"], "Breakfast");
    assert_eq!(meals[1]["label"], "Lunch");
    assert_eq!(meals[2]["label"], "Dinner");

    let (status, body, _) = app
        .json(
            "POST",
            "/api/recipes",
            Some(json!({"title": "Oatmeal", "ingredients": ["oats"], "steps": ["Cook."]})),
            Some(&admin),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let recipe_id = body["recipe"]["id"].as_i64().unwrap();

    let (status, body, _) = app
        .json(
            "PUT",
            "/api/plan/slot",
            Some(json!({"week_start": "2026-12-20", "day": 1, "slot": 2, "recipe_id": recipe_id})),
            Some(&admin),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["plan"]["days"][1]["meals"][2]["recipe"]["title"], "Oatmeal");
    assert!(body["plan"]["days"][1]["recipe"].is_null());

    let (status, body, _) = app
        .json(
            "PUT",
            "/api/orgs/1",
            Some(json!({"meals_per_day": 1})),
            Some(&admin),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, body, _) = app.json("GET", "/api/plan?week=2026-12-23", None, Some(&admin)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["plan"]["meals_per_day"], 1);
    assert_eq!(body["plan"]["days"][0]["meals"].as_array().unwrap().len(), 1);

    let (status, body, _) = app
        .json(
            "PUT",
            "/api/orgs/1",
            Some(json!({"meals_per_day": 5})),
            Some(&admin),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
}

#[tokio::test]
async fn categories_keep_desserts_out_of_meal_planning() {
    let app = TestApp::new().await;
    let admin = setup_admin(&app).await;

    let (status, body, _) = app.json("GET", "/api/categories", None, Some(&admin)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let categories = body["categories"].as_array().unwrap();
    let meals = categories.iter().find(|item| item["name"] == "Meals").unwrap();
    let desserts = categories.iter().find(|item| item["name"] == "Desserts").unwrap();
    assert_eq!(meals["meal_plan"], true);
    assert_eq!(desserts["meal_plan"], false);

    let (status, body, _) = app
        .json(
            "POST",
            "/api/recipes",
            Some(json!({
                "title": "Weeknight stew",
                "ingredients": ["beef"],
                "steps": ["Simmer."],
                "category_ids": [meals["id"]]
            })),
            Some(&admin),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["recipe"]["meal_plan"], true);

    let (status, body, _) = app
        .json(
            "POST",
            "/api/recipes",
            Some(json!({
                "title": "Lemon bars",
                "ingredients": ["lemon"],
                "steps": ["Bake."],
                "category_ids": [desserts["id"]]
            })),
            Some(&admin),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["recipe"]["meal_plan"], false);
    let dessert_id = body["recipe"]["id"].as_i64().unwrap();

    let (status, body, _) = app
        .json("GET", "/api/recipes?category=Desserts", None, Some(&admin))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let titles = body["recipes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["title"].as_str().unwrap().to_string())
        .collect::<Vec<_>>();
    assert_eq!(titles, vec!["Lemon bars".to_string()]);

    let (status, body, _) = app
        .json(
            "POST",
            "/api/recipes/1/cooked",
            Some(json!({"cooked_on": "2026-11-01"})),
            Some(&admin),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, body, _) = app
        .json(
            "POST",
            &format!("/api/recipes/{dessert_id}/cooked"),
            Some(json!({"cooked_on": "2026-11-01"})),
            Some(&admin),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (status, body, _) = app.json("GET", "/api/plan?week=2026-12-23", None, Some(&admin)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let suggestions = body["plan"]["suggestions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["title"].as_str().unwrap().to_string())
        .collect::<Vec<_>>();
    assert!(suggestions.contains(&"Weeknight stew".to_string()));
    assert!(!suggestions.contains(&"Lemon bars".to_string()));

    let (status, body, _) = app
        .json(
            "POST",
            "/api/categories",
            Some(json!({"name": "Brunch", "meal_plan": true})),
            Some(&admin),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["category"]["name"], "Brunch");
    assert_eq!(body["category"]["meal_plan"], true);
}

#[tokio::test]
async fn old_host_redirects() {
    let app = TestApp::new().await;
    let request = Request::builder()
        .uri("/recipes/7?servings=8")
        .header(header::HOST, "familyrecipes.bradd.us")
        .body(Body::empty())
        .unwrap();
    let response = app.router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::PERMANENT_REDIRECT);
    assert_eq!(
        response.headers().get(header::LOCATION).unwrap(),
        "https://saveadish.bradd.us/recipes/7?servings=8"
    );
}

#[tokio::test]
async fn backup_and_ssrf() {
    let app = TestApp::new().await;
    let token = setup_admin(&app).await;
    let (status, _, _) = app
        .json(
            "POST",
            "/api/recipes",
            Some(json!({"title":"Soup","ingredients":["water"],"steps":["Boil."]})),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let request = Request::builder()
        .uri("/api/backup.zip")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let response = app.router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    assert!(bytes.starts_with(b"PK"));

    let (status, body, _) = app
        .json(
            "POST",
            "/api/imports",
            Some(json!({"url": "http://127.0.0.1/recipe"})),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let job = wait_for_import(&app, &token, body["import"]["id"].as_str().unwrap()).await;
    assert_eq!(job["status"], "failed", "{job}");
    let error = job["error"].as_str().unwrap_or("").to_lowercase();
    assert!(error.contains("private") || error.contains("public"), "{job}");
}

#[tokio::test]
async fn photo_import_waits_for_review_without_a_reader() {
    let app = TestApp::new().await;
    let token = setup_admin(&app).await;
    let mut jpeg = Vec::new();
    let image = image::RgbImage::from_pixel(8, 8, image::Rgb([200, 80, 40]));
    image
        .write_to(&mut std::io::Cursor::new(&mut jpeg), image::ImageFormat::Jpeg)
        .unwrap();
    let boundary = "saveadish-photo-boundary";
    let mut body = Vec::new();
    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(b"Content-Disposition: form-data; name=\"photo\"; filename=\"card.jpg\"\r\n");
    body.extend_from_slice(b"Content-Type: image/jpeg\r\n\r\n");
    body.extend_from_slice(&jpeg);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    let request = Request::builder()
        .method("POST")
        .uri("/api/imports")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(body))
        .unwrap();
    let response = app.router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let started: Value = serde_json::from_slice(&bytes).unwrap();
    let job = wait_for_import(&app, &token, started["import"]["id"].as_str().unwrap()).await;
    assert_eq!(job["status"], "review", "{job}");
    assert_eq!(job["draft"]["source_name"], "Photo");
    assert!(job["draft"]["photo_name"].as_str().unwrap_or("").ends_with(".jpg"));
    let warnings = job["draft"]["warnings"].as_array().cloned().unwrap_or_default();
    assert!(warnings.iter().any(|item| item.as_str().unwrap_or("").contains("reader")));
}

#[tokio::test]
async fn invite_links_open_the_family_server() {
    let app = TestApp::new().await;
    let token = setup_admin(&app).await;
    let (status, _, _) = app
        .json(
            "PUT",
            "/api/settings",
            Some(json!({"public_url": "https://saveadish.com"})),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let request = Request::builder()
        .method("POST")
        .uri("/api/invites")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::HOST, "saveadish.bradd.us")
        .header("x-forwarded-proto", "https")
        .body(Body::from(
            serde_json::to_vec(&json!({"display_name": "Nina", "username": "nina"})).unwrap(),
        ))
        .unwrap();
    let response = app.router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    let link = body["link"].as_str().unwrap();
    let invite_token = body["token"].as_str().unwrap().to_string();
    assert!(link.starts_with("https://saveadish.bradd.us/invite/"), "{body}");
    assert!(invite_token.len() >= 40, "{invite_token}");
    assert_eq!(body["server"], "https://saveadish.bradd.us");
    assert!(body["app_link"]
        .as_str()
        .unwrap()
        .starts_with("saveadish://invite/"));
    assert!(body.get("phone_link").is_none());

    let (status, info, _) = app
        .json("GET", &format!("/api/invites/{invite_token}"), None, None)
        .await;
    assert_eq!(status, StatusCode::OK, "{info}");
    assert_eq!(info["display_name"], "Nina");
    assert_eq!(info["kind"], "join");

    let (status, joined, _) = app
        .json(
            "POST",
            &format!("/api/invites/{invite_token}"),
            Some(json!({"password": "nina-family-pass"})),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{joined}");
    assert_eq!(joined["user"]["username"], "nina");

    let (status, _, _) = app
        .json(
            "POST",
            &format!("/api/invites/{invite_token}"),
            Some(json!({"password": "nina-family-pass"})),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _, _) = app
        .json("GET", &format!("/api/invites/{invite_token}"), None, None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let request = Request::builder()
        .uri("/.well-known/apple-app-site-association")
        .body(Body::empty())
        .unwrap();
    let response = app.router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers().get(header::CONTENT_TYPE).unwrap(),
        "application/json"
    );
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let aasa: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        aasa["applinks"]["details"][0]["appIDs"][0],
        "F5HPRRCC5H.us.saveadish.app"
    );
}

#[tokio::test]
async fn shared_family_grocery_list() {
    let app = TestApp::new().await;
    let admin = setup_admin(&app).await;

    let (status, _, _) = app.json("GET", "/api/grocery", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, body, _) = app.json("GET", "/api/grocery", None, Some(&admin)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body["items"].as_array().unwrap().is_empty());

    let (status, body, _) = app
        .json(
            "POST",
            "/api/grocery",
            Some(json!({"text": "  milk  ", "quantity": " 2 ", "store": " Walmart "})),
            Some(&admin),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["item"]["text"], "milk");
    assert_eq!(body["item"]["quantity"], "2");
    assert_eq!(body["item"]["store"], "Walmart");
    assert_eq!(body["item"]["checked"], false);
    let milk_id = body["item"]["id"].as_i64().unwrap();

    let (status, body, _) = app
        .json(
            "PUT",
            &format!("/api/grocery/{milk_id}"),
            Some(json!({"quantity": "1 gal", "store": "Costco"})),
            Some(&admin),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["item"]["quantity"], "1 gal");
    assert_eq!(body["item"]["store"], "Costco");
    assert_eq!(body["item"]["checked"], false);

    let (status, body, _) = app
        .json(
            "PUT",
            &format!("/api/grocery/{milk_id}"),
            Some(json!({"checked": true})),
            Some(&admin),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["item"]["checked"], true);

    let (status, body, _) = app
        .json(
            "POST",
            "/api/recipes",
            Some(json!({
                "title": "Tomato Soup",
                "ingredients": ["2 cups tomatoes", "milk"],
                "steps": ["Simmer."]
            })),
            Some(&admin),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let soup_id = body["recipe"]["id"].as_i64().unwrap();
    let (status, _, _) = app
        .json(
            "PUT",
            "/api/plan/slot",
            Some(json!({"week_start": "2026-12-20", "day": 1, "recipe_id": soup_id})),
            Some(&admin),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let (status, body, _) = app
        .json(
            "POST",
            "/api/grocery/from-week",
            Some(json!({"week_start": "2026-12-23"})),
            Some(&admin),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["added"], 1);
    let texts: Vec<&str> = body["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["text"].as_str())
        .collect();
    assert!(texts.contains(&"milk"));
    assert!(texts.iter().any(|text| text.contains("tomatoes")));
    let tomatoes = body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["text"].as_str().unwrap_or("").contains("tomatoes"))
        .unwrap();
    assert!(
        tomatoes["quantity"]
            .as_str()
            .unwrap_or("")
            .contains('2'),
        "{tomatoes}"
    );

    let tomato_id = body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["text"].as_str().unwrap_or("").contains("tomatoes"))
        .and_then(|item| item["id"].as_i64())
        .unwrap();

    let (status, body, _) = app
        .json("POST", "/api/grocery/clear-checked", Some(json!({})), Some(&admin))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["cleared"], 1);
    assert!(!body["items"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| item["text"] == "milk"));

    let (status, body, _) = app
        .json("POST", "/api/orgs", Some(json!({"name": "Other family"})), Some(&admin))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let other_org = body["org"]["id"].as_i64().unwrap();
    let (status, _, _) = app
        .json(
            "POST",
            "/api/users",
            Some(json!({
                "username": "other",
                "display_name": "Other",
                "password": "other-family-pass",
                "org_id": other_org
            })),
            Some(&admin),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, body, _) = app
        .json(
            "POST",
            "/api/login",
            Some(json!({"username": "other", "password": "other-family-pass"})),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let other = body["token"].as_str().unwrap().to_string();

    let (status, body, _) = app.json("GET", "/api/grocery", None, Some(&other)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body["items"].as_array().unwrap().is_empty());

    let (status, _, _) = app
        .json("GET", "/api/grocery?org=1", None, Some(&other))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _, _) = app
        .json(
            "PUT",
            &format!("/api/grocery/{tomato_id}"),
            Some(json!({"checked": true})),
            Some(&other),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}
