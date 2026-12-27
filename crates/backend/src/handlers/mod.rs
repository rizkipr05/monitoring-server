pub mod auth;
pub mod automation;
pub mod containers;
pub mod fleet;
pub mod network;
pub mod platform;

use axum::Json;

pub async fn service_index() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "service": "pulsenode-web-service",
        "engine": "rust-axum",
        "version": env!("CARGO_PKG_VERSION"),
        "endpoints": {
            "health": "/api/v1/health",
            "auth": ["/api/v1/auth/login", "/api/v1/auth/register", "/api/v1/auth/me"],
            "fleet": ["/api/v1/overview", "/api/v1/resources", "/api/v1/servers", "/api/v1/ingest"],
            "containers": ["/api/v1/containers", "/api/v1/stacks", "/api/v1/templates"],
            "network": ["/api/v1/topology", "/api/v1/proxy"],
            "automation": ["/api/v1/diagnostics", "/api/v1/environment", "/api/v1/alerts", "/api/v1/backups"],
            "platform": ["/api/v1/users", "/api/v1/registries", "/api/v1/audit-logs", "/api/v1/settings"],
            "websockets": ["/ws/telemetry", "/ws/agent", "/ws/terminal/{id}", "/ws/containers/{id}/{cid}/logs"]
        }
    }))
}
