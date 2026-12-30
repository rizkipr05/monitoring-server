use pulsenode_shared::{
    normalize_container_name, parse_compose_labels, parse_docker_stats_lines,
    resolve_container_action_args, ContainerSummary,
};
use tokio::process::Command;

pub async fn list_local_containers() -> Vec<ContainerSummary> {
    let mut results = Vec::new();
    results.extend(query_cli_containers("docker").await);
    results.extend(query_cli_containers("podman").await);
    results
}

pub async fn is_container_runtime_available() -> bool {
    for bin in ["docker", "podman"] {
        if let Ok(out) = Command::new(bin).arg("info").output().await {
            if out.status.success() {
                return true;
            }
        }
    }
    false
}

pub async fn run_local_container_action(
    runtime: &str,
    container_id: &str,
    action: &str,
) -> Result<String, String> {
    let bin = match runtime {
        "podman" => "podman",
        _ => "docker",
    };

    let args = resolve_container_action_args(action, container_id)?;

    let output = Command::new(bin)
        .args(&args)
        .output()
        .await
        .map_err(|e| format!("Failed to invoke {bin}: {e}"))?;

    if output.status.success() {
        Ok(format!("{bin} {action} {container_id} succeeded"))
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

pub async fn fetch_local_container_logs(
    runtime: &str,
    container_id: &str,
    tail: usize,
) -> Result<Vec<String>, String> {
    let bin = match runtime {
        "podman" => "podman",
        _ => "docker",
    };

    let tail_str = tail.clamp(10, 500).to_string();
    let output = Command::new(bin)
        .args(["logs", "--tail", &tail_str, "--timestamps", container_id])
        .output()
        .await
        .map_err(|e| format!("Failed to invoke {bin}: {e}"))?;

    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let mut lines: Vec<String> = stdout.lines().map(ToString::to_string).collect();
    lines.extend(stderr.lines().map(ToString::to_string));
    Ok(lines)
}

async fn query_cli_containers(bin: &str) -> Vec<ContainerSummary> {
    let (ps_res, stats_res) = tokio::join!(
        Command::new(bin)
            .args(["ps", "-a", "--no-trunc", "--format", "{{json .}}"])
            .output(),
        Command::new(bin)
            .args(["stats", "--no-stream", "--format", "{{json .}}"])
            .output()
    );
    let Ok(output) = ps_res else {
        return Vec::new();
    };

    if !output.status.success() {
        return Vec::new();
    }

    let stats_map = match stats_res {
        Ok(s) if s.status.success() => parse_docker_stats_lines(&String::from_utf8_lossy(&s.stdout)),
        _ => Default::default(),
    };

    let text = String::from_utf8_lossy(&output.stdout);
    text.lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .map(|v| {
            let id: String = v.get("ID").or_else(|| v.get("Id")).and_then(|x| x.as_str()).unwrap_or("").chars().take(12).collect();
            let raw_name = v.get("Names").and_then(|x| x.as_str()).unwrap_or("unnamed").trim_start_matches('/').to_string();
            let name = normalize_container_name(&raw_name);
            let image = v.get("Image").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let state = v.get("State").and_then(|x| x.as_str()).unwrap_or("unknown").to_lowercase();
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
