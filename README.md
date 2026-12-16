# WebDevDock

**WebDevDock** adalah control panel server pengembangan lokal portabel lintas platform (**Windows & Linux**) berbasis **Rust + Tauri v2 + React 19**. Aplikasi ini merupakan evolusi dari `WebDevWin` untuk mengelola ekosistem Nginx, Multi-PHP (`7.4`–`8.4`), multi-runtime apps (Node.js, Next.js, React/Vite, Astro, Go, Rust, Static), Database (MySQL, PostgreSQL, MongoDB), serta Auto-SSL `.test` dari satu folder portabel `Local-Server/`.

## Dokumentasi Migrasi

- [Role & Tanggung Jawab](docs/ROLE.md)
- [Product Requirements Document (PRD)](docs/PRD.md)
- [Konsep Arsitektur & Portabilitas](docs/CONCEPT.md)
- [Roadmap Migrasi](docs/MIGRATION_PLAN.md)

## Quick Start (Development)

### Prasyarat
- **Rust** (`rustc` + `cargo`)
- **Node.js 20+** & `npm`
- **Linux saja**: `libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev`, `patchelf`

### Menjalankan Mode Development
```bash
npm install
npm run tauri dev
```

### Build Frontend & Verifikasi Rust
```bash
npm run build
cd src-tauri && cargo check && cargo test
```

## Kompatibilitas Drop-In
WebDevDock otomatis mendeteksi direktori induk `Local-Server/` (atau via env `WEBDEV_BASE_DIR`) dan membaca langsung folder `www/`, `nginx/`, `php/`, `ssl-ca/`, dan `bin/` tanpa mengganggu instalasi `webdevwin` yang sudah ada.
# webdevdock
