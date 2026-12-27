# PulseNode — Full-Rust Fleet & Container Monitoring

Aplikasi **Server & Container Monitoring** berbasis **100% Rust Backend (Axum + Tokio + SQLx + Monitoring Agent)** dengan antarmuka **Vite + Tailwind CSS v4 + xterm.js**.

## Fitur Lengkap
- **Dashboard** — Monitoring real-time CPU, RAM, disk, network I/O, active alerts, dan WebSocket telemetry.
- **Stacks & Templates** — Pengelompokan container stack serta template deployment 1-klik.
- **Containers** — Pencarian, filter status (`all`, `running`, `stopped`), pill port, live streaming container logs, serta kontrol **Start / Stop / Restart**.
- **Resources & Hosts** — Inventori node, token agent (`ms_...`), grafik CPU/Memory, partisi disk, top processes, dan system services.
- **Network (`Topology` & `Proxy`)** — Pemetaan host-ke-container-ke-port dan konfigurasi reverse proxy routes.
- **Automation (`Terminal`, `Diagnostics`, `Environment`, `Alerts`, `Backups`)** — Halaman **Web Terminal (`xterm.js`)** khusus troubleshooting dengan shortcut perintah cepat (`uptime`, `df -h`, `free -m`, `docker ps -a`, `ss -tulpn`), diagnostic suite otomatis, notifikasi Webhook/Slack/Discord, dan snapshot backup SQLite.
- **Platform (`Users & Roles`, `Authentication`, `Registries`, `Audit Log`, `Settings`)** — RBAC (`admin`, `operator`, `viewer`) dengan bcrypt + HMAC-SHA256 JWT, manajemen registry OCI, serta audit log aktivitas.

## Menjalankan Aplikasi

### 1. Build Frontend
```bash
npm install
npm run build
```

### 2. Jalankan Rust Backend (`http://127.0.0.1:8000`)
```bash
cargo run -p pulsenode-backend
```

### 3. Jalankan Rust Monitoring Agent
```bash
cargo run -p monitoring-agent -- --server-url http://127.0.0.1:8000 --token ms_dev_local_agent_token_0123456789abcdef --interval 5
```

Akun demo bawaan:
- Admin: `admin@monitoring.local` / `password`
- Operator: `operator@monitoring.local` / `password`

## Pengujian
```bash
cargo test --workspace --exclude pulsenode-frontend
```
