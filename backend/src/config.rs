use std::{net::SocketAddr, path::PathBuf};

use anyhow::{Context, Result};

/// Runtime configuration, read from environment variables (a `.env` file is honoured).
#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub bind_addr: SocketAddr,
    /// Externally reachable base URL, e.g. `https://a2apeer.corp.example`.
    /// Used to build absolute links handed to agents.
    pub public_url: String,
    /// Directory for uploaded files.
    pub data_dir: PathBuf,
    /// Built frontend (`frontend/dist`). When set, the backend serves the dashboard too.
    pub static_dir: Option<PathBuf>,
    pub admin_username: String,
    pub admin_password: String,
    pub max_upload_bytes: usize,
    pub session_ttl_hours: i64,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let database_url = std::env::var("DATABASE_URL").context("DATABASE_URL must be set")?;
        let bind_addr = env_or("A2A_BIND", "0.0.0.0:8080")
            .parse()
            .context("A2A_BIND must be a socket address such as 0.0.0.0:8080")?;
        let public_url = env_or("A2A_PUBLIC_URL", "http://localhost:8080")
            .trim_end_matches('/')
            .to_string();
        let static_dir = std::env::var("A2A_STATIC_DIR")
            .ok()
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);
        let max_upload_mb: usize = env_or("A2A_MAX_UPLOAD_MB", "200")
            .parse()
            .context("A2A_MAX_UPLOAD_MB must be an integer")?;
        let session_ttl_hours = env_or("A2A_SESSION_TTL_HOURS", "168")
            .parse()
            .context("A2A_SESSION_TTL_HOURS must be an integer")?;

        Ok(Self {
            database_url,
            bind_addr,
            public_url,
            data_dir: PathBuf::from(env_or("A2A_DATA_DIR", "./data")),
            static_dir,
            admin_username: env_or("A2A_ADMIN_USERNAME", "admin"),
            admin_password: env_or("A2A_ADMIN_PASSWORD", "changeme"),
            max_upload_bytes: max_upload_mb * 1024 * 1024,
            session_ttl_hours,
        })
    }

    pub fn uploads_dir(&self) -> PathBuf {
        self.data_dir.join("uploads")
    }
}

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key)
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| default.to_string())
}
