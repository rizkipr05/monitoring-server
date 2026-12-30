use pulsenode_shared::{
    normalize_container_name, parse_compose_labels, parse_docker_stats_lines,
    resolve_container_action_args, ContainerLiveStats, ContainerSummary,
};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::process::Command;
use tokio::sync::RwLock;

type StatsCache = Arc<RwLock<HashMap<String, ContainerLiveStats>>>;

fn stats_cache() -> &'static StatsCache {
    static CACHE: OnceLock<StatsCache> = OnceLock::new();
    static STARTED: OnceLock<()> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Arc::new(RwLock::new(HashMap::new())));
    STARTED.get_or_init(|| {
        let c = cache.clone();
        tokio::spawn(async move {
            loop {
                let mut next = HashMap::new();
                for bin in ["docker", "podman"] {
                    if let Ok(out) = Command::new(bin)
                        .args(["stats", "--no-stream", "--format", "{{json .}}"])
                        .output()
                        .await
                    {
                        if out.status.success() {
                            next.extend(parse_docker_stats_lines(&String::from_utf8_lossy(&out.stdout)));
                        }
                    }
                }
                *c.write().await = next;
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        });
    });
    cache
}

pub async fn collect_containers() -> Vec<ContainerSummary> {
    let stats = stats_cache().read().await.clone();
    let mut containers = Vec::new();
    containers.extend(query_runtime("docker", &stats).await);
    containers.extend(query_runtime("podman", &stats).await);
    containers
}

pub async fn run_container_action(runtime: &str, container_id: &str, action: &str) -> Result<String, String> {
    let bin = if runtime == "podman" { "podman" } else { "docker" };
    let args = resolve_container_action_args(action, container_id)?;

    let out = Command::new(bin)
        .args(&args)
        .output()
        .await
        .map_err(|e| format!("Failed to invoke {bin}: {e}"))?;

    if out.status.success() {
        Ok(format!("{bin} {action} {container_id} succeeded"))
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

pub async fn fetch_container_logs(
    runtime: &str,
    container_id: &str,
    tail: usize,
) -> Result<Vec<String>, String> {
    let bin = if runtime == "podman" { "podman" } else { "docker" };
    let tail_arg = tail.clamp(10, 500).to_string();

    let out = Command::new(bin)
        .args(["logs", "--tail", &tail_arg, "--timestamps", container_id])
        .output()
        .await
        .map_err(|e| format!("Failed to invoke {bin}: {e}"))?;

    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }

    let mut lines: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(ToString::to_string)
        .collect();
    lines.extend(
        String::from_utf8_lossy(&out.stderr)
            .lines()
            .map(ToString::to_string),
    );
    Ok(lines)
}

async fn query_runtime(
    bin: &str,
    stats_map: &HashMap<String, ContainerLiveStats>,
) -> Vec<ContainerSummary> {
    let Ok(out) = Command::new(bin)
        .args(["ps", "-a", "--no-trunc", "--format", "{{json .}}"])
        .output()
        .await
    else {
        return Vec::new();
    };

    if !out.status.success() {
        return Vec::new();
    }

    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .map(|v| {
            let id: String = v
                .get("ID")
                .or_else(|| v.get("Id"))
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .chars()
                .take(12)
                .collect();
            let raw_name = v
                .get("Names")
                .and_then(|x| x.as_str())
                .unwrap_or("unnamed")
                .trim_start_matches('/')
                .to_string();
            let name = normalize_container_name(&raw_name);
            let image = v.get("Image").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let state = v
                .get("State")
                .and_then(|x| x.as_str())
                .unwrap_or("unknown")
                .to_lowercase();
            let status = v.get("Status").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let ports_raw = v.get("Ports").and_then(|x| x.as_str()).unwrap_or("");
            let ports = if ports_raw.is_empty() {
                Vec::new()
            } else {
                ports_raw.split(',').map(|p| p.trim().to_string()).collect()
            };

            let labels_raw = v.get("Labels").and_then(|x| x.as_str()).unwrap_or("");
            let (project, compose_service) = parse_compose_labels(labels_raw);
            let st = stats_map
                .get(&id)
                .or_else(|| stats_map.get(&name))
                .or_else(|| stats_map.get(&raw_name));

            ContainerSummary {
                id,
                name,
                image,
                runtime: bin.to_string(),
                state,
                status,
                ports,
                project,
                compose_service,
                cpu_percent: st.map(|s| s.cpu_percent),
                memory_usage: st.map(|s| s.memory_usage.clone()),
                net_rx: st.map(|s| s.net_rx.clone()),
                net_tx: st.map(|s| s.net_tx.clone()),
            }
        })
        .collect()
}
