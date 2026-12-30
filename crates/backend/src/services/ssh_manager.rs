use crate::db::ServerRecord;
use crate::handlers::fleet::process_telemetry_ingest;
use crate::state::AppState;
use chrono::Utc;
use pulsenode_shared::{
    filter_and_dedup_disks, normalize_container_name, parse_compose_labels,
    parse_docker_stats_lines, resolve_container_action_args, ContainerSummary, CpuMetrics,
    DiskMetrics, GpuMetrics, LoadAverageMetrics, MemoryMetrics, NetworkMetrics, ProcessMetrics,
    ServiceStatus, TelemetryPayload,
};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::os::unix::fs::PermissionsExt;
use std::process::Stdio;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use tokio::process::Command;
use tokio::sync::Mutex;

const ASKPASS_PATH: &str = "/tmp/pulsenode_ssh_askpass.sh";
const PTY_BRIDGE_PATH: &str = "/tmp/pulsenode_pty_bridge.py";

const PTY_BRIDGE_SCRIPT: &str = r#"import fcntl, os, pty, select, signal, struct, sys, termios
cols = int(sys.argv[1]) if len(sys.argv) > 1 else 120
rows = int(sys.argv[2]) if len(sys.argv) > 2 else 32
cmd = sys.argv[3:]
pid, master = pty.openpty()
fcntl.ioctl(master, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))
child = os.fork()
if child == 0:
    os.setsid()
    os.dup2(pid, 0)
    os.dup2(pid, 1)
    os.dup2(pid, 2)
    os.close(pid)
    os.close(master)
    try:
        fcntl.ioctl(0, termios.TIOCSCTTY, 0)
    except Exception:
        pass
    os.execvp(cmd[0], cmd)
os.close(pid)
os.set_blocking(0, False)
stdin_buf = b""
try:
    while True:
        r, _, _ = select.select([0, master], [], [], 1.0)
        if 0 in r:
            try:
                data = os.read(0, 4096)
            except BlockingIOError:
                data = b""
            except OSError:
                break
            if not data:
                break
            stdin_buf += data
            while b"\x00R:" in stdin_buf:
                idx = stdin_buf.index(b"\x00R:")
                if idx > 0:
                    os.write(master, stdin_buf[:idx])
                    stdin_buf = stdin_buf[idx:]
                nl = stdin_buf.find(b"\n")
                if nl == -1:
                    break
                ctrl = stdin_buf[3:nl].decode(errors="ignore")
                stdin_buf = stdin_buf[nl + 1:]
                parts = ctrl.split(":")
                if len(parts) == 2 and parts[0].isdigit() and parts[1].isdigit():
                    nc, nr = max(20, int(parts[0])), max(5, int(parts[1]))
                    fcntl.ioctl(master, termios.TIOCSWINSZ, struct.pack("HHHH", nr, nc, 0, 0))
            if stdin_buf and not stdin_buf.startswith(b"\x00"):
                os.write(master, stdin_buf)
                stdin_buf = b""
        if master in r:
            try:
                out = os.read(master, 8192)
            except OSError:
                break
            if not out:
                break
            os.write(1, out)
finally:
    try:
        os.kill(child, signal.SIGTERM)
    except Exception:
        pass
    try:
        os.waitpid(child, 0)
    except Exception:
        pass
"#;

fn ensure_pty_bridge_script() -> Result<&'static str, String> {
    static INIT: OnceLock<Result<(), String>> = OnceLock::new();
    let res = INIT.get_or_init(|| {
        std::fs::write(PTY_BRIDGE_PATH, PTY_BRIDGE_SCRIPT)
            .map_err(|e| format!("Failed to write PTY bridge: {e}"))
    });
    res.as_ref().map(|_| PTY_BRIDGE_PATH).map_err(Clone::clone)
}

pub fn spawn_ssh_pty_child(
    server: &ServerRecord,
    jwt_secret: &str,
    cols: u16,
    rows: u16,
) -> Result<tokio::process::Child, String> {
    let host = server
        .ssh_host
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "SSH host belum dikonfigurasi".to_string())?;
    let user = server
        .ssh_user
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "SSH username belum dikonfigurasi".to_string())?;
    let pass = server
        .ssh_password
        .as_deref()
        .map(|s| decrypt_ssh_secret(jwt_secret, s))
        .unwrap_or_default();
    let askpass = ensure_askpass_script()?;
    let bridge = ensure_pty_bridge_script()?;
    let sock = control_socket_path(server.id);
    let port_str = server.ssh_port.clamp(1, 65535).to_string();
    let target = format!("{user}@{host}");

    Command::new("python3")
        .args([
            "-u",
            bridge,
            &cols.max(40).to_string(),
            &rows.max(12).to_string(),
            "ssh",
            "-tt",
            "-o",
            "StrictHostKeyChecking=no",
            "-o",
            "UserKnownHostsFile=/dev/null",
            "-o",
            "LogLevel=ERROR",
            "-o",
            "ConnectTimeout=8",
            "-o",
            "ControlMaster=auto",
            "-o",
            "ControlPersist=180",
            "-S",
            &sock,
            "-p",
            &port_str,
            &target,
        ])
        .env("PN_SSH_PASS", &pass)
        .env("SSH_ASKPASS", askpass)
        .env("SSH_ASKPASS_REQUIRE", "force")
        .env("DISPLAY", ":0")
        .env("TERM", "xterm-256color")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("Failed to spawn interactive SSH PTY: {e}"))
}

pub fn encrypt_ssh_secret(secret_key: &str, plaintext: &str) -> String {
    if plaintext.is_empty() {
        return String::new();
    }
    let key = Sha256::digest(format!("pn-ssh-key:{secret_key}").as_bytes());
    let mut out = Vec::with_capacity(plaintext.len());
    for (i, b) in plaintext.as_bytes().iter().enumerate() {
        out.push(b ^ key[i % key.len()]);
    }
    format!("enc1:{}", hex::encode(out))
}

pub fn decrypt_ssh_secret(secret_key: &str, stored: &str) -> String {
    let Some(hex_part) = stored.strip_prefix("enc1:") else {
        return stored.to_string();
    };
    let Ok(bytes) = hex::decode(hex_part) else {
        return String::new();
    };
    let key = Sha256::digest(format!("pn-ssh-key:{secret_key}").as_bytes());
    let plain: Vec<u8> = bytes
        .iter()
        .enumerate()
        .map(|(i, b)| b ^ key[i % key.len()])
        .collect();
    String::from_utf8_lossy(&plain).to_string()
}

fn ensure_askpass_script() -> Result<&'static str, String> {
    static INIT: OnceLock<Result<(), String>> = OnceLock::new();
    let res = INIT.get_or_init(|| {
        std::fs::write(ASKPASS_PATH, "#!/bin/sh\nprintf '%s\\n' \"$PN_SSH_PASS\"\n")
            .map_err(|e| format!("Failed to write askpass helper: {e}"))?;
        std::fs::set_permissions(ASKPASS_PATH, std::fs::Permissions::from_mode(0o700))
            .map_err(|e| format!("Failed to chmod askpass helper: {e}"))?;
        Ok(())
    });
    res.as_ref().map(|_| ASKPASS_PATH).map_err(Clone::clone)
}

fn control_socket_path(server_id: i64) -> String {
    format!("/tmp/pn_ssh_ctrl_{server_id}.sock")
}

pub async fn close_ssh_socket(server_id: i64) {
    let sock = control_socket_path(server_id);
    let _ = Command::new("ssh")
        .args(["-S", &sock, "-O", "exit", "localhost"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await;
    let _ = std::fs::remove_file(&sock);
}

pub async fn run_ssh_raw(
    host: &str,
    port: i64,
    user: &str,
    password: &str,
    server_id: Option<i64>,
    remote_cmd: &str,
) -> Result<String, String> {
    let askpass = ensure_askpass_script()?;
    let port_str = port.clamp(1, 65535).to_string();
    let target = format!("{user}@{host}");

    let mut args = vec![
        "-o".to_string(),
        "StrictHostKeyChecking=no".to_string(),
        "-o".to_string(),
        "UserKnownHostsFile=/dev/null".to_string(),
        "-o".to_string(),
        "ConnectTimeout=8".to_string(),
        "-o".to_string(),
        "ServerAliveInterval=15".to_string(),
        "-o".to_string(),
        "ServerAliveCountMax=3".to_string(),
        "-o".to_string(),
        "NumberOfPasswordPrompts=1".to_string(),
        "-p".to_string(),
        port_str,
    ];

    if let Some(sid) = server_id {
        let sock = control_socket_path(sid);
        args.extend([
            "-o".to_string(),
            "ControlMaster=auto".to_string(),
            "-o".to_string(),
            "ControlPersist=180".to_string(),
            "-S".to_string(),
            sock,
        ]);
    }

    args.push(target);
    args.push(remote_cmd.to_string());

    let output = tokio::time::timeout(
        Duration::from_secs(15),
        Command::new("ssh")
            .args(&args)
            .env("PN_SSH_PASS", password)
            .env("SSH_ASKPASS", askpass)
            .env("SSH_ASKPASS_REQUIRE", "force")
            .env("DISPLAY", ":0")
            .stdin(Stdio::null())
            .output(),
    )
    .await
    .map_err(|_| format!("SSH timeout ke {host}:{port}"))?
    .map_err(|e| format!("Gagal menjalankan ssh: {e}"))?;

    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    } else {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let out = String::from_utf8_lossy(&output.stdout).trim().to_string();
        Err(if !err.is_empty() {
            err
        } else if !out.is_empty() {
            out
        } else {
            format!("SSH command exited with status {}", output.status)
        })
    }
}

pub async fn run_ssh_on_server(
    server: &ServerRecord,
    jwt_secret: &str,
    remote_cmd: &str,
) -> Result<String, String> {
    let host = server
        .ssh_host
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "SSH host belum dikonfigurasi".to_string())?;
    let user = server
        .ssh_user
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "SSH username belum dikonfigurasi".to_string())?;
    let pass = server
        .ssh_password
        .as_deref()
        .map(|s| decrypt_ssh_secret(jwt_secret, s))
        .unwrap_or_default();

    run_ssh_raw(host, server.ssh_port, user, &pass, Some(server.id), remote_cmd).await
}

pub async fn test_ssh_connection(
    host: &str,
    port: i64,
    user: &str,
    password: &str,
) -> Result<serde_json::Value, String> {
    let cmd = concat!(
        "echo \"HOST=$(hostname 2>/dev/null || uname -n)\"; ",
        "echo \"KERNEL=$(uname -r)\"; ",
        "echo \"ARCH=$(uname -m)\"; ",
        "echo \"CORES=$(nproc 2>/dev/null || grep -c '^processor' /proc/cpuinfo)\"; ",
        "OS=$(grep -E '^PRETTY_NAME=' /etc/os-release 2>/dev/null | cut -d= -f2- | tr -d '\"'); ",
        "echo \"OS=${OS:-Linux}\"; ",
        "if command -v docker >/dev/null 2>&1; then ",
        "DC=$(docker ps -q 2>/dev/null | wc -l); echo \"DOCKER=$DC\"; ",
        "else echo \"DOCKER=none\"; fi"
    );
    let raw = run_ssh_raw(host.trim(), port, user.trim(), password, None, cmd).await?;
    let mut map = HashMap::new();
    for line in raw.lines() {
        if let Some((k, v)) = line.split_once('=') {
            map.insert(k.trim(), v.trim().to_string());
        }
    }
    Ok(serde_json::json!({
        "ok": true,
        "hostname": map.get("HOST").cloned().unwrap_or_else(|| host.to_string()),
        "os": map.get("OS").cloned().unwrap_or_else(|| "Linux".into()),
        "kernel": map.get("KERNEL").cloned().unwrap_or_default(),
        "arch": map.get("ARCH").cloned().unwrap_or_else(|| "x86_64".into()),
        "cpu_cores": map.get("CORES").and_then(|s| s.parse::<usize>().ok()).unwrap_or(1),
        "docker_running": map.get("DOCKER").cloned().unwrap_or_else(|| "none".into()),
    }))
}

fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

pub async fn run_ssh_container_action(
    server: &ServerRecord,
    jwt_secret: &str,
    runtime: &str,
    container_id: &str,
    action: &str,
) -> Result<String, String> {
    let bin = if runtime == "podman" { "podman" } else { "docker" };
    let args = resolve_container_action_args(action, container_id)?;
    let cmd = format!(
        "{bin} {}",
        args.into_iter().map(sh_quote).collect::<Vec<_>>().join(" ")
    );
    run_ssh_on_server(server, jwt_secret, &cmd).await?;
    Ok(format!("{bin} {action} {container_id} via SSH succeeded"))
}

pub async fn fetch_ssh_container_logs(
    server: &ServerRecord,
    jwt_secret: &str,
    runtime: &str,
    container_id: &str,
    tail: usize,
) -> Result<Vec<String>, String> {
    let bin = if runtime == "podman" { "podman" } else { "docker" };
    let tail_n = tail.clamp(10, 500);
    let cmd = format!(
        "{bin} logs --tail {tail_n} --timestamps {} 2>&1",
        sh_quote(container_id)
    );
    let raw = run_ssh_on_server(server, jwt_secret, &cmd).await?;
    Ok(raw.lines().map(ToString::to_string).collect())
}

const REMOTE_TELEMETRY_SCRIPT: &str = r#"sh -c '
echo "===SYS==="
hostname 2>/dev/null || uname -n
uname -r
uname -m
cat /proc/uptime 2>/dev/null | awk "{print \$1}"
grep -E "^(NAME|VERSION_ID)=" /etc/os-release 2>/dev/null
echo "===CPU==="
nproc 2>/dev/null || grep -c "^processor" /proc/cpuinfo
cat /proc/loadavg 2>/dev/null
awk "/^cpu /{print \$2,\$3,\$4,\$5,\$6,\$7,\$8,\$9}" /proc/stat
sleep 0.2
awk "/^cpu /{print \$2,\$3,\$4,\$5,\$6,\$7,\$8,\$9}" /proc/stat
echo "===MEM==="
awk "/^(MemTotal|MemFree|MemAvailable|Buffers|Cached|SwapTotal|SwapFree):/{print \$1,\$2}" /proc/meminfo
echo "===DISK==="
df -B1 -T -P -x tmpfs -x devtmpfs -x squashfs -x overlay 2>/dev/null | tail -n +2
echo "===NET==="
awk "NR>2 && \$1 !~ /^lo:/{gsub(/:/,\"\",\$1); rx+=\$2; tx+=\$10} END{printf \"%.0f %.0f\n\", rx, tx}" /proc/net/dev
echo "===GPU==="
if command -v nvidia-smi >/dev/null 2>&1; then
  nvidia-smi --query-gpu=name,utilization.gpu,memory.used,memory.total,temperature.gpu --format=csv,noheader,nounits 2>/dev/null || true
fi
for d in /sys/class/drm/card*/device; do
  [ -r "$d/gpu_busy_percent" ] || continue
  u=$(cat "$d/gpu_busy_percent" 2>/dev/null || echo 0)
  vu=$(cat "$d/mem_info_vram_used" 2>/dev/null || echo 0)
  vt=$(cat "$d/mem_info_vram_total" 2>/dev/null || echo 0)
  drv=$(grep "^DRIVER=" "$d/uevent" 2>/dev/null | cut -d= -f2)
  t=$(cat "$d"/hwmon/hwmon*/temp1_input 2>/dev/null | head -n1 || echo 0)
  echo "DRM|${drv:-GPU}|$u|$vu|$vt|$t"
done
echo "===PS==="
ps -eo pid=,pcpu=,rss=,comm= --sort=-pcpu 2>/dev/null | head -n 10
echo "===SVC==="
if command -v systemctl >/dev/null 2>&1; then
  systemctl list-units --type=service --state=running --no-pager --no-legend 2>/dev/null | head -n 10
fi
echo "===DSTATS==="
if command -v docker >/dev/null 2>&1; then
  docker stats --no-stream --format "{{json .}}" 2>/dev/null || true
fi
echo "===DOCKER==="
if command -v docker >/dev/null 2>&1; then
  docker ps -a --no-trunc --format "{{json .}}" 2>/dev/null || true
fi
'"#;

fn compute_cpu_pct(line1: &str, line2: &str) -> f32 {
    let parse_nums = |s: &str| -> Vec<u64> {
        s.split_whitespace().filter_map(|w| w.parse::<u64>().ok()).collect()
    };
    let a = parse_nums(line1);
    let b = parse_nums(line2);
    if a.len() < 4 || b.len() < 4 {
        return 0.0;
    }
    let sum_a: u64 = a.iter().sum();
    let sum_b: u64 = b.iter().sum();
    let idle_a = a[3] + a.get(4).copied().unwrap_or(0);
    let idle_b = b[3] + b.get(4).copied().unwrap_or(0);
    let total_delta = sum_b.saturating_sub(sum_a);
    let idle_delta = idle_b.saturating_sub(idle_a);
    if total_delta == 0 {
        return 0.0;
    }
    let busy = total_delta.saturating_sub(idle_delta) as f64;
    (((busy / total_delta as f64) * 10000.0).round() / 100.0) as f32
}

pub fn parse_remote_telemetry(
    raw: &str,
    prev_net: Option<(u64, u64, Instant)>,
) -> (TelemetryPayload, (u64, u64, Instant)) {
    let mut section = "";
    let mut sys_lines: Vec<&str> = Vec::new();
    let mut cpu_lines: Vec<&str> = Vec::new();
    let mut mem_lines: Vec<&str> = Vec::new();
    let mut disk_lines: Vec<&str> = Vec::new();
    let mut net_lines: Vec<&str> = Vec::new();
    let mut gpu_lines: Vec<&str> = Vec::new();
    let mut ps_lines: Vec<&str> = Vec::new();
    let mut svc_lines: Vec<&str> = Vec::new();
    let mut dstats_raw = String::new();
    let mut docker_lines: Vec<&str> = Vec::new();

    for line in raw.lines() {
        let t = line.trim();
        if t.starts_with("===") && t.ends_with("===") {
            section = t;
            continue;
        }
        if t.is_empty() {
            continue;
        }
        match section {
            "===SYS===" => sys_lines.push(t),
            "===CPU===" => cpu_lines.push(t),
            "===MEM===" => mem_lines.push(t),
            "===DISK===" => disk_lines.push(t),
            "===NET===" => net_lines.push(t),
            "===GPU===" => gpu_lines.push(t),
            "===PS===" => ps_lines.push(t),
            "===SVC===" => svc_lines.push(t),
            "===DSTATS===" => {
                dstats_raw.push_str(t);
                dstats_raw.push('\n');
            }
            "===DOCKER===" => docker_lines.push(t),
            _ => {}
        }
    }

    let hostname = sys_lines.first().map(|s| s.to_string());
    let kernel_version = sys_lines.get(1).map(|s| s.to_string());
    let arch = sys_lines.get(2).copied().unwrap_or("x86_64").to_string();
    let uptime_seconds = sys_lines
        .get(3)
        .and_then(|s| s.parse::<f64>().ok())
        .map(|f| f.max(0.0) as u64)
        .unwrap_or(0);
    let mut os_name = None;
    let mut os_version = None;
    for l in sys_lines.iter().skip(4) {
        if let Some(v) = l.strip_prefix("NAME=") {
            os_name = Some(v.trim_matches('"').to_string());
        } else if let Some(v) = l.strip_prefix("VERSION_ID=") {
            os_version = Some(v.trim_matches('"').to_string());
        }
    }

    let cores_count = cpu_lines
        .first()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(1)
        .max(1);
    let load_parts: Vec<f64> = cpu_lines
        .get(1)
        .unwrap_or(&"")
        .split_whitespace()
        .take(3)
        .filter_map(|w| w.parse::<f64>().ok())
        .collect();
    let load_avg = LoadAverageMetrics {
        one: load_parts.first().copied().unwrap_or(0.0),
        five: load_parts.get(1).copied().unwrap_or(0.0),
        fifteen: load_parts.get(2).copied().unwrap_or(0.0),
    };
    let cpu_usage = match (cpu_lines.get(2), cpu_lines.get(3)) {
        (Some(a), Some(b)) => compute_cpu_pct(a, b),
        _ => 0.0,
    };

    let mut mem_kv: HashMap<&str, u64> = HashMap::new();
    for l in &mem_lines {
        let mut sp = l.split_whitespace();
        if let (Some(k), Some(v)) = (sp.next(), sp.next()) {
            let kb = v.parse::<u64>().unwrap_or(0);
            mem_kv.insert(k.trim_end_matches(':'), kb * 1024);
        }
    }
    let total_mem = *mem_kv.get("MemTotal").unwrap_or(&0);
    let avail_mem = mem_kv.get("MemAvailable").copied().unwrap_or_else(|| {
        mem_kv.get("MemFree").copied().unwrap_or(0)
            + mem_kv.get("Buffers").copied().unwrap_or(0)
            + mem_kv.get("Cached").copied().unwrap_or(0)
    });
    let used_mem = total_mem.saturating_sub(avail_mem);
    let mem_pct = if total_mem > 0 {
        ((used_mem as f64 / total_mem as f64) * 10000.0).round() / 100.0
    } else {
        0.0
    };
    let swap_total = *mem_kv.get("SwapTotal").unwrap_or(&0);
    let swap_free = *mem_kv.get("SwapFree").unwrap_or(&0);
    let swap_used = swap_total.saturating_sub(swap_free);

    let mut raw_disks = Vec::new();
    for l in &disk_lines {
        let parts: Vec<&str> = l.split_whitespace().collect();
        if parts.len() < 7 {
            continue;
        }
        let mount = parts[6].to_string();
        let total = parts[2].parse::<u64>().unwrap_or(0);
        let used = parts[3].parse::<u64>().unwrap_or(0);
        let avail = parts[4].parse::<u64>().unwrap_or(0);
        if total == 0 {
            continue;
        }
        let pct = ((used as f64 / total as f64) * 10000.0).round() / 100.0;
        raw_disks.push(DiskMetrics {
            name: parts[0].to_string(),
            mount_point: mount,
            file_system: parts[1].to_string(),
            total_bytes: total,
            available_bytes: avail,
            used_bytes: used,
            usage_percent: pct,
        });
    }
    let disks = filter_and_dedup_disks(&raw_disks);

    let net_nums: Vec<u64> = net_lines
        .first()
        .unwrap_or(&"")
        .split_whitespace()
        .filter_map(|w| w.parse::<u64>().ok())
        .collect();
    let rx_total = net_nums.first().copied().unwrap_or(0);
    let tx_total = net_nums.get(1).copied().unwrap_or(0);
    let now_inst = Instant::now();
    let (rx_bps, tx_bps) = match prev_net {
        Some((prx, ptx, t)) => {
            let secs = now_inst.duration_since(t).as_secs_f64().max(0.5);
            (
                (rx_total.saturating_sub(prx) as f64 / secs) as u64,
                (tx_total.saturating_sub(ptx) as f64 / secs) as u64,
            )
        }
        None => (0, 0),
    };

    let mut gpus = Vec::new();
    for l in &gpu_lines {
        if let Some(rest) = l.strip_prefix("DRM|") {
            let p: Vec<&str> = rest.split('|').collect();
            if p.len() >= 5 {
                let drv = p[0];
                let vendor = if drv.contains("amd") { "AMD" } else if drv.contains("i915") || drv.contains("xe") { "Intel" } else { "GPU" };
                let usage = p[1].parse::<f64>().unwrap_or(0.0);
                let vram_used = p[2].parse::<u64>().unwrap_or(0);
                let vram_total = p[3].parse::<u64>().unwrap_or(0);
                let temp_raw = p[4].parse::<f64>().unwrap_or(0.0);
                gpus.push(GpuMetrics {
                    name: format!("{vendor} ({drv})"),
                    vendor: vendor.to_string(),
                    usage_percent: usage,
                    memory_used_bytes: vram_used,
                    memory_total_bytes: vram_total,
                    temperature_c: if temp_raw > 0.0 { Some((temp_raw / 100.0).round() / 10.0) } else { None },
                });
            }
        } else {
            let p: Vec<&str> = l.split(',').map(str::trim).collect();
            if p.len() >= 5 {
                gpus.push(GpuMetrics {
                    name: p[0].to_string(),
                    vendor: "NVIDIA".to_string(),
                    usage_percent: p[1].parse::<f64>().unwrap_or(0.0),
                    memory_used_bytes: p[2].parse::<u64>().unwrap_or(0) * 1024 * 1024,
                    memory_total_bytes: p[3].parse::<u64>().unwrap_or(0) * 1024 * 1024,
                    temperature_c: p[4].parse::<f64>().ok(),
                });
            }
        }
    }

    let top_processes = ps_lines
        .iter()
        .filter_map(|l| {
            let p: Vec<&str> = l.split_whitespace().collect();
            if p.len() < 4 {
                return None;
            }
            Some(ProcessMetrics {
                pid: p[0].parse().unwrap_or(0),
                cpu_percent: p[1].parse().unwrap_or(0.0),
                memory_bytes: p[2].parse::<u64>().unwrap_or(0) * 1024,
                name: p[3..].join(" "),
            })
        })
        .collect();

    let services = svc_lines
        .iter()
        .filter_map(|l| {
            let p: Vec<&str> = l.split_whitespace().collect();
            if p.len() < 4 {
                return None;
            }
            Some(ServiceStatus {
                name: p[0].trim_end_matches(".service").to_string(),
                status: if p[3] == "running" { "running".into() } else { p[3].into() },
                description: p[4..].join(" "),
            })
        })
        .collect();

    let stats_map = parse_docker_stats_lines(&dstats_raw);
    let containers = docker_lines
        .iter()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .map(|v| {
            let id: String = v.get("ID").or_else(|| v.get("Id")).and_then(|x| x.as_str()).unwrap_or("").chars().take(12).collect();
            let raw_name = v.get("Names").and_then(|x| x.as_str()).unwrap_or("unnamed").trim_start_matches('/').to_string();
            let name = normalize_container_name(&raw_name);
            let image = v.get("Image").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let state = v.get("State").and_then(|x| x.as_str()).unwrap_or("unknown").to_lowercase();
            let status = v.get("Status").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let ports_raw = v.get("Ports").and_then(|x| x.as_str()).unwrap_or("");
            let ports = if ports_raw.is_empty() { Vec::new() } else { ports_raw.split(',').map(|p| p.trim().to_string()).collect() };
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
                runtime: "docker".to_string(),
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
        .collect();

    let payload = TelemetryPayload {
        hostname,
        os_name,
        os_version,
        kernel_version,
        arch,
        uptime_seconds,
        collected_at: Utc::now().to_rfc3339(),
        cpu: CpuMetrics {
            usage_percent: cpu_usage,
            cores_count,
            per_core: Vec::new(),
            load_avg,
        },
        memory: MemoryMetrics {
            total_bytes: total_mem,
            used_bytes: used_mem,
            available_bytes: avail_mem,
            usage_percent: mem_pct,
            swap_total_bytes: swap_total,
            swap_used_bytes: swap_used,
        },
        disks,
        network: NetworkMetrics {
            rx_bytes_total: rx_total,
            tx_bytes_total: tx_total,
            rx_bytes_per_sec: rx_bps,
            tx_bytes_per_sec: tx_bps,
        },
        top_processes,
        services,
        containers,
        gpus,
    };

    (payload, (rx_total, tx_total, now_inst))
}

pub fn spawn_ssh_poller(state: AppState) {
    tokio::spawn(async move {
        let net_state: Arc<Mutex<HashMap<i64, (u64, u64, Instant)>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let active_polls: Arc<Mutex<HashSet<i64>>> = Arc::new(Mutex::new(HashSet::new()));

        loop {
            let servers = state.db.list_servers().await.unwrap_or_default();
            for srv in servers {
                if srv.connection_mode != "ssh" {
                    continue;
                }
                let sid = srv.id;
                {
                    let mut guard = active_polls.lock().await;
                    if !guard.insert(sid) {
                        continue;
                    }
                }

                let st = state.clone();
                let net_ref = net_state.clone();
                let active_ref = active_polls.clone();
                tokio::spawn(async move {
                    let prev = { net_ref.lock().await.get(&sid).copied() };
                    match run_ssh_on_server(&srv, &st.jwt_secret, REMOTE_TELEMETRY_SCRIPT).await {
                        Ok(raw) => {
                            let (payload, next_net) = parse_remote_telemetry(&raw, prev);
                            net_ref.lock().await.insert(sid, next_net);
                            let ip = srv.ssh_host.as_deref();
                            if let Err(e) = process_telemetry_ingest(&st, &srv, &payload, ip).await {
                                tracing::warn!(server_id = sid, "SSH telemetry ingest error: {e}");
                            }
                        }
                        Err(e) => {
                            tracing::warn!(server_id = sid, host = ?srv.ssh_host, "SSH poll failed: {e}");
                        }
                    }
                    active_ref.lock().await.remove(&sid);
                });
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    });
}
