pub mod auth;
pub mod backup;
pub mod categories;
pub mod config;
pub mod db;
pub mod error;
pub mod fetch;
pub mod grocery;
pub mod imports;
pub mod netcheck;
pub mod orgs;
pub mod parse_text;
pub mod plan;
pub mod reader;
pub mod routes;
pub mod social;
pub mod website;

use crate::config::{Config, OLD_HOST, PUBLIC_HOST};
use crate::db::Db;
use crate::imports::ImportQueue;
use axum::extract::Request;
use axum::http::{header, HeaderValue};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{get, post, put};
use axum::Router;
use std::net::SocketAddr;
use std::path::PathBuf;

#[derive(Clone)]
pub struct AppState {
    pub db: Db,
    pub imports: ImportQueue,
    pub web_dir: Option<PathBuf>,
}

impl AppState {
    pub fn new(config: Config) -> error::ApiResult<Self> {
        let web_dir = config.web_dir.clone();
        let db = Db::open(config)?;
        if db.setting("ai_provider")?.is_empty() {
            db.set_setting("ai_provider", "gemini")?;
        }
        let imports = ImportQueue::start(db.clone());
        Ok(Self {
            db,
            imports,
            web_dir,
        })
    }
}

pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(routes::health))
        .route("/api/setup", get(routes::setup_status).post(routes::setup))
        .route("/api/login", post(routes::login))
        .route("/api/logout", post(routes::logout))
        .route("/api/me", get(routes::me))
        .route(
            "/api/recipes",
            get(routes::list_recipes).post(routes::create_recipe),
        )
        .route(
            "/api/recipes/{recipe_id}",
            get(routes::read_recipe)
                .put(routes::update_recipe)
                .delete(routes::remove_recipe),
        )
        .route("/api/recipes/{recipe_id}/cooked", post(routes::mark_cooked))
        .route("/api/recipes/{recipe_id}/print", get(routes::print_recipe))
        .route("/api/plan", get(routes::read_plan))
        .route("/api/plan/slot", put(routes::write_slot))
        .route("/api/plan/move", post(routes::move_meal))
        .route("/api/plan/auto", post(routes::auto_meal_plan))
        .route(
            "/api/grocery",
            get(routes::list_grocery).post(routes::add_grocery),
        )
        .route("/api/grocery/from-week", post(routes::grocery_from_week))
        .route(
            "/api/grocery/clear-checked",
            post(routes::clear_checked_grocery),
        )
        .route(
            "/api/grocery/{item_id}",
            put(routes::update_grocery).delete(routes::remove_grocery),
        )
        .route("/api/photos/{name}", get(routes::photo))
        .route(
            "/api/imports",
            get(routes::list_imports).post(routes::start_import),
        )
        .route("/api/imports/{import_id}", get(routes::read_import))
        .route("/api/export.json", get(routes::export))
        .route("/api/backup.zip", get(routes::download_backup))
        .route(
            "/api/settings",
            get(routes::settings).put(routes::save_settings),
        )
        .route("/api/users", get(routes::users).post(routes::add_user))
        .route("/api/users/{user_id}", put(routes::update_user))
        .route("/api/orgs", get(routes::list_orgs).post(routes::add_org))
        .route("/api/orgs/{org_id}", put(routes::rename_org))
        .route(
            "/api/categories",
            get(routes::list_categories).post(routes::add_category),
        )
        .route(
            "/api/categories/{category_id}",
            put(routes::update_category).delete(routes::remove_category),
        )
        .route("/api/recipes/{recipe_id}/share", put(routes::share_recipe))
        .route("/api/invites", post(routes::invite))
        .route(
            "/api/invites/{token}",
            get(routes::invite_info).post(routes::accept_invite),
        )
        .route(
            "/.well-known/apple-app-site-association",
            get(routes::apple_app_site_association),
        )
        .route(
            "/apple-app-site-association",
            get(routes::apple_app_site_association),
        )
        .fallback(routes::spa)
        .layer(middleware::from_fn(gate))
        .with_state(state)
}

async fn gate(request: Request, next: Next) -> Response {
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("")
        .to_lowercase();
    let incoming = request.uri().path().to_string();
    if host == OLD_HOST
        && incoming != "/.well-known/apple-app-site-association"
        && incoming != "/apple-app-site-association"
    {
        let path = request.uri().path();
        let query = request
            .uri()
            .query()
            .map(|value| format!("?{value}"))
            .unwrap_or_default();
        let target = format!("https://{PUBLIC_HOST}{path}{query}");
        return Redirect::permanent(&target).into_response();
    }
    let path = request.uri().path().to_string();
    let mut response = next.run(request).await;
    if !path.starts_with("/api/") {
        response
            .headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
    response
}

pub async fn run() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();
    let config = Config::from_env();
    let port = config.port;
    let state = AppState::new(config)?;
    let app = app(state);
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    tracing::info!("Saveadish listening on {addr}");
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
