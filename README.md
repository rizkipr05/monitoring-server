# PulseNode — Server & Container Monitoring (Laravel + Rust)

Aplikasi **Server & Container Monitoring** terpadu dalam satu repositori (`monitoring-server/`) yang menggabungkan **Rust (Axum + Tokio + SQLx + Leptos WASM + Agent)** dengan **Laravel 13 + Tailwind CSS v4 + xterm.js**.

## Fitur Utama
1. **Dashboard Overview** — Monitoring real-time CPU, RAM, disk, network RX/TX, uptime, dan KPI fleet via WebSocket + polling fallback.
2. **Server Management** — Registrasi multi-server, generasi token agent (`ms_...`), dan ambang batas alert per server.
3. **Container Management (Docker & Podman)** — Daftar container, image, state, port, serta aksi **Start / Stop / Restart** via API Docker & Podman.
4. **Container Logs** — Streaming log container real-time melalui WebSocket dengan pencarian kata kunci.
5. **Web Terminal** — Terminal interaktif di browser menggunakan **`xterm.js`** yang terhubung melalui WebSocket ke Rust Axum & Agent.
6. **System Monitoring** — Top processes, system services, partisi storage, per-core CPU, dan load average.
7. **Troubleshooting Center** — Suite diagnostik otomatis kondisi server, container runtime, konektivitas network, dan error alerts.
8. **Alert & Notification** — Alert threshold otomatis + integrasi Webhook / Slack / Discord.
9. **Authentication & Access Control (RBAC)** — Login, registrasi, manajemen user, dan hak akses berbasis role (`admin`, `operator`, `viewer`).

## Struktur Workspace
- `app/`, `routes/`, `resources/`, `database/` — **Laravel** (Auth, RBAC, Admin UI, Dashboard Blade, Vite + `xterm.js`)
- `crates/shared` — Shared protocol & payload structs
- `crates/backend` — **Rust Axum** API, WebSocket hub (`/ws/telemetry`, `/ws/agent`, `/ws/terminal/{id}`, `/ws/containers/{id}/{cid}/logs`), SQLx (SQLite/MySQL), Docker/Podman & Webhook engine
- `crates/agent` — **Rust Agent** (`monitoring-agent`) pengumpul metrik host, services, Docker/Podman containers, dan remote RPC terminal/logs
- `crates/frontend` — **Leptos (CSR WASM)** komponen live telemetry stream untuk disematkan ke UI Laravel

## Menjalankan Aplikasi

### 1. Setup Laravel & Database
```powershell
php artisan migrate --seed
npm run build
php artisan serve
```
Buka `http://127.0.0.1:8000`
Akun demo hasil seed:
- Admin: `admin@monitoring.local` / `password`
- Operator: `operator@monitoring.local` / `password`

### 2. Jalankan Rust Axum Backend
```powershell
cargo run -p pulsenode-backend
```
Default listen di `http://127.0.0.1:8081` (menggunakan `DATABASE_URL=sqlite://database/database.sqlite` atau MySQL `mysql://...`).

### 3. Jalankan Rust Monitoring Agent
```powershell
cargo run -p monitoring-agent -- --server-url http://127.0.0.1:8081 --token ms_dev_local_agent_token_0123456789abcdef --interval 5
```
Untuk uji metrik lokal tanpa mengirim HTTP:
```powershell
cargo run -p monitoring-agent -- --dry-run --once
```

### 4. Build Leptos WASM Frontend (opsional untuk live feed WASM)
```powershell
cargo build -p pulsenode-frontend --target wasm32-unknown-unknown --release
wasm-bindgen target/wasm32-unknown-unknown/release/pulsenode_frontend.wasm --out-dir public/wasm --target web
```

## Pengujian
- Laravel tests: `php artisan test`
- Rust tests: `cargo test`
