use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub host: String,
    pub port: u16,
    pub database_url: String,
    pub jwt_secret_key: String,
    pub jwt_access_token_expire_minutes: i64,
    pub jwt_refresh_token_expire_days: i64,
    pub storage_provider: String,
    pub storage_local_path: PathBuf,
    pub music_directory: PathBuf,
    pub history_threshold_seconds: f64,
    pub history_threshold_percentage: f64,
    pub environment: String,
    pub frontend_dist: Option<PathBuf>,
}

impl AppConfig {
    pub fn from_env() -> Self {
        let raw_db = std::env::var("DATABASE_URL")
            .unwrap_or_else(|_| "sqlite:./mymusic.db?mode=rwc".to_string());
        let database_url = normalize_sqlite_url(&raw_db);

        let storage_local_path = PathBuf::from(
            std::env::var("STORAGE_LOCAL_PATH").unwrap_or_else(|_| "./data/storage".to_string()),
        );
        let music_directory = PathBuf::from(
            std::env::var("MUSIC_DIRECTORY").unwrap_or_else(|_| "./data/music".to_string()),
        );

        let frontend_dist = std::env::var("FRONTEND_DIST")
            .ok()
            .map(PathBuf::from)
            .filter(|p| p.is_dir())
            .or_else(|| {
                let candidates = [
                    PathBuf::from("./crates/mymusic-web/dist"),
                    PathBuf::from("./web/dist"),
                    PathBuf::from("./dist"),
                ];
                candidates.into_iter().find(|p| p.is_dir())
            });

        Self {
            host: std::env::var("HOST").unwrap_or_else(|_| "0.0.0.0".to_string()),
            port: std::env::var("PORT")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(8000),
            database_url,
            jwt_secret_key: std::env::var("JWT_SECRET_KEY").unwrap_or_else(|_| {
                "mymusic-super-secret-jwt-dev-key-change-in-production-2026".to_string()
            }),
            jwt_access_token_expire_minutes: std::env::var("JWT_ACCESS_TOKEN_EXPIRE_MINUTES")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(60 * 24),
            jwt_refresh_token_expire_days: std::env::var("JWT_REFRESH_TOKEN_EXPIRE_DAYS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(30),
            storage_provider: std::env::var("STORAGE_PROVIDER")
                .unwrap_or_else(|_| "local".to_string()),
            storage_local_path,
            music_directory,
            history_threshold_seconds: std::env::var("HISTORY_THRESHOLD_SECONDS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(30.0),
            history_threshold_percentage: std::env::var("HISTORY_THRESHOLD_PERCENTAGE")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0.5),
            environment: std::env::var("ENVIRONMENT")
                .unwrap_or_else(|_| "development".to_string()),
            frontend_dist,
        }
    }
}

fn normalize_sqlite_url(raw: &str) -> String {
    if raw == ":memory:" || raw == "sqlite::memory:" {
        return "sqlite::memory:".to_string();
    }
    if let Some(rest) = raw.strip_prefix("sqlite:///./") {
        return format!("sqlite:./{}?mode=rwc", rest);
    }
    if let Some(rest) = raw.strip_prefix("sqlite:///") {
        return format!("sqlite:{}?mode=rwc", rest);
    }
    raw.to_string()
}
