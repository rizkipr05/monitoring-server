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

const VIRTUAL_FS_TYPES: &[&str] = &[
    "tmpfs", "devtmpfs", "squashfs", "overlay", "overlay2", "fuse.snapfuse",
    "snapfuse", "rootfs", "proc", "sysfs", "devpts", "cgroup", "cgroup2",
    "mqueue", "hugetlbfs", "debugfs", "tracefs", "securityfs", "pstore",
    "efivarfs", "autofs", "rpc_pipefs", "nfsd", "binfmt_misc", "configfs",
    "fusectl", "nsfs", "ramfs",
];

const VIRTUAL_MOUNT_PREFIXES: &[&str] = &[
    "/snap", "/usr/src/", "/usr/lib/wsl", "/usr/lib/modules", "/mnt/wsl",
    "/init", "/proc", "/sys", "/dev", "/run", "/var/lib/docker",
];

/// Return true if a mounted filesystem represents real persistent storage rather than
/// a virtual, pseudo, read-only snap/kernel-header, or WSL internal mount.
pub fn is_real_disk_mount(name: &str, file_system: &str, mount_point: &str) -> bool {
    let fs = file_system.trim().to_ascii_lowercase();
    if VIRTUAL_FS_TYPES.iter().any(|v| fs == *v) {
        return false;
    }

    let nm = name.trim().to_ascii_lowercase();
    if nm == "none" || nm == "rootfs" || nm == "snapfuse" || nm == "drivers" || nm == "tmpfs" || nm == "udev" {
        return false;
    }

    let mp = mount_point.trim();
    if mp.is_empty() {
        return false;
    }
    if VIRTUAL_MOUNT_PREFIXES.iter().any(|p| mp == *p || mp.starts_with(&format!("{p}/")) || (*p).ends_with('/') && mp.starts_with(p)) {
        return false;
    }

    true
}

/// Filter virtual/read-only mounts and deduplicate bind mounts sharing the same underlying device.
pub fn filter_and_dedup_disks(disks: &[DiskMetrics]) -> Vec<DiskMetrics> {
    let mut candidates: Vec<DiskMetrics> = disks
        .iter()
        .filter(|d| d.total_bytes > 0 && is_real_disk_mount(&d.name, &d.file_system, &d.mount_point))
        .cloned()
        .collect();

    // Sort `/` first, then shorter mount paths alphabetically so canonical mounts win over bind mounts.
    candidates.sort_by(|a, b| {
        let a_root = a.mount_point == "/";
        let b_root = b.mount_point == "/";
        b_root
            .cmp(&a_root)
            .then_with(|| a.mount_point.len().cmp(&b.mount_point.len()))
            .then_with(|| a.mount_point.cmp(&b.mount_point))
    });

    let mut seen_devices = std::collections::HashSet::new();
    let mut seen_mounts = std::collections::HashSet::new();
    let mut out = Vec::new();

    for dk in candidates {
        if !seen_mounts.insert(dk.mount_point.clone()) {
            continue;
        }
        let dev_key = dk.name.trim().trim_end_matches("\\134").to_ascii_lowercase();
        if !dev_key.is_empty() && !seen_devices.insert(dev_key) {
            continue;
        }
        out.push(dk);
    }

    out
}

/// Compute aggregate `(usage_percent, used_bytes, total_bytes)` over filtered physical disks.
pub fn summarize_disks(disks: &[DiskMetrics]) -> (f64, u64, u64) {
    let filtered = filter_and_dedup_disks(disks);
    let used: u64 = filtered.iter().map(|d| d.used_bytes).sum();
    let total: u64 = filtered.iter().map(|d| d.total_bytes).sum();
    let pct = if total > 0 {
        ((used as f64 / total as f64) * 1000.0).round() / 10.0
    } else {
        0.0
    };
    (pct, used, total)
}

/// Return true if a container name carries Docker Compose's `<12-hex>_` staging prefix.
pub fn is_ephemeral_compose_temp_name(name: &str) -> bool {
    let clean = name.trim().trim_start_matches('/');
    let bytes = clean.as_bytes();
    bytes.len() > 13 && bytes[12] == b'_' && bytes[..12].iter().all(|b| b.is_ascii_hexdigit())
}

/// Strip leading `<12-hex>_` Compose staging prefix to get a stable alert identity.
pub fn canonical_container_key(name: &str) -> String {
    let normalized = normalize_container_name(name);
    if is_ephemeral_compose_temp_name(&normalized) {
        normalized[13..].to_string()
    } else {
        normalized
    }
}

/// Normalize comma-separated Docker container `Names` to the cleanest display name.
pub fn normalize_container_name(raw_name: &str) -> String {
    let parts: Vec<&str> = raw_name
        .split(',')
        .map(|s| s.trim().trim_start_matches('/'))
        .filter(|s| !s.is_empty())
        .collect();
    if parts.is_empty() {
        return "unnamed".to_string();
    }
    if let Some(clean) = parts.iter().find(|p| !is_ephemeral_compose_temp_name(p)) {
        (*clean).to_string()
    } else {
        parts[0].to_string()
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_disk(name: &str, fs: &str, mount: &str, used: u64, total: u64) -> DiskMetrics {
        let pct = if total > 0 { ((used as f64 / total as f64) * 10000.0).round() / 100.0 } else { 0.0 };
        DiskMetrics {
            name: name.to_string(),
            mount_point: mount.to_string(),
            file_system: fs.to_string(),
            total_bytes: total,
            available_bytes: total.saturating_sub(used),
            used_bytes: used,
            usage_percent: pct,
        }
    }

    #[test]
    fn filters_wsl_snap_overlay_and_duplicate_mounts() {
        let raw = vec![
            mk_disk("none", "overlay", "/usr/lib/modules/6.18.58", 0, 16_000_000_000),
            mk_disk("/dev/sdb", "ext4", "/usr/src/linux-headers-6.18.58.1-microsoft-standard-WSL2", 101_527_552, 101_527_552),
            mk_disk("drivers", "9p", "/usr/lib/wsl/drivers", 1_366_000_000_000, 1_999_000_000_000),
            mk_disk("/dev/sdd", "ext4", "/var/lib/docker", 131_000_000_000, 1_081_000_000_000),
            mk_disk("/dev/sdd", "ext4", "/mnt/wslg/distro", 131_000_000_000, 1_081_000_000_000),
            mk_disk("/dev/sdd", "ext4", "/", 131_000_000_000, 1_081_000_000_000),
            mk_disk("C:\\134", "9p", "/mnt/c", 1_366_000_000_000, 1_999_000_000_000),
            mk_disk("D:\\134", "9p", "/mnt/d", 676_000_000_000, 4_000_000_000_000),
            mk_disk("snapfuse", "fuse.snapfuse", "/snap/core24/2322", 70_000_000, 70_000_000),
        ];

        let filtered = filter_and_dedup_disks(&raw);
        let mounts: Vec<&str> = filtered.iter().map(|d| d.mount_point.as_str()).collect();
        assert_eq!(mounts, vec!["/", "/mnt/c", "/mnt/d"]);

        let (pct, used, total) = summarize_disks(&raw);
        assert_eq!(used, 2_173_000_000_000);
        assert_eq!(total, 7_080_000_000_000);
        assert_eq!(pct, 30.7);
    }

    #[test]
    fn normalizes_compose_container_names_and_keys() {
        assert_eq!(
            normalize_container_name("97336b77dfbc_monter-wa-notif,monter-wa-notif"),
            "monter-wa-notif"
        );
        assert!(is_ephemeral_compose_temp_name("0483bfc450bd_monter-dil-worker"));
        assert!(!is_ephemeral_compose_temp_name("monter-dil-worker"));
        assert_eq!(canonical_container_key("0483bfc450bd_monter-dil-worker"), "monter-dil-worker");
    }
}
