mod auth;
mod config;
mod db;
mod handlers;
mod services;
mod state;
mod ws;

use crate::config::AppConfig;
use crate::db::DbPool;
use crate::state::AppState;
use axum::http::StatusCode;
use axum::response::Html;
use axum::routing::{delete, get, patch, post};
use axum::Router;
use tower_http::cors::{Any, CorsLayer};
use tower_http::services::ServeDir;

async fn spa_fallback() -> (StatusCode, Html<String>) {
    match tokio::fs::read_to_string("frontend/dist/index.html").await {
        Ok(html) => (StatusCode::OK, Html(html)),
        Err(_) => (StatusCode::NOT_FOUND, Html("frontend/dist/index.html not built".to_string())),
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = AppConfig::from_env()?;

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "pulsenode_backend=info".into()),
        )
        .init();

    let db = DbPool::connect(&cfg.database_url).await?;
    db.seed_defaults().await?;
    let state = AppState::new(db, cfg.jwt_secret);
    services::ssh_manager::spawn_ssh_poller(state.clone());

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let spa_service = ServeDir::new("frontend/dist").fallback(get(spa_fallback));

    let app = Router::new()
        .route("/api/v1", get(handlers::service_index))
        .route("/api/v1/health", get(handlers::platform::health))
        .route("/api/v1/auth/login", post(handlers::auth::login))
        .route("/api/v1/auth/register", post(handlers::auth::register))
        .route("/api/v1/auth/me", get(handlers::auth::me))
        .route("/api/v1/users", get(handlers::auth::list_users).post(handlers::auth::create_user))
        .route("/api/v1/users/{id}", patch(handlers::auth::update_user).delete(handlers::auth::delete_user))
        .route("/api/v1/ingest", post(handlers::fleet::ingest_telemetry))
        .route("/api/v1/overview", get(handlers::fleet::overview))
        .route("/api/v1/resources", get(handlers::fleet::resources_view))
        .route("/api/v1/servers", post(handlers::fleet::create_server))
        .route("/api/v1/servers/test-ssh", post(handlers::fleet::test_ssh_server))
        .route("/api/v1/servers/{id}", get(handlers::fleet::server_detail).delete(handlers::fleet::delete_server))
        .route("/api/v1/containers", get(handlers::containers::list_all_containers))
        .route("/api/v1/containers/role", patch(handlers::containers::set_container_role))
        .route("/api/v1/stacks", get(handlers::containers::list_stacks))
        .route("/api/v1/templates", get(handlers::containers::list_templates))
        .route("/api/v1/templates/deploy", post(handlers::containers::deploy_template))
        .route("/api/v1/servers/{id}/containers", get(handlers::containers::list_server_containers))
        .route("/api/v1/servers/{id}/containers/{cid}/{action}", post(handlers::containers::container_action))
        .route("/api/v1/servers/{id}/containers/{cid}/logs", get(handlers::containers::container_logs))
        .route("/api/v1/topology", get(handlers::network::topology_view))
        .route("/api/v1/proxy", get(handlers::network::list_proxy).post(handlers::network::create_proxy))
        .route("/api/v1/proxy/{id}", delete(handlers::network::delete_proxy))
        .route("/api/v1/diagnostics", get(handlers::automation::list_diagnostics))
        .route("/api/v1/servers/{id}/troubleshoot", post(handlers::automation::run_troubleshooting))
        .route("/api/v1/environment", get(handlers::automation::environment_view))
        .route("/api/v1/alerts", get(handlers::automation::list_alerts))
        .route("/api/v1/alerts/resolved", delete(handlers::automation::clear_resolved_alerts))
        .route("/api/v1/alerts/{id}/resolve", post(handlers::automation::resolve_alert))
        .route("/api/v1/notifications", post(handlers::automation::create_notification))
        .route("/api/v1/notifications/{id}/toggle", post(handlers::automation::toggle_notification))
        .route("/api/v1/notifications/{id}/test", post(handlers::automation::test_notification))
        .route("/api/v1/notifications/{id}", delete(handlers::automation::delete_notification))
        .route("/api/v1/backups", get(handlers::automation::list_backups).post(handlers::automation::create_backup))
        .route("/api/v1/backups/containers", get(handlers::automation::list_db_containers))
        .route("/api/v1/backups/containers/{server_id}/{container}/schema", get(handlers::automation::inspect_db_container_schema))
        .route("/api/v1/backups/{name}/view", get(handlers::automation::view_backup))
        .route("/api/v1/backups/{name}/download", get(handlers::automation::download_backup))
        .route("/api/v1/backups/{name}", delete(handlers::automation::delete_backup))
        .route("/api/v1/registries", get(handlers::platform::list_registries).post(handlers::platform::create_registry))
        .route("/api/v1/registries/{id}", delete(handlers::platform::delete_registry))
        .route("/api/v1/audit-logs", get(handlers::platform::list_audit_logs))
        .route("/api/v1/settings", get(handlers::platform::get_settings).post(handlers::platform::save_settings))
        .route("/ws/telemetry", get(ws::ws_telemetry))
        .route("/ws/agent", get(ws::ws_agent))
        .route("/ws/terminal/{id}", get(ws::ws_terminal))
        .route("/ws/containers/{id}/{cid}/logs", get(ws::ws_container_logs))
        .fallback_service(spa_service)
        .layer(cors)
        .with_state(state);

    tracing::info!("PulseNode Rust Web Service listening on http://{}", cfg.bind_addr);
    let listener = tokio::net::TcpListener::bind(cfg.bind_addr).await?;
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .await?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::auth::{issue_user_token, sha256_hex, verify_password, verify_user_token};

    #[test]
    fn issues_and_verifies_user_token() {
        let secret = "test-secret";
        let token = issue_user_token(1, "admin@monitoring.local", "Admin", "admin", secret).unwrap();
        let claims = verify_user_token(&token, secret).unwrap();
        assert_eq!(claims.role, "admin");
        assert_eq!(sha256_hex("abc").len(), 64);
    }

    #[test]
    fn verifies_php_2y_bcrypt_hash() {
        let hash = "$2y$10$92IXUNpkjO0rOQ5byMi.Ye4oKoEa3Ro9llC/.og/at2.uheWG/igi";
        assert!(verify_password("password", hash));
        assert!(!verify_password("wrong", hash));
    }
}
