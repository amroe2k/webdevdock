[CmdletBinding()]
param(
    [string]$Message,
    [string]$Remote = 'origin',
    [string]$Branch = '',
    [switch]$Check,
    [switch]$DryRun
)

$ErrorActionPreference = 'Continue'
Set-Location $PSScriptRoot

$MaxFileSizeMB = 50

Write-Host '========================================' -ForegroundColor Cyan
Write-Host '  Git Push Script (WebDevDock)          ' -ForegroundColor Cyan
Write-Host '========================================' -ForegroundColor Cyan
Write-Host ''

# Verify Git repository
& git rev-parse --is-inside-work-tree 2>$null | Out-Null
if ($LASTEXITCODE -ne 0) {
    Write-Host '[ERROR] Folder ini bukan repository Git.' -ForegroundColor Red
    exit 1
}

# Detect active branch if not specified
if ([string]::IsNullOrWhiteSpace($Branch)) {
    $Branch = (& git rev-parse --abbrev-ref HEAD 2>$null).Trim()
    if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace($Branch) -or $Branch -eq 'HEAD') {
        $Branch = 'main'
    }
}

$remoteUrl = (& git remote get-url $Remote 2>$null)
if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace($remoteUrl)) {
    Write-Host "[ERROR] Remote '$Remote' belum dikonfigurasi." -ForegroundColor Red
    exit 1
}

Write-Host "Repository : $PSScriptRoot" -ForegroundColor DarkGray
Write-Host "Target     : $Remote ($remoteUrl) -> branch '$Branch'" -ForegroundColor DarkGray
Write-Host ''

# Optional pre-push build verification
if ($Check) {
    Write-Host '[Check] Menjalankan verifikasi build (npm run build & cargo check)...' -ForegroundColor Yellow
    & npm run build
    if ($LASTEXITCODE -ne 0) {
        Write-Host '[ERROR] npm run build gagal! Push dibatalkan.' -ForegroundColor Red
        exit 1
    }
    Push-Location (Join-Path $PSScriptRoot 'src-tauri')
    try {
        & cargo check
        if ($LASTEXITCODE -ne 0) {
            Write-Host '[ERROR] cargo check gagal! Push dibatalkan.' -ForegroundColor Red
            exit 1
        }
    } finally {
        Pop-Location
    }
    Write-Host '[OK] Verifikasi build lulus.' -ForegroundColor Green
    Write-Host ''
}

Write-Host '[1/4] Mengecek status perubahan...' -ForegroundColor Yellow
& git status -sb
if ($LASTEXITCODE -ne 0) {
    Write-Host '[ERROR] Gagal membaca git status.' -ForegroundColor Red
    exit 1
}
Write-Host ''

$dirty = & git status --porcelain
$hasChanges = -not [string]::IsNullOrWhiteSpace(($dirty -join ''))

if ($hasChanges) {
    Write-Host '[2/4] Menambahkan perubahan & memeriksa batas ukuran file...' -ForegroundColor Yellow
    & git add -A
    if ($LASTEXITCODE -ne 0) {
        Write-Host '[ERROR] git add gagal.' -ForegroundColor Red
        exit 1
    }

    # Guard against accidentally committing large binaries (> 50 MB) that GitHub rejects
    $stagedFiles = & git diff --cached --name-only --diff-filter=AM
    $oversized = @()
    foreach ($rel in $stagedFiles) {
        if ([string]::IsNullOrWhiteSpace($rel)) { continue }
        $fullPath = Join-Path $PSScriptRoot $rel
        if (Test-Path -LiteralPath $fullPath -PathType Leaf) {
            $sizeMB = [math]::Round(((Get-Item -LiteralPath $fullPath).Length / 1MB), 2)
            if ($sizeMB -gt $MaxFileSizeMB) {
                $oversized += "$rel ($sizeMB MB)"
            }
        }
    }

    if ($oversized.Count -gt 0) {
        Write-Host "[ERROR] Ditemukan file melebihi batas $MaxFileSizeMB MB (berisiko ditolak GitHub):" -ForegroundColor Red
        foreach ($item in $oversized) {
            Write-Host "  - $item" -ForegroundColor Red
        }
        Write-Host 'Membatalkan staging (git reset)... Tambahkan file/folder tersebut ke .gitignore.' -ForegroundColor Yellow
        & git reset | Out-Null
        exit 1
    }

    if ($DryRun) {
        Write-Host '[DRY-RUN] Daftar file yang akan di-commit:' -ForegroundColor Cyan
        & git diff --cached --stat
        & git reset | Out-Null
        Write-Host ''
        Write-Host '[DRY-RUN] Selesai tanpa commit/push.' -ForegroundColor Green
        exit 0
    }

    Write-Host '[3/4] Melakukan commit...' -ForegroundColor Yellow
    if ([string]::IsNullOrWhiteSpace($Message)) {
        $Message = Read-Host 'Masukkan pesan commit (kosong = Update WebDevDock)'
    }
    if ([string]::IsNullOrWhiteSpace($Message)) {
        $Message = 'Update WebDevDock'
    }

    & git commit -m $Message
    if ($LASTEXITCODE -ne 0) {
        Write-Host '[ERROR] git commit gagal.' -ForegroundColor Red
        exit 1
    }
    Write-Host ''
} else {
    Write-Host '[2/4] Tidak ada perubahan baru di working tree.' -ForegroundColor DarkYellow
    if ($DryRun) {
        Write-Host '[DRY-RUN] Selesai tanpa commit/push.' -ForegroundColor Green
        exit 0
    }
    Write-Host '[3/4] Melewati commit, mengecek commit lokal yang belum di-push...' -ForegroundColor DarkYellow
    Write-Host ''
}

Write-Host "[4/4] Push ke $Remote/$Branch..." -ForegroundColor Yellow
& git push -u $Remote $Branch
if ($LASTEXITCODE -ne 0) {
    Write-Host "[ERROR] git push ke $Remote/$Branch gagal (exit code $LASTEXITCODE)." -ForegroundColor Red
    exit 1
}

Write-Host ''
Write-Host "[OK] Berhasil push WebDevDock ke $Remote/$Branch!" -ForegroundColor Green
