use pulsenode_shared::ContainerSummary;
use tokio::process::Command;

pub async fn collect_containers() -> Vec<ContainerSummary> {
    let mut containers = Vec::new();
    containers.extend(query_runtime("docker").await);
    containers.extend(query_runtime("podman").await);
    containers
}

pub async fn run_container_action(runtime: &str, container_id: &str, action: &str) -> Result<String, String> {
    let bin = if runtime == "podman" { "podman" } else { "docker" };
    if !matches!(action, "start" | "stop" | "restart") {
        return Err(format!("Unsupported action: {action}"));
    }

    let out = Command::new(bin)
        .args([action, container_id])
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

async fn query_runtime(bin: &str) -> Vec<ContainerSummary> {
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
            let id = v
                .get("ID")
                .or_else(|| v.get("Id"))
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .chars()
                .take(12)
                .collect();
            let name = v
                .get("Names")
                .and_then(|x| x.as_str())
                .unwrap_or("unnamed")
                .trim_start_matches('/')
                .to_string();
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

            ContainerSummary {
                id,
                name,
                image,
                runtime: bin.to_string(),
                state,
                status,
                ports,
            }
        })
        .collect()
}
