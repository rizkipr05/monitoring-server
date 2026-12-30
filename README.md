# PulseNode — Multi-Server Infrastructure & Docker Monitoring

Panel monitoring infrastruktur real-time berbasis **100% Rust (Axum + Tokio + SQLx)**, **PostgreSQL 16**, **Vite + Tailwind CSS**, **xterm.js**, dan **WebSocket** (`1s` live telemetry).

---

## 1. Akses Panel Monitoring (Lewat Tailscale / IP)

Setelah ter-deploy di server **UP3TJ (`DESKTOP-56GH06V`)**, panel dapat dibuka dari device lain (laptop, PC, maupun HP) yang sudah terhubung ke jaringan **Tailscale** yang sama:

- **URL Web Panel**: `http://100.116.151.125:8090`
- **Login Admin Default**:
  - Email: `admin@monitoring.local`
  - Password: `password` *(disarankan segera ganti password di menu **Users & Roles**)*
- **Login Operator**:
  - Email: `operator@monitoring.local`
  - Password: `password`

> **Catatan Tailscale**: `100.116.151.125` adalah IP `tailscale0` langsung di Linux `DESKTOP-56GH06V` sehingga port `8090` bisa diakses langsung tanpa konfigurasi Windows port-forwarding tambahan.

---

## 2. Cara Menyambungkan Server Baru (Semua Provider VPS / Cloud)

PulseNode mendukung koneksi ke **semua provider** (Hostinger VPS, AWS, Google Cloud, DigitalOcean, Biznet Gio, IDCloudHost, Vultr, Tailscale LAN, maupun Bare Metal).

### Cara A — Lewat Web Panel via SSH + Password (Paling Praktis, Tanpa Install Agent)

1. Buka menu **Hosts** (`/hosts`) atau klik **`+ Register Host`** / **`+ Tambah Server`** di Dashboard.
2. Pilih tab **SSH Auto-Connect (VPS/Cloud)**.
3. Isi detail server target:
   - **Nama Server**: contoh `Hostinger Prod 01` atau `AWS Singapore`
   - **Provider Server**: pilih provider (`Hostinger VPS`, `Tailscale`, `AWS EC2`, dll.)
   - **Host / IP SSH**: IP publik atau IP Tailscale server (contoh: `100.65.17.40`)
   - **Port SSH**: `22` (atau port custom VPS Anda)
   - **Username SSH**: contoh `up3tj`, `root`, atau `ubuntu`
   - **Password SSH**: password user SSH tersebut
4. Klik **Test Koneksi SSH** untuk memastikan hostname, CPU cores, OS, dan Docker terbaca.
5. Klik **Simpan & Hubungkan**.
   - PulseNode otomatis memulai polling **CPU, GPU, RAM, Storage, Network, Docker Containers (`Frontend`/`Backend`/`Worker`/`Database`)** tiap 2 detik.
   - Menu **Terminal (`>_`)** otomatis membuka sesi SSH PTY interaktif langsung ke `user@ip` tersebut.
   - Tombol **Logs / Start / Restart / Stop / Hapus Container** otomatis dieksekusi ke server tersebut lewat SSH.

### Cara B — Menggunakan `monitoring-agent` (Push Telemetry 1 Detik)

Cocok jika ingin streaming metrik 1 detik penuh dari node Linux ke PulseNode:

1. Di panel **Hosts** -> klik **`+ Tambah Server`** -> pilih tab **Push Agent Token** -> isi nama server -> klik **Simpan & Hubungkan**.
2. Salin token `ms_...` yang muncul.
3. Jalankan binary `monitoring-agent` di server target:

```bash
./monitoring-agent \
  --server-url http://100.116.151.125:8090 \
  --token ms_TOKEN_DARI_PANEL \
  --interval 1
```

---

## 3. Notifikasi WhatsApp Otomatis (Container Mati / Resource Tinggi)

1. Buka menu **Alerts** (`/alerts`).
2. Pada panel **Tambah Channel Notifikasi**, pilih tipe **`WhatsApp (WA Gateway)`**.
3. Pilih preset gateway yang digunakan:
   - **WAHA** (Self-hosted Docker gratis, endpoint `http://127.0.0.1:3000/api/sendText`)
   - **Fonnte / Wablas / Evolution API / CallMeBot**
   - **Generic WA Bot / Custom JSON** (mengirim JSON `target`, `to`, `phone`, `message`, `text`)
4. Masukkan nomor WA tujuan (`628xxxxxxxxxx`) atau ID grup WA (`120363xxxxxxx@g.us`) dan Endpoint URL.
5. Klik **Simpan Channel Notifikasi**, lalu tekan **Test Kirim**.
6. Ketika ada container yang **berhenti (`exited`/`dead`)**, `unhealthy`, atau menghilang, PulseNode otomatis mengirim pesan alert ke WhatsApp dan mengirim pesan **Recovery** saat container kembali `running`.

---

## 4. Mengelola Service PulseNode di Server (`100.116.151.125`)

Folder deployment di server target: `~/pulsenode`

- **Database PostgreSQL**: container Docker `pulsenode-postgres` (`postgres:16-alpine`, port `127.0.0.1:5433`, database/user `pulsenode`).
- **Menjalankan Backend + Agent**:
  ```bash
  cd ~/pulsenode && ./start.sh
  ```
- **Menghentikan Backend + Agent**:
  ```bash
  cd ~/pulsenode && ./stop.sh
  ```
- **Melihat Log Live**:
  ```bash
  tail -f ~/pulsenode/logs/backend.log ~/pulsenode/logs/agent.log
  ```

---

## 5. Development Lokal (Build dari Source)

```bash
# 1. Build frontend SPA
npm install && npm run build

# 2. Jalankan unit test & build release Rust
cargo test --workspace --exclude pulsenode-frontend
cargo build --release -p pulsenode-backend -p monitoring-agent
```
