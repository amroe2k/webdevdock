[CmdletBinding()]
param(
    [switch]$SkipNodeJs,
    [switch]$SkipBuild
)

$ErrorActionPreference = 'Stop'

$appRoot = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$localServerRoot = [System.IO.Path]::GetFullPath((Join-Path $appRoot '..'))
$stageDir = Join-Path $appRoot 'src-tauri\bundle-runtime\windows'

Write-Host '========================================================' -ForegroundColor Cyan
Write-Host '  WebDevDock — Windows Bundle Installer Builder (NSIS)  ' -ForegroundColor Cyan
Write-Host '========================================================' -ForegroundColor Cyan
Write-Host "App Root        : $appRoot"
Write-Host "Local-Server    : $localServerRoot"
Write-Host "Stage Directory : $stageDir"

# 1. Clean & prepare staging folder
if (Test-Path $stageDir) {
    Remove-Item -Path $stageDir -Recurse -Force
}
New-Item -ItemType Directory -Force -Path `
    (Join-Path $stageDir 'nginx\conf\sites-enabled'), `
    (Join-Path $stageDir 'nginx\logs'), `
    (Join-Path $stageDir 'nginx\temp'), `
    (Join-Path $stageDir 'php'), `
    (Join-Path $stageDir 'bin'), `
    (Join-Path $stageDir 'ssl-ca'), `
    (Join-Path $stageDir 'www'), `
    (Join-Path $stageDir 'config') | Out-Null

# 2. Stage Nginx (excluding heavy old logs and user-specific site vhosts)
Write-Host '[1/5] Staging Nginx (clean binaries, OpenSSL, base configs)...' -ForegroundColor Yellow
$srcNginx = Join-Path $localServerRoot 'nginx'
Copy-Item (Join-Path $srcNginx 'nginx.exe') (Join-Path $stageDir 'nginx\') -Force
foreach ($sub in @('html', 'contrib', 'docs', 'OpenSSL-Win64')) {
    $srcSub = Join-Path $srcNginx $sub
    if (Test-Path $srcSub) {
        Copy-Item $srcSub (Join-Path $stageDir "nginx\$sub") -Recurse -Force
    }
}
Get-ChildItem (Join-Path $srcNginx 'conf') -File | ForEach-Object {
    Copy-Item $_.FullName (Join-Path $stageDir 'nginx\conf\') -Force
}

# 3. Stage Multi-PHP (7.4 - 8.4)
Write-Host '[2/5] Staging Multi-PHP FastCGI (php74 - php84)...' -ForegroundColor Yellow
foreach ($ver in @('php74', 'php80', 'php81', 'php82', 'php83', 'php84')) {
    $srcPhp = Join-Path $localServerRoot "php\$ver"
    if (Test-Path $srcPhp) {
        Write-Host "      + $ver" -ForegroundColor DarkGray
        Copy-Item $srcPhp (Join-Path $stageDir "php\$ver") -Recurse -Force
    }
}

# 4. Stage Portable Binaries (Composer, cacert.pem, active Node.js)
Write-Host '[3/5] Staging Portable Binaries (Composer, cacert.pem, Node.js)...' -ForegroundColor Yellow
foreach ($f in @('composer.phar', 'composer.bat', 'cacert.pem')) {
    $srcF = Join-Path $localServerRoot "bin\$f"
    if (Test-Path $srcF) {
        Copy-Item $srcF (Join-Path $stageDir "bin\$f") -Force
    }
}
if (-not $SkipNodeJs) {
    $srcNode = Join-Path $localServerRoot 'bin\nodejs'
    if (Test-Path $srcNode) {
        # Resolve symlink target cleanly so real files are staged
        $resolvedNode = (Get-Item $srcNode).Target
        if (-not $resolvedNode) { $resolvedNode = $srcNode }
        if (Test-Path $resolvedNode) {
            Write-Host "      + nodejs ($resolvedNode)" -ForegroundColor DarkGray
            Copy-Item $resolvedNode (Join-Path $stageDir 'bin\nodejs') -Recurse -Force
        }
    }
}

# 5. Stage SSL-CA config templates & phpMyAdmin
Write-Host '[4/6] Staging SSL-CA templates & phpMyAdmin...' -ForegroundColor Yellow
foreach ($f in @('openssl.conf', 'openssl-ca.cnf')) {
    $srcCa = Join-Path $localServerRoot "ssl-ca\$f"
    if (Test-Path $srcCa) {
        Copy-Item $srcCa (Join-Path $stageDir "ssl-ca\$f") -Force
    }
}

$srcPma = Join-Path $localServerRoot 'www\phpmyadmin'
$dstPma = Join-Path $stageDir 'www\phpmyadmin'
if (Test-Path $srcPma) {
    Write-Host '      + www/phpmyadmin (robocopy)...' -ForegroundColor DarkGray
    & robocopy.exe $srcPma $dstPma /E /NFL /NDL /NJH /NJS /NC /NS /NP | Out-Null
    if ($LASTEXITCODE -ge 8) {
        throw "robocopy failed copying phpmyadmin (exit code $LASTEXITCODE)"
    }
    $LASTEXITCODE = 0

    $pmaVhost = @'
# Redirect HTTP to HTTPS
server {
    listen 80;
    server_name phpmyadmin.test;
    return 301 https://$host$request_uri;
}

# HTTPS server — Portable phpMyAdmin (WebDevDock Bundle)
server {
    listen 443 ssl;
    http2 on;
    server_name phpmyadmin.test;
    root ../www/phpmyadmin;
    index index.php index.html;
    charset utf-8;

    client_max_body_size 100M;

    ssl_certificate     "../../www/phpmyadmin/ssl/phpmyadmin.test.crt";
    ssl_certificate_key "../../www/phpmyadmin/ssl/phpmyadmin.test.key";

    ssl_protocols       TLSv1.2 TLSv1.3;
    ssl_ciphers         ECDHE+AESGCM:DHE+AESGCM:AES256+EECDH:AES256+EDH:!aNULL:!MD5;
    ssl_prefer_server_ciphers off;

    location / {
        try_files $uri $uri/ /index.php?$args;
    }

    location ~ \.php$ {
        fastcgi_pass 127.0.0.1:9082;
        fastcgi_index index.php;
        fastcgi_param SCRIPT_FILENAME $document_root$fastcgi_script_name;
        include fastcgi_params;
    }
}
'@
    $pmaConfPath = Join-Path $stageDir 'nginx\conf\sites-enabled\phpmyadmin.conf'
    [System.IO.File]::WriteAllText($pmaConfPath, $pmaVhost, (New-Object System.Text.UTF8Encoding($false)))
}

# Validate staged Nginx configuration (including portable phpmyadmin.conf)
Write-Host '[5/6] Validating staged Nginx + phpMyAdmin config (nginx -t)...' -ForegroundColor Yellow
$stagedNginxDir = Join-Path $stageDir 'nginx'
$stagedNginxExe = Join-Path $stagedNginxDir 'nginx.exe'
$prevEap = $ErrorActionPreference
$ErrorActionPreference = 'Continue'
$nginxTestOut = & $stagedNginxExe -p $stagedNginxDir -t 2>&1
$nginxExit = $LASTEXITCODE
$ErrorActionPreference = $prevEap
if ($nginxExit -ne 0) {
    Write-Host ($nginxTestOut -join "`n") -ForegroundColor Red
    throw 'Staged Nginx config test failed!'
}
Write-Host '      [OK] Staged nginx.conf + phpmyadmin.conf syntax & SSL verified.' -ForegroundColor Green

$stagedMB = ((Get-ChildItem $stageDir -Recurse -File | Measure-Object -Property Length -Sum).Sum / 1MB)
Write-Host ("      Staged runtime size: {0:N1} MB" -f $stagedMB) -ForegroundColor Green

if ($SkipBuild) {
    Write-Host '[INFO] -SkipBuild specified. Staging completed.' -ForegroundColor Cyan
    exit 0
}

# 6. Build Tauri v2 Windows NSIS Bundle Installer
Write-Host '[6/6] Building Windows NSIS Bundle Installer (with phpMyAdmin & Desktop Icon Launcher)...' -ForegroundColor Yellow
Set-Location $appRoot
npx tauri build --config src-tauri/tauri.windows.conf.json --bundles nsis
if ($LASTEXITCODE -ne 0) {
    Write-Error 'Tauri Windows NSIS bundle build failed!'
    exit $LASTEXITCODE
}

$outDir = Join-Path $appRoot 'src-tauri\target\release\bundle\nsis'
Write-Host ''
Write-Host '[SUCCESS] Windows Bundle Installer built:' -ForegroundColor Green
Get-ChildItem $outDir -Filter '*.exe' | Select-Object Name, @{N='SizeMB';E={[math]::Round($_.Length/1MB,2)}}, FullName | Format-Table -AutoSize
