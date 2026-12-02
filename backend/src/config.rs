use std::env;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub port: u16,
    pub data_dir: PathBuf,
    pub database_url: String,
    pub static_dir: PathBuf,
    pub auth_password_env: Option<String>,
}

impl AppConfig {
    pub fn from_env() -> Result<Self, std::io::Error> {
        let port = env::var("PORT")
            .ok()
            .and_then(|v| v.parse::<u16>().ok())
            .unwrap_or(8080);

        let data_dir = env::var("DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("./data"));

        std::fs::create_dir_all(&data_dir)?;

        let database_url = env::var("DATABASE_URL").unwrap_or_else(|_| {
            let db_path = data_dir.join("wallbox.db");
            format!("sqlite://{}?mode=rwc", db_path.to_string_lossy())
        });

        let static_dir = env::var("STATIC_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("../frontend/dist"));

        let auth_password_env = env::var("WALLBOX_AUTH_PASSWORD")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        Ok(Self {
            port,
            data_dir,
            database_url,
            static_dir,
            auth_password_env,
        })
    }
}
