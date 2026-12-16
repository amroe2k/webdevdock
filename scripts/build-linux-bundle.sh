#!/usr/bin/env bash
set -euo pipefail

APP_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
STAGE_DIR="$APP_ROOT/src-tauri/bundle-runtime/linux"
PHP_VERSIONS=("7.4" "8.0" "8.1" "8.2" "8.3" "8.4")

echo "========================================================"
echo "  WebDevDock — Linux Bundle Installer Builder (.deb / .AppImage)"
echo "========================================================"

rm -rf "$STAGE_DIR"
mkdir -p \
  "$STAGE_DIR/nginx/conf/sites-enabled" \
  "$STAGE_DIR/nginx/logs" \
  "$STAGE_DIR/nginx/temp" \
  "$STAGE_DIR/php" \
  "$STAGE_DIR/bin" \
  "$STAGE_DIR/ssl-ca" \
  "$STAGE_DIR/www" \
  "$STAGE_DIR/config"

echo "[1/5] Staging Nginx binary & base configs..."
if command -v nginx >/dev/null 2>&1; then
  cp -f "$(command -v nginx)" "$STAGE_DIR/nginx/nginx"
  chmod +x "$STAGE_DIR/nginx/nginx"
else
  echo "[WARN] System nginx not found; install nginx package or place static binary in $STAGE_DIR/nginx/nginx"
fi

# Copy shared base nginx.conf from parent Local-Server if present
if [[ -d "$APP_ROOT/../nginx/conf" ]]; then
  find "$APP_ROOT/../nginx/conf" -maxdepth 1 -type f -exec cp -f {} "$STAGE_DIR/nginx/conf/" \;
fi

echo "[2/5] Staging Portable PHP CLI/CGI binaries..."
for ver in "${PHP_VERSIONS[@]}"; do
  compact="${ver/./}"
  mkdir -p "$STAGE_DIR/php/php${compact}"
  if command -v "php-cgi${ver}" >/dev/null 2>&1; then
    cp -f "$(command -v "php-cgi${ver}")" "$STAGE_DIR/php/php${compact}/php-cgi"
  elif command -v php-cgi >/dev/null 2>&1 && [[ "$ver" == "8.3" ]]; then
    cp -f "$(command -v php-cgi)" "$STAGE_DIR/php/php${compact}/php-cgi"
  fi
  if command -v "php${ver}" >/dev/null 2>&1; then
    cp -f "$(command -v "php${ver}")" "$STAGE_DIR/php/php${compact}/php"
  elif command -v php >/dev/null 2>&1 && [[ "$ver" == "8.3" ]]; then
    cp -f "$(command -v php)" "$STAGE_DIR/php/php${compact}/php"
  fi
done

echo "[3/5] Downloading portable Composer & cacert.pem..."
curl -fsSL https://getcomposer.org/composer.phar -o "$STAGE_DIR/bin/composer.phar" || true
curl -fsSL https://curl.se/ca/cacert.pem -o "$STAGE_DIR/bin/cacert.pem" || true
cat > "$STAGE_DIR/bin/composer" <<'EOF'
#!/usr/bin/env bash
DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
exec php "$DIR/composer.phar" "$@"
EOF
chmod +x "$STAGE_DIR/bin/composer"

echo "[4/6] Staging phpMyAdmin & portable phpmyadmin.conf..."
if [[ -d "$APP_ROOT/../www/phpmyadmin" ]]; then
  cp -a "$APP_ROOT/../www/phpmyadmin" "$STAGE_DIR/www/phpmyadmin"
else
  PMA_VER="5.2.2"
  echo "      Downloading phpMyAdmin ${PMA_VER}..."
  curl -fsSL "https://files.phpmyadmin.net/phpMyAdmin/${PMA_VER}/phpMyAdmin-${PMA_VER}-all-languages.tar.gz" -o /tmp/phpmyadmin.tar.gz
  mkdir -p "$STAGE_DIR/www/phpmyadmin"
  tar -xzf /tmp/phpmyadmin.tar.gz --strip-components=1 -C "$STAGE_DIR/www/phpmyadmin"
  rm -f /tmp/phpmyadmin.tar.gz
  cat > "$STAGE_DIR/www/phpmyadmin/config.inc.php" <<'PHPEOF'
<?php
declare(strict_types=1);
$cfg['blowfish_secret'] = 'WebDevDockLocalPmaSecretKey_32ch';
$i = 1;
$pmaHost = '127.0.0.1';
$pmaPort = '3306';
$pmaUser = 'root';
$pmaPass = '';
foreach ([
    __DIR__ . '/../../config/webdevdock-settings.json',
    __DIR__ . '/../../webdevwin/settings.json',
] as $settingsFile) {
    if (is_file($settingsFile)) {
        $raw = @file_get_contents($settingsFile);
        $json = $raw !== false ? json_decode($raw, true) : null;
        if (is_array($json)) {
            $mysql = $json['dbCredentials']['mysql'] ?? null;
            if (is_array($mysql)) {
                if (!empty($mysql['host'])) $pmaHost = (string) $mysql['host'];
                if (!empty($mysql['user'])) $pmaUser = (string) $mysql['user'];
                if (isset($mysql['pass']))  $pmaPass = (string) $mysql['pass'];
            }
            $dbSet = $json['dbSettings'] ?? null;
            if (is_array($dbSet)) {
                $portVal = $dbSet['mysqlPort'] ?? ($dbSet['mysql_port'] ?? null);
                if (!empty($portVal)) $pmaPort = (string) $portVal;
            }
            break;
        }
    }
}
$cfg['Servers'][$i]['auth_type'] = 'config';
$cfg['Servers'][$i]['host'] = $pmaHost;
$cfg['Servers'][$i]['port'] = $pmaPort;
$cfg['Servers'][$i]['user'] = $pmaUser;
$cfg['Servers'][$i]['password'] = $pmaPass;
$cfg['Servers'][$i]['compress'] = false;
$cfg['Servers'][$i]['AllowNoPassword'] = true;
$cfg['UploadDir'] = '';
$cfg['SaveDir'] = '';
PHPEOF
fi

cat > "$STAGE_DIR/nginx/conf/sites-enabled/phpmyadmin.conf" <<'EOF'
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
EOF

echo "[5/6] Copying Linux Desktop Launcher helper..."
cp -f "$APP_ROOT/src-tauri/packaging/linux/install-desktop-icon.sh" "$STAGE_DIR/install-desktop-icon.sh"
chmod +x "$STAGE_DIR/install-desktop-icon.sh"

echo "[6/6] Building Tauri v2 Linux Bundles (.deb + .AppImage)..."
cd "$APP_ROOT"
npm ci --no-audit --no-fund || npm install --no-audit --no-fund
npx tauri build --config src-tauri/tauri.linux.conf.json --bundles deb,appimage

echo ""
echo "[SUCCESS] Linux Bundles generated under:"
echo "  - $APP_ROOT/src-tauri/target/release/bundle/deb/"
echo "  - $APP_ROOT/src-tauri/target/release/bundle/appimage/"
echo "Run install-desktop-icon.sh to place the WebDevDock icon directly on ~/Desktop."
