use std::env;
use std::path::{Path, PathBuf};

pub const SESSION_DAYS: i64 = 30;
pub const MAX_UPLOAD_BYTES: usize = 20_000_000;
pub const COOKIE_NAME: &str = "rb_session";
pub const OLD_HOST: &str = "familyrecipes.bradd.us";
pub const PUBLIC_HOST: &str = "saveadish.bradd.us";
pub const APP_NAME: &str = "Saveadish";
pub const GEMINI_MODEL: &str = "gemini-3.8-flash";

#[derive(Clone, Debug)]
pub struct Config {
    pub data_dir: PathBuf,
    pub db_path: PathBuf,
    pub photo_dir: PathBuf,
    pub import_dir: PathBuf,
    pub backup_dir: PathBuf,
    pub web_dir: Option<PathBuf>,
    pub port: u16,
}

impl Config {
    pub fn from_env() -> Self {
        let data_dir = env::var("DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("./data"));
        let port = env::var("PORT")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(8000);
        Self::new(data_dir, resolve_web_dir(), port)
    }

    pub fn new(data_dir: PathBuf, web_dir: Option<PathBuf>, port: u16) -> Self {
        Self {
            db_path: data_dir.join("recipes.sqlite"),
            photo_dir: data_dir.join("photos"),
            import_dir: data_dir.join("imports"),
            backup_dir: data_dir.join("backups"),
            data_dir,
            web_dir,
            port,
        }
    }
}

fn resolve_web_dir() -> Option<PathBuf> {
    if let Ok(value) = env::var("WEB_DIR") {
        let path = PathBuf::from(value);
        if path.is_dir() {
            return Some(path);
        }
    }
    let candidates = [
        PathBuf::from("../saveadish-ui/dist"),
        PathBuf::from("saveadish-ui/dist"),
        PathBuf::from("crates/saveadish-ui/dist"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../saveadish-ui/dist"),
    ];
    candidates.into_iter().find(|path| path.is_dir())
}

pub fn ensure_dirs(config: &Config) -> std::io::Result<()> {
    std::fs::create_dir_all(&config.data_dir)?;
    std::fs::create_dir_all(&config.photo_dir)?;
    std::fs::create_dir_all(&config.import_dir)?;
    std::fs::create_dir_all(&config.backup_dir)?;
    Ok(())
}

pub fn web_index(web_dir: &Path) -> PathBuf {
    web_dir.join("index.html")
}
