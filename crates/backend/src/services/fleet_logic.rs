use crate::services::container_runtime::list_local_containers;
use crate::state::AppState;
use chrono::Utc;
use std::collections::HashMap;

pub fn compute_effective_status(last_seen: Option<&str>, active_alert_count: usize) -> String {
    let is_online = last_seen
        .and_then(|s| chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").ok())
        .map(|dt| (Utc::now().naive_utc() - dt).num_seconds() <= 30)
        .unwrap_or(false);

    if !is_online {
        "offline".to_string()
    } else if active_alert_count > 0 {
        "warning".to_string()
    } else {
        "online".to_string()
    }
}

/// Normalize valid container role tags (`frontend`, `backend`, `database`, `worker`).
pub fn normalize_container_role(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "frontend" | "web" | "ui" => Some("frontend"),
        "backend" | "api" | "server" => Some("backend"),
        "database" | "db" | "cache" => Some("database"),
        "worker" | "queue" | "cron" => Some("worker"),
        _ => None,
    }
}

/// Automatically infer whether a container serves as `frontend`, `backend`, `database`, or `worker`.
pub fn classify_container_role(
    name: &str,
    image: &str,
    compose_service: Option<&str>,
    ports: &[String],
) -> &'static str {
    let n = name.to_ascii_lowercase();
    let img = image.to_ascii_lowercase();
    let svc = compose_service.unwrap_or("").to_ascii_lowercase();
    let hay = format!("{n} {svc} {img}");

    let db_tokens = [
        "postgres", "mysql", "mariadb", "mongo", "redis", "valkey", "memcached",
        "clickhouse", "elasticsearch", "opensearch", "influxdb", "cassandra",
        "neo4j", "cockroach", "timescaledb", "rabbitmq",
    ];
    if db_tokens.iter().any(|t| hay.contains(t))
        || svc == "db"
        || svc.ends_with("-db")
        || svc.ends_with("_db")
        || n.ends_with("-db")
        || n.ends_with("_db")
        || n.contains("-db-")
        || n.contains("database")
    {
        return "database";
    }

    let worker_tokens = [
        "worker", "queue", "consumer", "cron", "scheduler", "celery", "sidekiq",
        "bullmq", "horizon", "job",
    ];
    if worker_tokens.iter().any(|t| n.contains(t) || svc.contains(t)) {
        return "worker";
    }

    let backend_tokens = [
        "backend", "api", "server", "graphql", "grpc", "gateway", "auth",
        "notif", "fastapi", "express", "nestjs", "laravel", "django", "spring",
        "golang", "rust",
    ];
    if backend_tokens.iter().any(|t| hay.contains(t)) {
        return "backend";
    }

    let frontend_tokens = [
        "frontend", "front-end", "web", "ui", "client", "portal", "dashboard",
        "storefront", "admin-ui", "nginx", "caddy", "apache", "httpd", "nextjs",
        "next", "nuxt", "vite", "react", "vue", "angular", "astro", "svelte",
        "grafana", "prometheus", "whoami",
    ];
    if frontend_tokens.iter().any(|t| hay.contains(t)) {
        return "frontend";
    }

    let has_web_port = ports.iter().any(|p| {
        p.contains(":80/")
            || p.contains("->80/")
            || p.contains(":443/")
            || p.contains("->443/")
            || p.contains(":3000/")
            || p.contains(":5173/")
            || p.contains(":8080/")
    });
    if (svc == "app" || svc == "site" || n.ends_with("-app")) && has_web_port {
        return "frontend";
    }

    if ports.iter().any(|p| p.contains(":4000") || p.contains(":5000") || p.contains(":8000") || p.contains(":9000")) {
        return "backend";
    }

    if has_web_port {
        "frontend"
    } else {
        "backend"
    }
}

pub fn infer_project_name(name: &str, explicit_project: Option<&str>) -> String {
    if let Some(p) = explicit_project.map(str::trim).filter(|s| !s.is_empty()) {
        return p.to_string();
    }
    name.split('-').next().unwrap_or("standalone").to_string()
}

pub async fn load_container_role_overrides(state: &AppState) -> HashMap<String, String> {
    let raw = state.db.get_setting("container_role_overrides", "{}").await;
    serde_json::from_str::<HashMap<String, String>>(&raw).unwrap_or_default()
}

fn enrich_container_object(
    obj: &mut serde_json::Map<String, serde_json::Value>,
    server_id: i64,
    server_name: &str,
    overrides: &HashMap<String, String>,
) {
    obj.insert("server_id".into(), serde_json::json!(server_id));
    obj.insert("server_name".into(), serde_json::json!(server_name));

    let name = obj.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let image = obj.get("image").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let compose_service = obj
        .get("compose_service")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let explicit_project = obj.get("project").and_then(|v| v.as_str()).map(str::to_string);
    let ports: Vec<String> = obj
        .get("ports")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|p| p.as_str().map(str::to_string)).collect())
        .unwrap_or_default();

    let project = infer_project_name(&name, explicit_project.as_deref());
    let (role, role_source) = match overrides.get(&name).and_then(|r| normalize_container_role(r)) {
        Some(custom) => (custom, "custom"),
        None => (
            classify_container_role(&name, &image, compose_service.as_deref(), &ports),
            "auto",
        ),
    };

    obj.insert("project".into(), serde_json::json!(project));
    obj.insert("role".into(), serde_json::json!(role));
    obj.insert("role_source".into(), serde_json::json!(role_source));
}

pub async fn gather_fleet_containers(state: &AppState) -> (String, usize, Vec<serde_json::Value>) {
    let servers = state.db.list_servers().await.unwrap_or_default();
    let overrides = load_container_role_overrides(state).await;
    let mut all_containers: Vec<serde_json::Value> = Vec::new();
    let mut source = "rust_snapshot";

    for s in &servers {
        if let Some(arr) = s.latest_metrics.get("containers").and_then(|v| v.as_array()) {
            for c in arr {
                let mut item = c.clone();
                if let Some(obj) = item.as_object_mut() {
                    enrich_container_object(obj, s.id, &s.name, &overrides);
                }
                all_containers.push(item);
            }
        }
    }

    if all_containers.is_empty() {
        let local = list_local_containers().await;
        if !local.is_empty() {
            source = "rust_local_docker";
            let first = servers.first();
            for c in local {
                let mut item = serde_json::to_value(c).unwrap_or_default();
                if let Some(obj) = item.as_object_mut() {
                    enrich_container_object(
                        obj,
                        first.map(|s| s.id).unwrap_or(1),
                        first.map(|s| s.name.as_str()).unwrap_or("Local Host"),
                        &overrides,
                    );
                }
                all_containers.push(item);
            }
        }
    }

    (source.to_string(), servers.len(), all_containers)
}

#[cfg(test)]
mod tests {
    use super::classify_container_role;
    use pulsenode_shared::parse_compose_labels;

    #[test]
    fn classifies_containers_into_tiers() {
        assert_eq!(
            classify_container_role("pulsenode-postgres", "postgres:16-alpine", None, &["127.0.0.1:5433->5432/tcp".into()]),
            "database"
        );
        assert_eq!(
            classify_container_role("monter-db", "mysql:8.4", Some("db"), &["3306/tcp".into()]),
            "database"
        );
        assert_eq!(
            classify_container_role("arkwork-backend-1", "arkwork-backend", Some("backend"), &["0.0.0.0:4000->4000/tcp".into()]),
            "backend"
        );
        assert_eq!(
            classify_container_role("monter-ap2t-baru-worker", "monter:latest", Some("ap2t-baru-worker"), &["80/tcp".into()]),
            "worker"
        );
        assert_eq!(
            classify_container_role("monter-app", "monter:latest", Some("app"), &["0.0.0.0:8080->80/tcp".into()]),
            "frontend"
        );
        assert_eq!(
            classify_container_role("monter-wa-notif", "monter-wa-notif:latest", Some("wa-notif"), &[]),
            "backend"
        );
    }

    #[test]
    fn parses_compose_labels() {
        let (p, s) = parse_compose_labels("com.docker.compose.project=monter,com.docker.compose.service=app");
        assert_eq!(p.as_deref(), Some("monter"));
        assert_eq!(s.as_deref(), Some("app"));
    }
}
