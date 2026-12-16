#Requires -Version 5.1
<#
.SYNOPSIS
    Builds WebDevDock Linux Bundle Installers (.deb & .AppImage) on Windows using Docker.
#>
$ErrorActionPreference = "Stop"

$AppRoot = Split-Path -Parent $PSScriptRoot
$LocalServerRoot = Split-Path -Parent $AppRoot
$ImageTag = "webdevdock-linux-builder:ubuntu22"
$OutDir = Join-Path $AppRoot "dist-linux"

Write-Host "==========================================================" -ForegroundColor Cyan
Write-Host "  WebDevDock - Linux Bundle Builder via Docker (Ubuntu)   " -ForegroundColor Cyan
Write-Host "==========================================================" -ForegroundColor Cyan

# Ensure Docker daemon is reachable (avoid PS5.1 treating docker stderr warnings as fatal)
$ErrorActionPreference = "Continue"
$null = & docker info 2>&1
if ($LASTEXITCODE -ne 0) {
    throw "Docker daemon tidak aktif. Pastikan Rancher Desktop / Docker Desktop berjalan (engine dockerd/moby)."
}

# Build (or reuse cached) Ubuntu 22.04 Tauri builder image
Write-Host "[1/3] Preparing Docker image ($ImageTag)..." -ForegroundColor Yellow
& docker build -t $ImageTag -f (Join-Path $AppRoot "Dockerfile.linux-builder") $AppRoot
if ($LASTEXITCODE -ne 0) {
    throw "Gagal membangun Docker image $ImageTag."
}

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

# Convert Windows paths to Docker-compatible mount paths
$mountApp = $AppRoot -replace '\\', '/'
$mountLocal = $LocalServerRoot -replace '\\', '/'
$mountOut = $OutDir -replace '\\', '/'

# Inside the container:
# - Copy WebDevDock source excluding Windows node_modules, target, bundle-runtime, dist-linux
# - Link parent nginx/conf and www/phpmyadmin so build-linux-bundle.sh stages them cleanly
# - Normalize LF line endings on shell scripts
# - Build .deb and .AppImage with APPIMAGE_EXTRACT_AND_RUN=1 and copy outputs to /out
$containerScript = @'
set -euo pipefail
mkdir -p /work/Local-Server/WebDevDock
cd /src-app
tar \
  --exclude='./node_modules' \
  --exclude='./dist' \
  --exclude='./dist-linux' \
  --exclude='./src-tauri/target' \
  --exclude='./src-tauri/bundle-runtime' \
  -cf - . | tar -xf - -C /work/Local-Server/WebDevDock

if [ -d /src-local/nginx/conf ]; then
  mkdir -p /work/Local-Server/nginx
  cp -a /src-local/nginx/conf /work/Local-Server/nginx/conf
fi
if [ -d /src-local/www/phpmyadmin ]; then
  mkdir -p /work/Local-Server/www
  cp -a /src-local/www/phpmyadmin /work/Local-Server/www/phpmyadmin
fi

cd /work/Local-Server/WebDevDock
sed -i 's/\r$//' scripts/build-linux-bundle.sh src-tauri/packaging/linux/install-desktop-icon.sh src-tauri/packaging/linux/webdevdock.desktop
chmod +x scripts/build-linux-bundle.sh src-tauri/packaging/linux/install-desktop-icon.sh

export APPIMAGE_EXTRACT_AND_RUN=1
export NO_STRIP=true
bash scripts/build-linux-bundle.sh

mkdir -p /out
rm -f /out/*.deb /out/*.AppImage
cp -v src-tauri/target/release/bundle/deb/*.deb /out/ 2>/dev/null || true
cp -v src-tauri/target/release/bundle/appimage/*.AppImage /out/ 2>/dev/null || true
ls -lh /out
'@

# Strip any CR from inline script before passing to bash
$containerScript = $containerScript -replace "`r`n", "`n"

Write-Host "[2/3] Compiling Linux ELF & packaging .deb + .AppImage inside Docker..." -ForegroundColor Yellow
& docker run --rm `
    -v "${mountApp}:/src-app:ro" `
    -v "${mountLocal}:/src-local:ro" `
    -v "${mountOut}:/out" `
    -v "webdevdock-cargo-registry:/usr/local/cargo/registry" `
    -v "webdevdock-cargo-git:/usr/local/cargo/git" `
    $ImageTag `
    bash -c $containerScript

if ($LASTEXITCODE -ne 0) {
    throw "Build Linux di dalam Docker gagal (exit code $LASTEXITCODE)."
}

Write-Host "[3/3] Syncing generated Linux artifacts..." -ForegroundColor Yellow
$debTarget = Join-Path $AppRoot "src-tauri\target\release\bundle\deb"
$appImageTarget = Join-Path $AppRoot "src-tauri\target\release\bundle\appimage"
New-Item -ItemType Directory -Force -Path $debTarget, $appImageTarget | Out-Null
Get-ChildItem $OutDir -Filter "*.deb" -ErrorAction SilentlyContinue | Copy-Item -Destination $debTarget -Force
Get-ChildItem $OutDir -Filter "*.AppImage" -ErrorAction SilentlyContinue | Copy-Item -Destination $appImageTarget -Force

Write-Host ""
Write-Host "[SUCCESS] Linux Bundle Installers ready:" -ForegroundColor Green
Get-ChildItem $OutDir -File | Select-Object Name, @{Name="SizeMB";Expression={[math]::Round($_.Length/1MB,2)}}, FullName | Format-Table -AutoSize
