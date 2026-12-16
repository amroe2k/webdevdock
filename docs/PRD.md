# WebDevDock — Product Requirements Document (PRD)

| Atribut | Nilai |
| :--- | :--- |
| **Nama Produk** | **WebDevDock** |
| **App Identifier** | `com.antigravity.webdevdock` |
| **Binary / CLI** | `webdevdock` (`webdevdock.exe` / `WebDevDock.AppImage`) |
| **Root Proyek Migrasi** | `Local-Server/WebDevDock/` |
| **Platform Target** | Windows 10/11 (x64) & Linux (x64 — Ubuntu/Debian, Fedora, Arch) |
| **Stack Utama** | Rust + Tauri v2 + React 19 + TypeScript + Vite + Tailwind CSS v4 + shadcn/ui |
| **Status** | Fase 1 (Scaffolding & UI Shell) |

---

## 1. Latar Belakang & Tujuan

### 1.1 Masalah pada Arsitektur Sebelumnya (`webdevwin`)
1. **Windows-Only Lock-In**: Backend Go lama bergantung penuh pada Win32 DLL (`kernel32.dll`, `iphlpapi.dll`), PowerShell Registry, `taskkill.exe`, `netstat.exe`, `wmic.exe`, `sc.exe`, `certutil.exe`, `schtasks.exe`, dan skrip `.bat`/`.ps1`.
2. **Self-Cutoff saat Kontrol Nginx**: Karena dashboard diakses via browser pada `https://webdevwin.test` (reverse proxy Nginx), menghentikan atau me-restart Nginx memutus koneksi panel itu sendiri.
3. **Path Hardcoded di VHost**: Konfigurasi Nginx di `nginx/conf/sites-enabled/*.conf` menyimpan path absolut seperti `D:\Local-Server/www/...`, sehingga memindahkan folder ke drive lain atau membukanya di Linux langsung membuat Nginx gagal start.
4. **Ketergantungan External Binary untuk SSL & Metrics**: Generasi SSL membutuhkan binary `openssl.exe`, dan pembacaan disk hardcoded ke drive `C:\`.

### 1.2 Tujuan Produk
Membangun **WebDevDock**, control panel desktop native portabel berbasis **Rust + Tauri v2** yang:
- Berjalan secara **portabel di Windows dan Linux** dari satu direktori `Local-Server` yang sama (mendukung skenario dual-boot maupun SSD/USB portable).
- Menghilangkan ketergantungan pada browser & Nginx untuk mengakses control panel (*zero self-cutoff*).
- Menjaga **kompatibilitas mundur 100%** dengan seluruh 33+ proyek existing di `www/`, file `.env_origin`, sertifikat `ssl-ca/`, dan vhost Nginx.

---

## 2. Target Pengguna & Skenario Utama

1. **Full-Stack Web Developer (Windows / Linux)**: Mengelola proyek multi-bahasa (PHP 7.4–8.4, Laravel, CodeIgniter, WordPress, Node.js, Next.js, React/Vite, Astro, Go, Rust, Static) dengan domain lokal `https://<proyek>.test`.
2. **Portable / Dual-Boot Developer**: Membawa satu folder `Local-Server` antar mesin atau antar partisi Windows dan Linux, membuka `WebDevDock`, dan seluruh vhost, SSL, serta layanan langsung menyesuaikan path secara otomatis.

---

## 3. Functional Requirements (FR)

### FR-01: Native Desktop App & System Tray (P0)
- Berjalan sebagai aplikasi desktop native Tauri v2 menggunakan WebView OS (WebView2 di Windows, WebKitGTK di Linux).
- Komunikasi UI ↔ Backend menggunakan Tauri IPC (`invoke` & `event`), independen dari status Nginx.
- Dilengkapi **System Tray** (tampilkan/sembunyikan window, status cepat, quit bersih) dan **Single-Instance Lock** agar tidak muncul instance ganda.

### FR-02: Portable Workspace Discovery & Auto-Relocator (P0)
- Deteksi otomatis `BaseDir` (`Local-Server/`) berdasarkan lokasi executable, environment variable `WEBDEV_BASE_DIR`, atau folder induk `WebDevDock/`.
- Mendukung mode **Drop-In Compatibility**: mencari binary di `runtime/<os>/` terlebih dahulu lalu fallback otomatis ke folder existing (`nginx/`, `php/`, `bin/`, `.pm2/`, `webdevwin/settings.json`).
- **Path Guard (Auto-Relocator)**: Mendeteksi perubahan `BaseDir` atau pergantian OS saat startup, lalu memperbarui prefix path pada `sites-enabled/*.conf` dan `php/*/php.ini` secara atomic dengan backup dan validasi `nginx -t`.

### FR-03: Nginx Lifecycle & VHost Manager (P0)
- Kontrol `start`, `stop`, `reload`, `restart` Nginx.
- Wajib menjalankan validasi `nginx -t` sebelum `reload`/`restart` dan melakukan **atomic rollback** jika edit `.conf` tidak valid.
- Viewer real-time untuk `access.log` dan `error.log`.

### FR-04: Multi-PHP FastCGI Manager (P0)
- Mendukung PHP `7.4`, `8.0`, `8.1`, `8.2`, `8.3`, `8.4` pada port konsisten `9074`–`9084` (`127.0.0.1:90xx`) di Windows (`php-cgi.exe`) maupun Linux (`php-cgi` / `php-fpm`).
- Auto-start versi PHP yang digunakan proyek di `www/` dan **async watchdog** untuk auto-respawn bila `php-cgi` berhenti mendadak.
- Deteksi mismatch versi PHP antara `.env_origin` dan `fastcgi_pass` pada vhost, editor `php.ini`, dan pengatur PHP CLI global.

### FR-05: Multi-Runtime Project Manager (P0)
- Memindai `www/` secara paralel dengan deteksi otomatis:
  - Framework & sub-framework: Laravel, CodeIgniter 3/4, WordPress, Slim, PHP Native, Next.js, Astro, NestJS, React (Vite), Vue.js, Node.js, Go, Rust, Static HTML.
  - Git branch (membaca `.git/HEAD` langsung tanpa spawn proses `git`).
  - Status aktif proses runtime, ukuran folder, waktu pembuatan, dan status SSL/vhost.
- **Create Project & Scaffolding**: PHP, Node, React (Vite), Astro, Go, Rust, Static lengkap dengan landing page, `favicon.svg`, `.env_origin`, SSL, hosts, dan Nginx vhost.
- **Fix / Standardize Project**: Sinkronisasi ulang `.env_origin`, SSL, hosts, dan vhost dengan proteksi terhadap custom multi-upstream vhost (seperti `kelas-digital.conf`).
- **Safe Delete Project**: Menghentikan proses yang mengunci folder/port proyek, menghapus vhost & entri hosts, lalu menghapus folder proyek (tanpa menghapus database).

### FR-06: Native Background Process Supervisor (P0)
- Mengelola start/stop/restart proyek reverse-proxy (Node/Next/Astro/Vite/Go/Rust termasuk deteksi sub-app monorepo `apps/`, `frontend/`, `web/`, `client/`).
- Isolasi process group (Windows Job Object / Linux PGID) agar penghentian proses membersihkan seluruh child process.
- Penyimpanan state PID di `runtime/state/pids/` (kompatibel baca `.pm2/pids/`) serta streaming `stdout`/`stderr` log ke UI.

### FR-07: Pure-Rust SSL & SSL Guard (P0)
- Generasi Root CA (`WebDevRootCA.crt`/`.key`) dan sertifikat leaf per-proyek (`.test`, wildcard, SAN `localhost`/`127.0.0.1`) murni di Rust menggunakan `rcgen` (**tanpa binary `openssl`**).
- **SSL Guard**: Mem-backup sertifikat valid ke `ssl-ca/sites/`, memulihkan atau meregenerasi sertifikat yang hilang saat startup, serta mengkarantina vhost orphan ke `sites-disabled/`.
- Instalasi Root CA ke trust store OS: Windows Certificate Store (`ROOT`) dan Linux system CA store (`update-ca-certificates` / `update-ca-trust` / `trust anchor`) + NSS DB untuk Chrome/Firefox.

### FR-08: Hosts File Manager (P0)
- Menambah dan menghapus entri `127.0.0.1 <proyek>.test` di `C:\Windows\System32\drivers\etc\hosts` (Windows) dan `/etc/hosts` (Linux) secara aman dengan elevasi on-demand.

### FR-09: Database Integration (P1)
- Monitor status aktif (port `3306`, `5432`, `27017` + deteksi SQLite) dan kontrol service MySQL/MariaDB, PostgreSQL, MongoDB (Windows SCM / Linux `systemd` atau portable daemon).
- Test koneksi dan auto-create database `db_<nama_proyek>` lintas OS.
- Quick-launch GUI tools (Navicat, DBeaver, MongoDB Compass, phpMyAdmin).

### FR-10: Real-Time System Metrics (P1)
- Menggunakan `sysinfo` untuk CPU %, RAM (Used/Total/%), Disk pada partisi `BaseDir`, Network Send/Recv speed, Uptime, dan OS info.
- Mendukung toggle `disable_metrics` di pengaturan untuk mode hemat daya.

### FR-11: Ecosystem & Portable CLI Manager (P1)
- Instalasi & pengelolaan Composer (`composer.phar`), Node version manager (`fnm`/`nvm`), serta PHP SSL Fixer (`cacert.pem` download & patch `php.ini` murni di Rust).
- Manajemen PATH lintas OS: Registry + backup di Windows; folder shim `runtime/linux/bin/shims/` + blok shell profile terkelola + backup di Linux.

### FR-12: Multi-OS Settings & File Editor (P1)
- `settings.json` skema v2 menyimpan profil `windows` dan `linux` dalam satu file agar aman dipakai bergantian pada mesin dual-boot, dengan auto-migrasi dari `webdevwin/settings.json` v1.
- Editor file bawaan untuk VHost `.conf`, `hosts`, dan `php.ini` + launcher file manager native (`explorer` / `xdg-open`).

### FR-13: CLI Headless Flags (P2)
- Binary tunggal mendukung flag headless: `--heal-ssl`, `--start-all`, `--stop-all`, `--relocate` untuk otomasi skrip tanpa membuka GUI.

---

## 4. Non-Functional Requirements (NFR)

| Kategori | Target |
| :--- | :--- |
| **Startup GUI** | < 1.5 detik (cold start) |
| **Idle Memory** | < 60 MB RAM (menggunakan WebView native OS) |
| **Ukuran Binary App** | < 20 MB (Windows `.exe` / Linux `.AppImage`) |
| **Kecepatan Scan Proyek** | < 150 ms untuk 33+ proyek di `www/` |
| **Zero External Core Deps** | Tidak memerlukan Go, Node.js, PowerShell, WMIC, atau OpenSSL CLI saat runtime |
| **Keamanan Linux** | GUI berjalan non-root; aksi privileged terisolasi via `pkexec` / `setcap` |
| **Kompatibilitas Mundur** | 100% aman terhadap 33+ proyek existing di `www/` dan `ssl-ca/` |
