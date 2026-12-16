<div align="center">

<img src="docs/assets/cover-banner.png" alt="WebDevDock — Portable Nginx, Multi-PHP & Multi-Runtime Control Panel" width="100%" />

<br />
<br />

# WebDevDock

**Portable Cross-Platform Nginx, Multi-PHP & Multi-Runtime Desktop Control Panel**

*Satu aplikasi desktop native yang ringan, cepat, dan portabel untuk mengelola Nginx, Multi-PHP (`7.4`–`8.4`), Node.js / React / Next.js / Astro / Rust / Go, Database, serta domain HTTPS `.test` di **Windows** dan **Linux**.*

<p>
  <img src="https://img.shields.io/badge/Rust-1.85+-000000?style=for-the-badge&logo=rust&logoColor=white" alt="Rust" />
  <img src="https://img.shields.io/badge/Tauri-v2-24C8DB?style=for-the-badge&logo=tauri&logoColor=white" alt="Tauri v2" />
  <img src="https://img.shields.io/badge/React-19-20232A?style=for-the-badge&logo=react&logoColor=61DAFB" alt="React 19" />
  <img src="https://img.shields.io/badge/TypeScript-5.8-3178C6?style=for-the-badge&logo=typescript&logoColor=white" alt="TypeScript" />
  <img src="https://img.shields.io/badge/Tailwind_CSS-v4-06B6D4?style=for-the-badge&logo=tailwindcss&logoColor=white" alt="Tailwind CSS v4" />
  <img src="https://img.shields.io/badge/Vite-6-646CFF?style=for-the-badge&logo=vite&logoColor=white" alt="Vite 6" />
</p>

<p>
  <img src="https://img.shields.io/badge/Nginx-Reverse_Proxy_%26_SSL-009639?style=flat-square&logo=nginx&logoColor=white" alt="Nginx" />
  <img src="https://img.shields.io/badge/PHP-7.4_%E2%80%93_8.4_FastCGI-777BB4?style=flat-square&logo=php&logoColor=white" alt="Multi-PHP" />
  <img src="https://img.shields.io/badge/Node.js-v25_Portable-339933?style=flat-square&logo=nodedotjs&logoColor=white" alt="Node.js" />
  <img src="https://img.shields.io/badge/Windows-NSIS_Installer-0078D6?style=flat-square&logo=windows&logoColor=white" alt="Windows" />
  <img src="https://img.shields.io/badge/Linux-.deb_%7C_.AppImage-FCC624?style=flat-square&logo=linux&logoColor=black" alt="Linux" />
</p>

[Fitur Utama](#-fitur-utama) • [Tech Stack](#-tech-stack) • [Arsitektur](#-arsitektur) • [Instalasi](#-instalasi-bundle-installer) • [Development](#-quick-start-development) • [Dokumentasi](#-dokumentasi-internal)

</div>

---

## ✨ Fitur Utama

WebDevDock dirancang dengan antarmuka desktop **3 Tab** yang ringkas, responsif (*zero-lag*), dan pas di layar `1440×900` tanpa scrollbar vertikal yang mengganggu.

### Tab 1 — Development
- **1-Klik `Start All` / `Stop All`**: Menyalakan atau menghentikan **Nginx + PHP FastCGI** sekaligus secara cerdas (tersedia juga di **System Tray**).
- **Auto-Start pada Startup**: Otomatis menyalakan Nginx & PHP FastCGI di background thread saat aplikasi dibuka dengan 3 mode PHP:
  - **Smart Auto-Detect** *(Default)* — memindai proyek di folder `www/` + otomatis menyertakan PHP `8.2` untuk phpMyAdmin agar hemat RAM.
  - **Custom Versions** — memilih manual versi PHP (`7.4`–`8.4`) yang selalu aktif.
  - **All Installed** — menyalakan seluruh versi PHP yang terpasang.
- **phpMyAdmin Auto-Login**: Terpaket langsung di dalam bundle installer dan langsung masuk ke dashboard database tanpa halaman login, membaca kredensial dinamis dari konfigurasi WebDevDock.
- **Quick Launch Database Tools & Logs**: Akses 1-klik ke **Navicat**, **MongoDB Compass**, **DBeaver**, serta viewer **Nginx Error / Access Logs**.
- **Development Ecosystem & CLI Tools**: Deteksi real-time **PHP CLI**, **Composer**, **Node.js**, **NPM / Vite**, serta akses **System Environment Variables (Administrator)** untuk mengatur `PATH` sistem Windows.

### Tab 2 — System Metrics
- **Native Rust Telemetry (`sysinfo`)**: Monitoring live **CPU Load**, **RAM**, **Disk Workspace**, **System Uptime**, dan **Network Speed** dengan **Switch ON/OFF** langsung di header kartu.
- **Database Service Controller**: Start / Stop layanan **MySQL**, **PostgreSQL**, dan **MongoDB** lintas OS (Windows SCM / UAC & Linux `systemd` / `pkexec`).
- **Multi-PHP FastCGI Manager (`7.4` – `8.4`)**: Jalankan beberapa versi PHP secara bersamaan di port terpisah (`127.0.0.1:9074`–`9084`) lengkap dengan editor **`php.ini`** bawaan.

### Tab 3 — Projects
- **Manajemen Proyek Cerdas (Paging 8 Data)**: Tampilan **Compact View** (4×2) & **Full View**, pencarian instan, status Git branch (zero-spawn `.git/HEAD` reader), deteksi framework otomatis (*Laravel, CodeIgniter 3/4, WordPress, Slim 4, Next.js, React/Vite, Astro, Vue.js, Rust, Go, Static HTML*), serta pemilihan **Custom Folder `www/`** secara bebas.
- **Multi-Service & Multi-Runtime Process Manager**:
  - Mendukung proyek single-app (**Next.js, React/Vite, Astro, Node.js, Go, Rust**) maupun **monorepo multi-upstream** (menyalakan backend API + seluruh sub-app frontend sesuai `proxy_pass` Nginx vhost dalam 1 klik, serta menunggu hingga port utama benar-benar siap untuk mencegah *502 Bad Gateway*).
  - Mendukung **Cargo Workspace multi-binary** dengan fast-path binary rilis (`target/release/`) & auto-inject PATH toolchain GNU.
- **Safe Delete Proyek**: Menghentikan seluruh proses & port aktif, menghapus vhost `.conf` sebelum folder, membersihkan file `.git` *read-only*, menghapus entri domain dari `hosts` secara presisi, dan melakukan reload Nginx.
- **Konfigurasi Persisten & Editor Bawaan**: Edit file `hosts`, vhost `.conf`, dan `php.ini` langsung di dalam aplikasi dengan validasi `nginx -t` + rollback otomatis. Semua pengaturan & preferensi tersimpan otomatis saat dialog ditutup.

---

## 🧱 Tech Stack

### Core Desktop & Backend
| Teknologi | Peran |
| :--- | :--- |
| ![Rust](https://img.shields.io/badge/Rust-000000?style=flat-square&logo=rust&logoColor=white) | Backend native lintas OS, process supervisor, metrics, port probing paralel |
| ![Tauri](https://img.shields.io/badge/Tauri_v2-24C8DB?style=flat-square&logo=tauri&logoColor=white) | Framework desktop ringan (WebView2 di Windows, WebKit2GTK di Linux), System Tray, Single Instance, Dialog & Opener plugins |
| ![sysinfo](https://img.shields.io/badge/sysinfo-0.33-DEA584?style=flat-square&logo=rust&logoColor=black) | Monitoring CPU, RAM, Disk, Network & manajemen proses native tanpa PowerShell/shell overhead |
| ![Tokio](https://img.shields.io/badge/Tauri_Async_Runtime-24292F?style=flat-square&logo=rust&logoColor=white) | Eksekusi non-blocking (`spawn_blocking`) agar Main UI Thread selalu responsif |

### Frontend UI
| Teknologi | Peran |
| :--- | :--- |
| ![React](https://img.shields.io/badge/React_19-20232A?style=flat-square&logo=react&logoColor=61DAFB) | Komponen dashboard modular dengan `React.memo` & *keep-mounted tabs* |
| ![TypeScript](https://img.shields.io/badge/TypeScript_5.8-3178C6?style=flat-square&logo=typescript&logoColor=white) | Type-safe IPC bridge (`invoke` & event listener) ke backend Rust |
| ![Vite](https://img.shields.io/badge/Vite_6-646CFF?style=flat-square&logo=vite&logoColor=white) | Bundler frontend super cepat untuk development & production build |
| ![Tailwind CSS](https://img.shields.io/badge/Tailwind_CSS_v4-06B6D4?style=flat-square&logo=tailwindcss&logoColor=white) | Styling tema Dark / Light modern dengan CSS variables |
| ![Radix UI](https://img.shields.io/badge/Radix_UI_%2B_shadcn%2Fui-161618?style=flat-square&logo=radixui&logoColor=white) | Dialog, Select (`popper` anti-lag), Switch, ScrollArea |
| ![Lucide](https://img.shields.io/badge/Lucide_Icons_%2B_Sonner-F56565?style=flat-square&logo=lucide&logoColor=white) | Ikon vektor tajam & notifikasi toast bersih |

### Bundled Local Server Stack & Packaging
| Teknologi | Peran |
| :--- | :--- |
| ![Nginx](https://img.shields.io/badge/Nginx-009639?style=flat-square&logo=nginx&logoColor=white) | Web server & HTTPS reverse proxy untuk domain `.test` |
| ![PHP](https://img.shields.io/badge/Multi--PHP_7.4--8.4-777BB4?style=flat-square&logo=php&logoColor=white) | Engine FastCGI (`php-cgi`) port `9074`–`9084` + `cacert.pem` |
| ![Composer](https://img.shields.io/badge/Composer-885630?style=flat-square&logo=composer&logoColor=white) | Dependency manager PHP portabel (`composer.phar`) |
| ![Node.js](https://img.shields.io/badge/Node.js_%2B_NPM-339933?style=flat-square&logo=nodedotjs&logoColor=white) | Runtime JavaScript & build tooling portabel |
| ![phpMyAdmin](https://img.shields.io/badge/phpMyAdmin-6C78AF?style=flat-square&logo=phpmyadmin&logoColor=white) | Manajemen database MySQL terpaket dengan auto-login |
| ![Docker](https://img.shields.io/badge/Docker_%2B_NSIS_%2B_AppImage-2496ED?style=flat-square&logo=docker&logoColor=white) | Packaging installer Windows (`.exe`) & Linux (`.deb` / `.AppImage`) lengkap dengan Desktop Icon Launcher |

---

## 🏗️ Arsitektur

```mermaid
flowchart LR
    UI["React 19 + Tailwind v4<br/>(3 Tabs: Development · Metrics · Projects)"]
    IPC["Tauri v2 Async IPC Bridge<br/>(spawn_blocking + Events)"]
    CORE["Rust Core Engine<br/>nginx · php · stack · runner · projects · metrics · db_service"]
    PLAT["Platform Abstraction<br/>Windows (SCM/UAC/NSIS) · Linux (systemd/pkexec/deb/AppImage)"]
    RT["Portable Runtime Workspace<br/>nginx/ · php74-84/ · bin/ · www/ · ssl-ca/ · config/"]

    UI <--> IPC <--> CORE <--> PLAT <--> RT
```

### Struktur Proyek
```text
WebDevDock/
├── src/                         # Frontend React 19 + TypeScript + Tailwind v4
│   ├── components/
│   │   ├── layout/              # HeaderBar (Nginx controls, Theme, Settings)
│   │   ├── dashboard/           # QuickActionsBar, EcosystemPanel, MetricsPanel, ServicesPanel, ProjectsPanel
│   │   ├── dialogs/             # SettingsDialog, CreateProject, FixProject, FileEditor, LogViewer, DeleteConfirm
│   │   └── ui/                  # shadcn/ui + Radix primitives (optimized)
│   ├── lib/bridge.ts            # Typed Tauri invoke() & event wrapper
│   └── types/webdevdock.ts      # Kontrak tipe SettingsV2, Project, FullSystemStatus
├── src-tauri/                   # Backend Native Rust + Tauri v2
│   ├── src/
│   │   ├── commands/            # Async Tauri commands (non-blocking UI thread)
│   │   ├── config/              # Auto-detect workspace & migrasi settings v1 -> v2
│   │   ├── core/                # nginx, php, stack, runner, projects, metrics, db_service, proc_util
│   │   └── platform/            # Abstraksi Windows & Linux (PlatformOps + parallel port probing)
│   └── packaging/               # NSIS desktop hook (Windows) & .desktop launcher (Linux)
├── scripts/                     # Builder bundle Windows (PS1) & Linux (Bash / Docker)
├── docs/                        # ROLE, PRD, CONCEPT, MIGRATION_PLAN, & assets/
├── Dockerfile.linux-builder     # Container Ubuntu 22.04 untuk build .deb & .AppImage dari Windows
└── .github/workflows/           # CI/CD GitHub Actions multi-OS installer builder
```

---

## 📦 Instalasi (Bundle Installer)

### Windows (`.exe` NSIS Installer)
1. Unduh atau build **`WebDevDock_0.1.0_x64-setup.exe`**.
2. Jalankan installer — otomatis memasang aplikasi secara *per-user* (`%LOCALAPPDATA%\WebDevDock\`), seluruh runtime terpaket (*Nginx, Multi-PHP 7.4–8.4, Composer, Node.js, SSL-CA, phpMyAdmin auto-login*), serta **Desktop Icon Launcher** (`%USERPROFILE%\Desktop\WebDevDock.lnk`).

#### Struktur Folder Hasil Instalasi Windows
```text
%LOCALAPPDATA%\WebDevDock\                  # Lokasi instalasi default (installMode: currentUser)
├── webdevdock.exe                          # Aplikasi desktop native (Rust + Tauri v2)
├── uninstall.exe                           # Uninstaller NSIS (otomatis menghapus shortcut Desktop)
└── bundle-runtime\
    └── windows\                            # Workspace runtime portabel bawaan
        ├── nginx\                          # Nginx + OpenSSL-Win64
        │   ├── nginx.exe
        │   ├── conf\
        │   │   ├── nginx.conf
        │   │   └── sites-enabled\
        │   │       └── phpmyadmin.conf     # VHost portabel (relative root & SSL, PHP 8.2 :9082)
        │   ├── logs\                       # access.log & error.log (dibuat bersih saat runtime)
        │   └── temp\
        ├── php\                            # Multi-PHP FastCGI (127.0.0.1:9074 - 9084)
        │   ├── php74\                      # php.exe, php-cgi.exe, php.ini, ext\
        │   ├── php80\
        │   ├── php81\
        │   ├── php82\                      # Engine utama phpMyAdmin (:9082)
        │   ├── php83\
        │   └── php84\
        ├── bin\                            # Utilitas CLI portabel
        │   ├── composer.phar & composer.bat
        │   ├── cacert.pem                  # Bundle CA sertifikat untuk curl/PHP SSL
        │   └── nodejs\                     # Node.js v25 + npm / npx portabel
        ├── ssl-ca\                         # Template konfigurasi & penyimpanan Root CA lokal
        ├── config\
        │   └── webdevdock-settings.json    # Pengaturan aplikasi, startup, UI & kredensial DB (otomatis dibuat)
        └── www\                            # Direktori proyek bawaan (dapat diarahkan ke folder lain di Settings)
            └── phpmyadmin\                 # phpMyAdmin terpaket dengan config.inc.php auto-login

%USERPROFILE%\Desktop\WebDevDock.lnk        # Shortcut Desktop Launcher (dibuat otomatis oleh NSIS hook)
```

### Linux (`.deb` & `.AppImage`)
- **Ubuntu / Debian (`.deb`)**:
  ```bash
  sudo apt install ./WebDevDock_0.1.0_amd64.deb
  /usr/share/webdevdock/install-desktop-icon.sh   # Opsional: pasang shortcut ke ~/Desktop
  ```
- **Universal Portable (`.AppImage`)**:
  ```bash
  chmod +x WebDevDock_0.1.0_amd64.AppImage
  ./WebDevDock_0.1.0_amd64.AppImage
  ```

### Kompatibilitas Drop-In
WebDevDock otomatis mendeteksi direktori induk `Local-Server/` (atau melalui environment variable `WEBDEV_BASE_DIR`) dan membaca langsung folder `www/`, `nginx/`, `php/`, `ssl-ca/`, serta `bin/` tanpa mengganggu instalasi `webdevwin` lama. Anda juga dapat mengarahkan folder proyek `www/` ke lokasi mana pun melalui **System Settings → Workspace Directory**.

---

## 💻 Quick Start (Development)

### Prasyarat
- **Rust** (`rustc` + `cargo` stable)
- **Node.js 20+** & `npm`
- **Linux saja**: `libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libgtk-3-dev`, `libssl-dev`, `patchelf`
- **Build Linux dari Windows (opsional)**: Docker / Rancher Desktop (`dockerd/moby`)

### Perintah Utama
```bash
# 1. Install dependensi frontend
npm install

# 2. Jalankan aplikasi desktop dalam mode development
npm run tauri dev

# 3. Verifikasi build frontend & unit test Rust
npm run build
cd src-tauri && cargo check && cargo test
```

### Build Bundle Installer
```bash
# Build Windows NSIS Bundle Installer (mempaketkan Nginx, PHP 7.4-8.4, Node, Composer, phpMyAdmin)
npm run bundle:win

# Build Linux Bundle (.deb & .AppImage) di mesin Linux / WSL
npm run bundle:linux

# Build Linux Bundle (.deb & .AppImage) langsung dari Windows menggunakan Docker
npm run bundle:linux:docker
```

### Push Aman ke GitHub
```powershell
# Pratinjau file yang akan di-commit (cek guard file > 50 MB)
.\git-push.ps1 -DryRun

# Verifikasi build lalu commit & push
.\git-push.ps1 -Check -Message "Update WebDevDock"
```

---

## 📚 Dokumentasi Internal

- [Role & Tanggung Jawab Tim](docs/ROLE.md)
- [Product Requirements Document (PRD)](docs/PRD.md)
- [Konsep Arsitektur & Portabilitas Windows/Linux](docs/CONCEPT.md)
- [Roadmap Migrasi](docs/MIGRATION_PLAN.md)
