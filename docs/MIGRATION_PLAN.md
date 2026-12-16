# WebDevDock — Roadmap & Rencana Eksekusi Migrasi

Rencana migrasi bertahap dari `webdevwin` (Go + Next.js, Windows-only) ke **WebDevDock** (Rust + Tauri v2, Portable Windows & Linux) tanpa mengganggu server dan 33+ proyek yang sedang berjalan di `d:\Local-Server\www\`.

---

## Fase 0: Audit, Role, PRD & Konsep *(Selesai)*
- [x] Audit penuh struktur `Local-Server/`, backend Go `webdevwin/internal/*`, frontend `Dashboard.tsx`, `nginx/conf/`, `php/`, `ssl-ca/`, dan 33 proyek `www/`.
- [x] Penetapan nama proyek **WebDevDock** dan root folder `Local-Server/WebDevDock/`.
- [x] Penyimpanan dokumen `docs/ROLE.md`, `docs/PRD.md`, `docs/CONCEPT.md`, `docs/MIGRATION_PLAN.md`.

---

## Fase 1: Scaffolding Tauri v2, UI Shell Modular & Read-Only IPC *(Selesai)*
- [x] Inisialisasi frontend **Vite + React 19 + TypeScript + Tailwind CSS v4** di `WebDevDock/`.
- [x] Port komponen `shadcn/ui` & styling dari `webdevwin/` ke `WebDevDock/src/`.
- [x] Pecah monolit `Dashboard.tsx` menjadi komponen modular (`HeaderBar`, `MetricsPanel`, `ServicesPanel`, `EcosystemPanel`, `ProjectsPanel`, `SettingsDialog`) terhubung ke `src/lib/bridge.ts`.
- [x] Inisialisasi backend **Rust + Tauri v2** (`WebDevDock/src-tauri/`) dengan:
  - `tauri.conf.json`, `capabilities/default.json`, ikon aplikasi valid.
  - **System Tray** & **Single-Instance** plugin.
  - `config/mod.rs` — Portable `BaseDir` & drop-in resolver (`runtime/<os>/` + fallback legacy) + auto-migrasi baca `settings.json` v1 → v2.
  - `platform/mod.rs`, `windows.rs`, `linux.rs` — Abstraksi `PlatformOps`.
  - IPC read-only aktif: `get_workspace_info`, `get_system_status` (`sysinfo` nyata + deteksi port TCP), `list_projects` (scan nyata `www/` + `.env_origin` + baca `.git/HEAD`), `get_settings`, `save_settings`, `open_folder`, `open_url`.
- [x] Verifikasi `npm run build`, `cargo check`, `cargo test`, dan `cargo build` hijau 100% (0 error, 0 warning).

---

## Fase 2: Service Control (Nginx & Multi-PHP Watchdog)
- [ ] Implementasi `core/nginx.rs`: Start, Stop, Reload, Restart, `nginx -t` validator, atomic rollback saat edit `.conf`, pembacaan & streaming `access.log`/`error.log`.
- [ ] Implementasi `core/php.rs`: Start/Stop PHP `7.4`–`8.4` (`127.0.0.1:9074..9084`), auto-start sesuai proyek aktif, **async watchdog** auto-respawn `php-cgi`, serta dukungan `php-fpm` Linux.
- [ ] Integrasi quick action Nginx & PHP pada System Tray menu.

---

## Fase 3: Native Process Supervisor & Live Log Streaming
- [ ] Implementasi `core/runner.rs`: Deteksi entry point Node/Next/Astro/Vite/Go/Rust + monorepo sub-app (`apps/`, `frontend/`, `web/`, `client/`).
- [ ] Process group isolation (Windows Job Object / Linux PGID) + penyimpanan state di `runtime/state/pids/`.
- [ ] Live tailing log via `notify` + Tauri Event streaming ke `LogViewerDialog`.

---

## Fase 4: Pure-Rust SSL (`rcgen`), Hosts & Project CRUD
- [ ] Implementasi `core/ssl.rs`: Generasi Root CA & leaf certificate `.test` murni dengan `rcgen` (zero `openssl` CLI).
- [ ] Port **SSL Guard** (backup `ssl-ca/sites/`, auto-heal saat startup, karantina orphan ke `sites-disabled/`).
- [ ] Root CA Installer lintas OS (Windows Cert Store & Linux distro CA store + NSS DB).
- [ ] Hosts file manager + elevasi on-demand (UAC Windows / `pkexec` Linux + `setcap` onboarding untuk Nginx).
- [ ] Project Create (+ scaffolding PHP/Node/React/Astro/Go/Rust/Static), Fix/Standardize (dengan proteksi custom vhost), dan Safe Delete.

---

## Fase 5: Database, Ecosystem CLI & Portable Path Relocator
- [ ] Implementasi `core/db.rs`: Service toggle (Windows SCM / Linux `systemd`), test koneksi, auto-create `db_<nama>` untuk MySQL, PostgreSQL, MongoDB.
- [ ] Implementasi `core/ecosystem.rs`: Setup Composer, Node (`fnm`/`nvm`), PHP SSL Fixer (`cacert.pem` download + patch `php.ini` murni Rust), PATH/Shim manager lintas OS.
- [ ] Implementasi `core/relocator.rs` (`PathGuard`): Relokasi otomatis path vhost & `php.ini` saat pindah drive atau OS Windows ↔ Linux.
- [ ] Migrasi otomatis `settings.json` v1 → v2 (profil `windows` & `linux`).

---

## Fase 6: Portable Packaging, Runtime Linux & QA Lintas OS
- [ ] Build rilis portabel Windows (`webdevdock.exe`) dan Linux (`WebDevDock.AppImage` + `.tar.gz`).
- [ ] Integrasi paket runtime portable Linux (`runtime/linux/nginx`, `runtime/linux/php` via `static-php-cli` atau auto-detect system).
- [ ] CLI headless flags (`--heal-ssl`, `--start-all`, `--stop-all`, `--relocate`).
- [ ] Uji menyeluruh pada 33+ proyek `www/` di Windows 10/11 & Linux (Ubuntu/Fedora/Arch) termasuk uji pindah lokasi folder.
