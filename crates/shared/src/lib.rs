use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryPayload {
    pub hostname: Option<String>,
    pub os_name: Option<String>,
    pub os_version: Option<String>,
    pub kernel_version: Option<String>,
    pub arch: String,
    pub uptime_seconds: u64,
    pub collected_at: String,
    pub cpu: CpuMetrics,
    pub memory: MemoryMetrics,
    pub disks: Vec<DiskMetrics>,
    pub network: NetworkMetrics,
    #[serde(default)]
    pub top_processes: Vec<ProcessMetrics>,
    #[serde(default)]
    pub services: Vec<ServiceStatus>,
    #[serde(default)]
    pub containers: Vec<ContainerSummary>,
    #[serde(default)]
    pub gpus: Vec<GpuMetrics>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GpuMetrics {
    pub name: String,
    pub vendor: String,
    pub usage_percent: f64,
    pub memory_used_bytes: u64,
    pub memory_total_bytes: u64,
    pub temperature_c: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CpuMetrics {
    pub usage_percent: f32,
    pub cores_count: usize,
    #[serde(default)]
    pub per_core: Vec<f32>,
    pub load_avg: LoadAverageMetrics,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoadAverageMetrics {
    pub one: f64,
    pub five: f64,
    pub fifteen: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryMetrics {
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
    pub usage_percent: f64,
    pub swap_total_bytes: u64,
    pub swap_used_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskMetrics {
    pub name: String,
    pub mount_point: String,
    pub file_system: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub used_bytes: u64,
    pub usage_percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkMetrics {
    pub rx_bytes_total: u64,
    pub tx_bytes_total: u64,
    pub rx_bytes_per_sec: u64,
    pub tx_bytes_per_sec: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessMetrics {
    pub pid: u32,
    pub name: String,
    pub cpu_percent: f32,
    pub memory_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceStatus {
    pub name: String,
    pub status: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerSummary {
    pub id: String,
    pub name: String,
    pub image: String,
    pub runtime: String,
    pub state: String,
    pub status: String,
    #[serde(default)]
    pub ports: Vec<String>,
    #[serde(default)]
    pub project: Option<String>,
    #[serde(default)]
    pub compose_service: Option<String>,
    #[serde(default)]
    pub cpu_percent: Option<f64>,
    #[serde(default)]
    pub memory_usage: Option<String>,
    #[serde(default)]
    pub net_rx: Option<String>,
    #[serde(default)]
    pub net_tx: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ContainerLiveStats {
    pub cpu_percent: f64,
    pub memory_usage: String,
    pub net_rx: String,
    pub net_tx: String,
}

fn normalize_unit_str(s: &str) -> String {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return "0 B".to_string();
    }
    trimmed
        .replace("MiB", " MB")
        .replace("GiB", " GB")
        .replace("KiB", " KB")
        .replace("kB", " KB")
        .replace("MB", " MB")
        .replace("GB", " GB")
        .replace("  ", " ")
        .trim()
        .to_string()
}

/// Parse `docker stats --no-stream --format "{{json .}}"` output keyed by 12-char ID and name.
pub fn parse_docker_stats_lines(raw: &str) -> std::collections::HashMap<String, ContainerLiveStats> {
    let mut map = std::collections::HashMap::new();
    for line in raw.lines() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        let cpu_raw = v.get("CPUPerc").and_then(|x| x.as_str()).unwrap_or("0%");
        let cpu_percent = cpu_raw.trim_end_matches('%').trim().parse::<f64>().unwrap_or(0.0);

        let mem_raw = v.get("MemUsage").and_then(|x| x.as_str()).unwrap_or("0 B / 0 B");
        let memory_usage = normalize_unit_str(mem_raw.split('/').next().unwrap_or("0 B"));

        let net_raw = v.get("NetIO").and_then(|x| x.as_str()).unwrap_or("0 B / 0 B");
        let mut net_parts = net_raw.split('/');
        let net_rx = normalize_unit_str(net_parts.next().unwrap_or("0 B"));
        let net_tx = normalize_unit_str(net_parts.next().unwrap_or("0 B"));

        let stats = ContainerLiveStats {
            cpu_percent: (cpu_percent * 100.0).round() / 100.0,
            memory_usage,
            net_rx,
            net_tx,
        };

        if let Some(id) = v.get("ID").or_else(|| v.get("Id")).and_then(|x| x.as_str()) {
            let short: String = id.chars().take(12).collect();
            if !short.is_empty() {
                map.insert(short, stats.clone());
            }
        }
        if let Some(name) = v.get("Name").and_then(|x| x.as_str()) {
            let clean = name.trim_start_matches('/').to_string();
            if !clean.is_empty() {
                map.insert(clean, stats);
            }
        }
    }
    map
}

pub fn resolve_container_action_args<'a>(action: &str, container_id: &'a str) -> Result<Vec<&'a str>, String> {
    match action {
        "start" => Ok(vec!["start", container_id]),
        "stop" => Ok(vec!["stop", container_id]),
        "restart" => Ok(vec!["restart", container_id]),
        "remove" | "delete" | "rm" => Ok(vec!["rm", "-f", container_id]),
        _ => Err(format!("Unsupported container action: {action}")),
    }
}

/// Extract `com.docker.compose.project` and `com.docker.compose.service` from Docker `Labels` string.
pub fn parse_compose_labels(labels: &str) -> (Option<String>, Option<String>) {
    let mut project = None;
    let mut service = None;
    for pair in labels.split(',') {
        if let Some((k, v)) = pair.split_once('=') {
            let key = k.trim();
            let val = v.trim();
            if val.is_empty() {
                continue;
            }
            if key == "com.docker.compose.project" {
                project = Some(val.to_string());
            } else if key == "com.docker.compose.service" {
                service = Some(val.to_string());
            }
        }
    }
    (project, service)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthClaims {
    pub sub: i64,
    pub email: String,
    pub name: String,
    pub role: String,
    pub exp: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TroubleshootingCheck {
    pub category: String,
    pub name: String,
    pub status: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WsBroadcastEvent {
    Telemetry {
        server_id: i64,
        server_name: String,
        hostname: Option<String>,
        os: String,
        cpu_cores: usize,
        status: String,
        cpu_percent: f64,
        load_one: f64,
        memory_percent: f64,
        memory_used_bytes: u64,
        memory_total_bytes: u64,
        disk_percent: f64,
        disk_used_bytes: u64,
        disk_total_bytes: u64,
        net_rx_bps: u64,
        net_tx_bps: u64,
        uptime_seconds: u64,
        containers_count: usize,
        gpus: Vec<GpuMetrics>,
        recorded_at: String,
        time: String,
    },
    Alert {
        server_id: i64,
        server_name: String,
        metric_type: String,
        severity: String,
        message: String,
        created_at: String,
    },
    ContainerEvent {
        server_id: i64,
        container_id: String,
        action: String,
        status: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AgentRpcRequest {
    TerminalInput { session_id: String, command: String },
    ContainerAction { request_id: String, runtime: String, container_id: String, action: String },
    ContainerLogs { request_id: String, runtime: String, container_id: String, tail: usize },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AgentRpcResponse {
    TerminalOutput { session_id: String, output: String, exit_code: Option<i32> },
    ContainerActionResult { request_id: String, ok: bool, message: String },
    ContainerLogsResult { request_id: String, ok: bool, lines: Vec<String>, error: Option<String> },
}
