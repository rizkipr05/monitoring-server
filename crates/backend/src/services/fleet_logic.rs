use crate::services::container_runtime::list_local_containers;
use crate::state::AppState;
use chrono::Utc;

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

pub async fn gather_fleet_containers(state: &AppState) -> (String, usize, Vec<serde_json::Value>) {
    let servers = state.db.list_servers().await.unwrap_or_default();
    let mut all_containers: Vec<serde_json::Value> = Vec::new();
    let mut source = "rust_snapshot";

    for s in &servers {
        if let Some(arr) = s.latest_metrics.get("containers").and_then(|v| v.as_array()) {
            for c in arr {
                let mut item = c.clone();
                if let Some(obj) = item.as_object_mut() {
                    obj.insert("server_id".into(), serde_json::json!(s.id));
                    obj.insert("server_name".into(), serde_json::json!(s.name));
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
                    obj.insert("server_id".into(), serde_json::json!(first.map(|s| s.id).unwrap_or(1)));
                    obj.insert(
                        "server_name".into(),
                        serde_json::json!(first.map(|s| s.name.as_str()).unwrap_or("Local Host")),
                    );
                }
                all_containers.push(item);
            }
        }
    }

    (source.to_string(), servers.len(), all_containers)
}
