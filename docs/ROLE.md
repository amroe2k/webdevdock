# WebDevDock — Role & Tanggung Jawab Tim Migrasi

Dokumen ini mendefinisikan pembagian peran (*role*) untuk proyek migrasi **WebDevWin** (`Go + Next.js static export`, Windows-only) menjadi **WebDevDock** (`Rust + Tauri v2`, Portable Windows & Linux) yang berlokasi di root `Local-Server/WebDevDock/`.

Dokumen ini dapat digunakan baik untuk koordinasi tim engineer maupun sebagai definisi persona/delegasi dalam alur kerja multi-agent.

---

## 1. Product & Migration Architect (Lead)

- **Fokus**: Visi produk, kompatibilitas mundur terhadap 33+ proyek existing di `../www/`, serta integritas kontrak antara frontend dan backend.
- **Tanggung Jawab**:
  - Menjaga paritas fitur 100% dari `webdevwin` (`main.go` & `internal/*`) menuju `WebDevDock`.
  - Memastikan format `.env_origin`, `ssl-ca/WebDevRootCA.*`, dan `nginx/conf/sites-enabled/*.conf` tetap kompatibel tanpa merusak proyek yang sudah berjalan.
  - Menetapkan skema kontrak IPC Tauri (Rust `models.rs` ↔ TypeScript `src/types/webdevdock.ts`) dan skema `settings.json` v2 (multi-OS).
  - Menetapkan *Definition of Done* (DoD) di setiap fase migrasi.
- **Deliverable**: `docs/PRD.md`, `docs/CONCEPT.md`, `docs/MIGRATION_PLAN.md`, review kontrak IPC.

---

## 2. Rust Core & Cross-Platform Systems Engineer

- **Fokus**: Core engine lintas platform di `src-tauri/src/core/` dan OS Abstraction Layer di `src-tauri/src/platform/`.
- **Tanggung Jawab**:
  - Merancang trait `PlatformOps` dengan implementasi terpisah untuk Windows (`#[cfg(target_os = "windows")]`) dan Linux (`#[cfg(target_os = "linux")]`).
  - Mengganti seluruh ketergantungan Win32/PowerShell/Batch/OpenSSL CLI dengan implementasi Rust native:
    - **Process Supervisor**: Spawn detached/hidden, process tree kill (Job Object / PGID), auto-respawn watchdog untuk `php-cgi`.
    - **Port & PID Scanner**: Pembacaan TCP listening port native tanpa spawn `netstat.exe`.
    - **Pure-Rust SSL (`rcgen`)**: Generasi Root CA & leaf certificate `.test` + SSL Guard auto-heal & orphan quarantine.
    - **System Metrics (`sysinfo`)**: CPU, RAM, Disk sesuai partisi `BaseDir` (tidak hardcoded `C:\`), Network throughput, Uptime.
    - **Portable Path Relocator (`PathGuard`)**: Deteksi otomatis perubahan `BaseDir` / OS dan patching aman `sites-enabled/*.conf` & `php.ini`.
    - **Database Engine**: Test koneksi, auto-create `db_<nama>`, kontrol service DB lintas OS.
    - **Project Manager**: Deteksi framework, baca `.git/HEAD` langsung, scaffolding multi-runtime (PHP, Node, React/Vite, Astro, Go, Rust, Static).
- **Deliverable**: Crate modul Rust teruji dengan unit test (`cargo test`).

---

## 3. Tauri v2 Desktop & Security Engineer

- **Fokus**: Shell desktop native **Tauri v2**, keamanan *least privilege*, dan pengalaman pengguna desktop.
- **Tanggung Jawab**:
  - Konfigurasi `tauri.conf.json`, `capabilities/default.json`, ikon aplikasi lintas OS.
  - Implementasi **System Tray** (Show/Hide Dashboard, quick action Nginx/PHP, Quit & Clean Shutdown), **Single-Instance Lock**, dan **Native Dialogs**.
  - Merancang mekanisme elevasi on-demand:
    - **Windows**: Elevasi UAC hanya untuk aksi yang butuh hak Admin (edit `hosts`, trust Machine CA, kontrol service sistem).
    - **Linux**: Aplikasi GUI wajib berjalan non-root (syarat keamanan WebKitGTK); aksi privileged menggunakan `pkexec` (Polkit) dan setup `setcap cap_net_bind_service=+ep` sekali klik pada binary Nginx.
  - Memastikan zero *self-cutoff* (kontrol panel berkomunikasi via IPC Tauri, tidak bergantung pada Nginx).
- **Deliverable**: `src-tauri/tauri.conf.json`, `src-tauri/capabilities/`, `src-tauri/src/lib.rs`, alur elevasi aman.

---

## 4. Frontend UI/UX Engineer (React 19 + TypeScript)

- **Fokus**: Migrasi UI modern dari `webdevwin/components/Dashboard.tsx` (monolit 2.775 baris) ke arsitektur modular **Vite + React 19 + Tailwind CSS v4 + shadcn/ui**.
- **Tanggung Jawab**:
  - Memecah UI menjadi komponen modular (`HeaderBar`, `MetricsPanel`, `ServicesPanel`, `EcosystemPanel`, `ProjectsPanel`, `Dialogs`).
  - Membangun layer komunikasi `src/lib/bridge.ts` yang menggantikan seluruh `fetch('/api/...')` dengan Tauri `invoke()` dan real-time event listener (`listen()`).
  - Menjaga pengalaman visual Dark/Light mode, toast error dengan tombol copy, compact/grid view, serta label/aksi yang OS-aware (Windows vs Linux).
- **Deliverable**: Frontend ringan di `WebDevDock/src/` dengan type-safety penuh (`tsc --noEmit` & `vite build` bersih).

---

## 5. Portable Runtime & Packaging Engineer (Windows & Linux)

- **Fokus**: Portabilitas penuh folder `Local-Server` di Windows 10/11 dan Linux (Ubuntu/Debian, Fedora, Arch).
- **Tanggung Jawab**:
  - Merancang tata letak direktori `runtime/windows/` dan `runtime/linux/` yang berdampingan dengan fallback otomatis ke struktur legacy (`nginx/`, `php/`, `bin/`).
  - Menyiapkan strategi bundling binary runtime Linux (Nginx portable/system & Multi-PHP `static-php-cli` / system `php-fpm`).
  - Menyusun pipeline build rilis portabel: `webdevdock.exe` (Windows x64 portable) dan `WebDevDock.AppImage` / `.tar.gz` (Linux x64 portable).
- **Deliverable**: Skrip build & packaging lintas OS, panduan portable deployment.

---

## 6. QA & Cross-Platform Verification Engineer

- **Fokus**: Reliabilitas, kompatibilitas mundur, dan validasi lintas sistem operasi.
- **Tanggung Jawab**:
  - Menyusun dan menjalankan unit test Rust (`cargo test`) & build check frontend.
  - Menguji kompatibilitas 33+ proyek aktual di `www/` (Laravel, CodeIgniter 3/4, Slim4, PHP Native 7.4–8.4, Node/Next.js, React/Vite, Rust, Multi-service monorepo seperti `kelas-digital`, Static).
  - Menguji skenario relokasi folder (pindah drive `D:` → `E:` dan pindah OS Windows ↔ Linux).
  - Menguji trust SSL di Chrome, Edge, dan Firefox serta benchmark startup & konsumsi RAM.
- **Deliverable**: Laporan verifikasi per fase & matriks QA Windows/Linux.
