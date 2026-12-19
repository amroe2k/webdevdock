[CmdletBinding()]
param(
    [string]$ShortcutName = 'WebDevDock',
    [switch]$Build,
    [switch]$RunAsAdmin
)

$ErrorActionPreference = 'Stop'

$appRoot = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$exePath = Join-Path $appRoot 'src-tauri\target\release\webdevdock.exe'
$iconPath = Join-Path $appRoot 'src-tauri\icons\icon.ico'

Write-Host '========================================================' -ForegroundColor Cyan
Write-Host '  WebDevDock — Desktop Shortcut Builder (.lnk)          ' -ForegroundColor Cyan
Write-Host '========================================================' -ForegroundColor Cyan

if ($Build -or -not (Test-Path $exePath)) {
    if (-not (Test-Path $exePath)) {
        Write-Host '[INFO] webdevdock.exe belum ditemukan. Memulai build release...' -ForegroundColor Yellow
    } else {
        Write-Host '[INFO] -Build diaktifkan. Membangun ulang webdevdock.exe (release)...' -ForegroundColor Yellow
    }

    Push-Location $appRoot
    try {
        npx tauri build --no-bundle
        if ($LASTEXITCODE -ne 0) {
            throw "Tauri release build gagal (exit code $LASTEXITCODE)."
        }
    } finally {
        Pop-Location
    }
}

if (-not (Test-Path $exePath)) {
    throw "File executable tidak ditemukan di: $exePath"
}

$desktopDir = [Environment]::GetFolderPath('Desktop')
if ([string]::IsNullOrWhiteSpace($desktopDir) -or -not (Test-Path $desktopDir)) {
    throw "Folder Desktop tidak ditemukan: $desktopDir"
}

$shortcutPath = Join-Path $desktopDir "$ShortcutName.lnk"
$workingDir = Split-Path -Path $exePath -Parent
$iconLocation = if (Test-Path $iconPath) { "$iconPath,0" } else { "$exePath,0" }

$wshShell = New-Object -ComObject WScript.Shell
$shortcut = $wshShell.CreateShortcut($shortcutPath)
$shortcut.TargetPath = $exePath
$shortcut.WorkingDirectory = $workingDir
$shortcut.IconLocation = $iconLocation
$shortcut.Description = 'WebDevDock — Local Nginx & Multi-PHP Control Panel'
$shortcut.WindowStyle = 1
$shortcut.Save()

if ($RunAsAdmin) {
    $bytes = [System.IO.File]::ReadAllBytes($shortcutPath)
    $bytes[0x15] = $bytes[0x15] -bor 0x20
    [System.IO.File]::WriteAllBytes($shortcutPath, $bytes)
}

Write-Host ''
Write-Host '[SUCCESS] Shortcut Desktop berhasil dibuat!' -ForegroundColor Green
Write-Host "  Shortcut    : $shortcutPath"
Write-Host "  Target .exe : $exePath"
Write-Host "  Working Dir : $workingDir"
Write-Host "  Icon        : $iconLocation"
Write-Host "  RunAsAdmin  : $($RunAsAdmin.IsPresent)"
