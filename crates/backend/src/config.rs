use std::net::SocketAddr;

pub struct AppConfig {
    pub database_url: String,
    pub bind_addr: SocketAddr,
    pub jwt_secret: String,
}

impl AppConfig {
    pub fn from_env() -> Result<Self, Box<dyn std::error::Error>> {
        let _ = dotenvy::dotenv();
        let database_url = std::env::var("DATABASE_URL")
            .unwrap_or_else(|_| "postgres://pulsenode:pulsenode@127.0.0.1:5433/pulsenode".to_string());
        let bind_addr: SocketAddr = std::env::var("AXUM_BIND")
            .unwrap_or_else(|_| "127.0.0.1:8000".to_string())
            .parse()?;
        let jwt_secret = std::env::var("AXUM_JWT_SECRET")
            .unwrap_or_else(|_| "pulsenode-shared-secret-change-me".to_string());

        Ok(Self {
            database_url,
            bind_addr,
            jwt_secret,
        })
    }
}
