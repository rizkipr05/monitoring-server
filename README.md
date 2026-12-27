# PulseNode — Full-Rust Web Service & Container Monitoring

Aplikasi **Server & Container Monitoring** berbasis **Rust Web Service (Axum + Tokio + SQLx + Monitoring Agent)** dengan SPA frontend **Vite + Tailwind CSS v4 + xterm.js**.

## Struktur Folder
```text
├── crates/
│   ├── shared/                 # Protocol structs & shared telemetry types
│   ├── agent/                  # Rust monitoring-agent (host, Docker/Podman, terminal RPC)
│   └── backend/src/            # Rust Web Service (Axum)
│       ├── auth/               # JWT HMAC-SHA256, bcrypt, RBAC guards
│       ├── db/                 # SQLite/MySQL DbPool & record models
│       ├── services/           # Business logic (container_runtime, fleet_logic)
│       ├── handlers/           # REST API handlers (auth, fleet, containers, network, automation, platform)
│       └── ws/                 # WebSocket hub (telemetry, agent, terminal, container logs)
├── frontend/src/
│   ├── core/                   # API client, formatters, layout shell
│   ├── services/               # Modular Web Service clients per domain
│   ├── components/             # Shared UI modals (Register Host, Container Logs)
│   └── pages/
│       ├── auth/               # login, register
│       ├── fleet/              # dashboard, stacks, templates, containers, resources, hosts, host-detail
│       ├── network/            # topology, proxy
│       ├── automation/         # terminal, diagnostics, environment, alerts, backups
│       └── platform/           # users, authentication, registries, audit-log, settings
├── deploy/
│   ├── run.sh                  # Build & jalankan backend + agent sekaligus
│   └── systemd/                # Unit systemd (pulsenode-backend.service, pulsenode-agent.service)
└── database/
    └── database.sqlite         # SQLite database + backups/
```

## Menjalankan Web Service
```bash
npm run build
cargo run -p pulsenode-backend
```
Jalankan agent pada host target:
```bash
cargo run -p monitoring-agent -- --server-url http://127.0.0.1:8000 --token ms_dev_local_agent_token_0123456789abcdef --interval 5
```
Service Discovery endpoint: `GET http://127.0.0.1:8000/api/v1`

Akun demo:
- Admin: `admin@monitoring.local` / `password`
- Operator: `operator@monitoring.local` / `password`
