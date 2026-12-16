# WebDevDock — Konsep Arsitektur & Portabilitas Windows + Linux

Dokumen ini menjelaskan desain teknis inti untuk **WebDevDock** berbasis **Rust + Tauri v2** agar dapat berjalan secara portabel di **Windows 10/11** dan **Linux** dari satu direktori `Local-Server` yang sama.

---

## 1. Perbandingan Arsitektur

```text
SEBELUMNYA — WebDevWin (Windows-Only, Web-Hosted)
  Browser (https://webdevwin.test)
    └──► Nginx (443) ──► webdevwin.exe (Go HTTP :3030) ──► Win32 / PowerShell / OpenSSL CLI
           ▲ Putus koneksi sendiri jika Nginx di-stop/restart

BARU — WebDevDock (Cross-Platform Portable Desktop, Rust + Tauri v2)
  ┌────────────────────────────────────────────────────────────────────────┐
  │  WebDevDock Desktop Shell (Tauri v2: WebView2 / WebKitGTK)             │
  │  ├── Frontend (WebDevDock/src/): Vite + React 19 + Tailwind v4 + UI    │
  │  │     └── src/lib/bridge.ts ──► Tauri IPC invoke() & listen()         │
  │  ├── System Tray + Single Instance + Native Dialogs                    │
  │  └── Rust Core Engine (WebDevDock/src-tauri/src/)                      │
  │        ├── config/     (Portable BaseDir & Settings v2 Resolver)       │
  │        ├── core/       (nginx, php, projects, runner, ssl, db, metrics)│
  │        └── platform/   (PlatformOps Trait)                             │
  │              ├── windows.rs (Win32, SCM, UAC, CertStore, Registry)     │
  │              └── linux.rs   (POSIX/PGID, systemd, pkexec/setcap, NSS)  │
  └────────────────────────────────────────────────────────────────────────┘
          │ kontrol langsung & independen
          ▼
    [Nginx]   [PHP 7.4–8.4 FastCGI]   [Node/React/Astro/Go/Rust]   [Databases]
```

---

## 2. Tata Letak Direktori Portabel Dual-OS (Drop-In Compatible)

Satu direktori induk `Local-Server/` berbagi seluruh proyek dan sertifikat antar OS, sementara binary runtime dipisahkan per OS dengan fallback otomatis ke struktur lama:

```text
Local-Server/
├── WebDevDock/                   # Root proyek aplikasi migrasi (Rust + Tauri v2)
│   ├── docs/                     # ROLE.md, PRD.md, CONCEPT.md, MIGRATION_PLAN.md
│   ├── src/                      # Frontend modular (Vite + React 19 + TS + Tailwind v4)
│   └── src-tauri/                # Backend Rust + Tauri v2
├── www/                          # [SHARED] 33+ proyek existing (tidak diubah)
├── ssl-ca/                       # [SHARED] Root CA & backup sites/
├── nginx/                        # [LEGACY/SHARED] conf/sites-enabled/*.conf + Win nginx
├── php/                          # [LEGACY WIN] php74..php84
├── bin/                          # [LEGACY WIN] composer, nvm, cacert.pem
├── .pm2/                         # [LEGACY STATE] pids/ & logs/
└── runtime/                      # [PORTABLE DUAL-OS - Opsional/Fase 5-6]
    ├── windows/
    │   ├── nginx/
    │   ├── php/php74..php84/
    │   └── bin/
    ├── linux/
    │   ├── nginx/                # Static/portable nginx atau fallback /usr/sbin/nginx
    │   ├── php/php74..php84/     # static-php-cli atau fallback system php-fpm
    │   └── bin/shims/            # Symlink CLI portabel (php, composer, node)
    └── state/                    # workspace.json, pids/, logs/, backups/
```

### Aturan Resolusi Path (`config::WorkspacePaths`)
1. Menentukan `BaseDir`:
   - Cek env `WEBDEV_BASE_DIR` / `WEBDEVWIN_BASE_DIR`.
   - Jika tidak ada, telusuri dari lokasi executable/CWD ke atas mencari direktori induk yang berisi `www/` dan (`nginx/` atau `runtime/`).
2. Menentukan `RuntimeDir`:
   - Windows: prioritaskan `runtime/windows/{nginx,php,bin}`, fallback otomatis ke `{nginx,php,bin}` di root `BaseDir`.
   - Linux: prioritaskan `runtime/linux/{nginx,php,bin}`, fallback otomatis ke binary sistem (`/usr/sbin/nginx`, `/usr/bin/php-fpm*`, `which`).

---

## 3. Portable Path Relocator (`PathGuard`)

Masalah terbesar portabilitas `Local-Server` adalah path absolut seperti `root D:\Local-Server/www/admin-logo/public;` di dalam `nginx/conf/sites-enabled/*.conf` dan `curl.cainfo="D:\Local-Server\bin\cacert.pem"` di `php.ini`.

**Mekanisme `PathGuard` saat startup**:
1. Bandingkan `current_base_dir` (format canonical forward-slash) dengan `last_base_dir` di `runtime/state/workspace.json`.
2. Jika berbeda (misal folder dipindah dari `D:\Local-Server` ke `E:\Dev\Local-Server` atau dibuka di Linux `/mnt/ssd/Local-Server`):
   - Buat snapshot backup file konfigurasi sebelum modifikasi.
   - Ganti prefix path lama pada seluruh `sites-enabled/*.conf` dan `php/*/php.ini` ke `current_base_dir`.
   - Jalankan `nginx -t` untuk memverifikasi validitas. Jika gagal, rollback otomatis ke snapshot.
   - Simpan `current_base_dir` baru ke `workspace.json`.

---

## 4. Desain Trait Abstraksi OS (`PlatformOps`)

Seluruh logika spesifik OS diisolasi di `src-tauri/src/platform/`:

```rust
pub trait PlatformOps: Send + Sync {
    fn os_id(&self) -> &'static str; // "windows" | "linux"
    fn hosts_file_path(&self) -> PathBuf;
    fn open_path(&self, path: &Path) -> Result<(), String>;
    fn is_process_running(&self, pid: u32) -> bool;
    fn list_listening_ports(&self) -> HashMap<u16, Option<u32>>;
    fn spawn_detached(&self, cmd: &SpawnSpec) -> Result<u32, String>;
    fn kill_process_tree(&self, pid: u32) -> Result<(), String>;
    fn ensure_hosts_entry(&self, domain: &str) -> Result<(), String>;
    fn remove_hosts_entry(&self, domain: &str) -> Result<(), String>;
    fn install_root_ca(&self, crt_path: &Path) -> Result<(), String>;
    fn toggle_system_db_service(&self, service: &str, action: &str) -> Result<String, String>;
}
```

### Pemetaan Implementasi Windows vs Linux

| Area | Windows (`windows.rs`) | Linux (`linux.rs`) |
| :--- | :--- | :--- |
| **Detached Spawn** | `CREATE_NO_WINDOW \| CREATE_NEW_PROCESS_GROUP` | `process_group(0)` (`setsid`) + redirect log fd |
| **Kill Tree** | Job Object / `taskkill /F /PID <pid> /T` | `kill(-pgid, SIGTERM)` → grace period → `SIGKILL` |
| **Port Scan** | Win32 TCP Table (`listeners` crate) | `/proc/net/tcp` & `/proc/net/tcp6` (`listeners` crate) |
| **Bind Port 80/443** | UAC elevation helper atau port non-admin | Sekali setup `pkexec setcap cap_net_bind_service=+ep <nginx>` agar Nginx jalan tanpa root |
| **Hosts File** | `C:\Windows\System32\drivers\etc\hosts` | `/etc/hosts` via `pkexec` helper terisolasi |
| **Root CA Trust** | `certutil -user -addstore Root` / Machine store | Distro CA store (`update-ca-certificates`/`update-ca-trust`/`trust anchor`) + NSS DB (`~/.pki/nssdb`) |
| **PHP FastCGI** | `php-cgi.exe -b 127.0.0.1:90xx` + Rust watchdog | `php-cgi -b 127.0.0.1:90xx` / `php-fpm` pool TCP `90xx` |
| **Global PATH** | Registry `HKCU\Environment\Path` + `WM_SETTINGCHANGE` | `runtime/linux/bin/shims/` + blok terkelola di `~/.bashrc`/`~/.zshrc` |
| **Open Folder** | `explorer.exe` / `tauri-plugin-opener` | `xdg-open` / `tauri-plugin-opener` |

---

## 5. Kontrak IPC & Struktur Frontend Modular

### Frontend (`WebDevDock/src/`)
Memecah monolit `Dashboard.tsx` menjadi struktur bersih dan mudah dirawat:
- `src/types/webdevdock.ts` — Kontrak tipe data identik dengan `src-tauri/src/models.rs`.
- `src/lib/bridge.ts` — Adapter tunggal untuk `invoke()` Tauri v2 (dengan fallback mock/preview yang aman saat dijalankan di browser biasa untuk UI dev).
- `src/components/ui/*` — Komponen `shadcn/ui` dari proyek lama.
- `src/components/layout/HeaderBar.tsx` — Header, branding WebDevDock, OS badge, theme switch, view mode, settings trigger.
- `src/components/dashboard/MetricsPanel.tsx` — CPU, RAM, Disk (`BaseDir`), Network, Uptime.
- `src/components/dashboard/ServicesPanel.tsx` — Nginx, MySQL, PostgreSQL, MongoDB, Multi-PHP `7.4`–`8.4`.
- `src/components/dashboard/EcosystemPanel.tsx` — Global PHP CLI, Composer, Node/NPM, PATH & PHP SSL maintenance.
- `src/components/dashboard/ProjectsPanel.tsx` — Search, filter, grid/compact cards untuk 33+ proyek `www/`.
- `src/components/dialogs/*` — Create Project, Fix Project, Delete Confirm, File Editor, Log Viewer, Settings Multi-OS.

### Pengamanan Custom VHost
Untuk vhost dengan konfigurasi kustom multi-upstream seperti `kelas-digital.conf` (4 port upstream: `:6611`, `:6612`, `:6613`, `:6614`), WebDevDock menambahkan header `# @webdevdock-managed` pada vhost yang digenerate standar. Jika user menjalankan *Fix Project* pada vhost tanpa marker tersebut, backend otomatis membuat backup `.conf.bak` dan menampilkan peringatan di UI.
