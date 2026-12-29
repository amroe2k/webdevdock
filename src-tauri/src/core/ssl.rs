use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::config::WorkspacePaths;
use crate::core::{nginx, proc_util};
use crate::models::ActionResult;

pub fn to_nginx_slash_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

pub fn site_ssl_dir(ws: &WorkspacePaths) -> PathBuf {
    ws.ca_dir.join("sites")
}

pub fn site_ssl_paths(ws: &WorkspacePaths, subdomain: &str) -> (PathBuf, PathBuf) {
    let safe: String = subdomain
        .trim()
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let dir = site_ssl_dir(ws);
    (
        dir.join(format!("{safe}.crt")),
        dir.join(format!("{safe}.key")),
    )
}

pub fn resolve_openssl_binary(ws: &WorkspacePaths) -> Result<PathBuf, String> {
    let exe_name = if cfg!(windows) {
        "openssl.exe"
    } else {
        "openssl"
    };

    let mut candidates = vec![
        ws.nginx_dir
            .join("OpenSSL-Win64")
            .join("bin")
            .join(exe_name),
        ws.base_dir
            .join("nginx")
            .join("OpenSSL-Win64")
            .join("bin")
            .join(exe_name),
        ws.bin_dir.join("openssl").join("bin").join(exe_name),
        ws.bin_dir.join(exe_name),
    ];

    #[cfg(target_os = "windows")]
    {
        candidates.push(PathBuf::from(r"C:\Program Files\Git\usr\bin\openssl.exe"));
        candidates.push(PathBuf::from(r"C:\Program Files\OpenSSL-Win64\bin\openssl.exe"));
    }

    #[cfg(target_os = "linux")]
    {
        candidates.push(PathBuf::from("/usr/bin/openssl"));
        candidates.push(PathBuf::from("/usr/local/bin/openssl"));
    }

    for cand in candidates {
        if cand.is_file() {
            return Ok(cand);
        }
    }

    if let Ok(found) = which::which("openssl") {
        return Ok(found);
    }

    Err(format!(
        "OpenSSL binary tidak ditemukan di {} maupun PATH sistem.",
        ws.nginx_dir.join("OpenSSL-Win64").join("bin").display()
    ))
}

fn clear_readonly_if_needed(path: &Path) {
    if let Ok(meta) = fs::symlink_metadata(path) {
        let mut perms = meta.permissions();
        if perms.readonly() {
            perms.set_readonly(false);
            let _ = fs::set_permissions(path, perms);
        }
    }
}

pub fn remove_file_robust(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Ok(());
    }
    clear_readonly_if_needed(path);
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) => {
            #[cfg(target_os = "windows")]
            {
                let esc = path.to_string_lossy().replace('\'', "''");
                let ps = format!(
                    "if (Test-Path -LiteralPath '{esc}') {{ Remove-Item -LiteralPath '{esc}' -Force }}"
                );
                if proc_util::run_powershell_elevated(&ps).is_ok() && !path.exists() {
                    return Ok(());
                }
            }
            if !path.exists() {
                Ok(())
            } else {
                Err(format!("Gagal menghapus file {}: {e}", path.display()))
            }
        }
    }
}

pub fn ensure_root_ca_files(ws: &WorkspacePaths) -> Result<(PathBuf, PathBuf), String> {
    fs::create_dir_all(&ws.ca_dir)
        .map_err(|e| format!("Gagal membuat folder ssl-ca {}: {e}", ws.ca_dir.display()))?;

    let key_path = ws.ca_dir.join("WebDevRootCA.key");
    let crt_path = ws.ca_dir.join("WebDevRootCA.crt");
    if key_path.is_file() && crt_path.is_file() {
        return Ok((crt_path, key_path));
    }

    build_root_ca_files(ws)
}

fn build_root_ca_files(ws: &WorkspacePaths) -> Result<(PathBuf, PathBuf), String> {
    fs::create_dir_all(&ws.ca_dir)
        .map_err(|e| format!("Gagal membuat folder ssl-ca {}: {e}", ws.ca_dir.display()))?;

    let openssl = resolve_openssl_binary(ws)?;
    let key_path = ws.ca_dir.join("WebDevRootCA.key");
    let crt_path = ws.ca_dir.join("WebDevRootCA.crt");
    let conf_path = ws.ca_dir.join("openssl.conf");

    let ca_config = "\
[req]
default_bits = 4096
prompt = no
default_md = sha256
distinguished_name = dn
x509_extensions = v3_ca

[dn]
CN = Antigravity WebDev Root CA
O = Antigravity Local Development
OU = IT Department

[v3_ca]
subjectKeyIdentifier=hash
authorityKeyIdentifier=keyid:always,issuer
basicConstraints = critical,CA:true
";
    fs::write(&conf_path, ca_config)
        .map_err(|e| format!("Gagal menulis {}: {e}", conf_path.display()))?;

    if !key_path.is_file() {
        let key_s = key_path.to_string_lossy().to_string();
        let (ok, _out, err) =
            proc_util::run_hidden_output(&openssl, &["genrsa", "-out", &key_s, "4096"], None, None)?;
        if !ok {
            return Err(format!("OpenSSL genrsa gagal: {}", err.trim()));
        }
    }

    let key_s = key_path.to_string_lossy().to_string();
    let crt_s = crt_path.to_string_lossy().to_string();
    let conf_s = conf_path.to_string_lossy().to_string();
    let (ok, _out, err) = proc_util::run_hidden_output(
        &openssl,
        &[
            "req",
            "-x509",
            "-new",
            "-nodes",
            "-key",
            &key_s,
            "-sha256",
            "-days",
            "3650",
            "-out",
            &crt_s,
            "-config",
            &conf_s,
            "-extensions",
            "v3_ca",
        ],
        None,
        None,
    )?;
    if !ok {
        return Err(format!("OpenSSL req Root CA gagal: {}", err.trim()));
    }

    Ok((crt_path, key_path))
}

pub fn install_root_ca(ws: &WorkspacePaths) -> Result<String, String> {
    let (crt_path, _) = ensure_root_ca_files(ws)?;
    let crt_s = crt_path.to_string_lossy().to_string();

    #[cfg(target_os = "windows")]
    {
        let mut installed = false;
        if let Ok((true, _, _)) = proc_util::run_hidden_output(
            Path::new("certutil.exe"),
            &["-user", "-addstore", "Root", &crt_s],
            None,
            None,
        ) {
            installed = true;
        }
        if let Ok((true, _, _)) = proc_util::run_hidden_output(
            Path::new("certutil.exe"),
            &["-addstore", "Root", &crt_s],
            None,
            None,
        ) {
            installed = true;
        }
        if installed {
            return Ok(format!(
                "Root CA berhasil dibuat dan dipercaya oleh Windows ({})",
                crt_path.display()
            ));
        }
        return Err(format!(
            "Root CA dibuat di {}, namun instalasi otomatis ke Windows Trust Store gagal. Klik dua kali WebDevRootCA.crt untuk install manual.",
            crt_path.display()
        ));
    }

    #[cfg(target_os = "linux")]
    {
        let dst = "/usr/local/share/ca-certificates/WebDevRootCA.crt";
        let script = format!("cp '{}' '{}' && update-ca-certificates", crt_s.replace('\'', "'\\''"), dst);
        if let Ok((true, _, _)) =
            proc_util::run_hidden_output(Path::new("pkexec"), &["sh", "-c", &script], None, None)
        {
            return Ok(format!(
                "Root CA berhasil dibuat dan dipercaya oleh sistem ({})",
                crt_path.display()
            ));
        }
        return Ok(format!(
            "Root CA berhasil dibuat di {}. Jalankan update-ca-certificates jika browser belum mempercayainya.",
            crt_path.display()
        ));
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    Ok(format!("Root CA dibuat di {}", crt_path.display()))
}

pub fn generate_root_ca_action(ws: &WorkspacePaths) -> ActionResult {
    match build_root_ca_files(ws).and_then(|_| install_root_ca(ws)) {
        Ok(message) => ActionResult {
            success: true,
            implemented: true,
            message,
        },
        Err(message) => ActionResult {
            success: false,
            implemented: true,
            message,
        },
    }
}

pub fn generate_cert_files(
    ws: &WorkspacePaths,
    subdomain: &str,
    crt_path: &Path,
    key_path: &Path,
    include_localhost: bool,
) -> Result<(), String> {
    let (ca_crt, ca_key) = ensure_root_ca_files(ws)?;
    let openssl = resolve_openssl_binary(ws)?;

    if let Some(p) = crt_path.parent() {
        fs::create_dir_all(p)
            .map_err(|e| format!("Gagal membuat folder SSL {}: {e}", p.display()))?;
    }
    if let Some(p) = key_path.parent() {
        fs::create_dir_all(p)
            .map_err(|e| format!("Gagal membuat folder SSL {}: {e}", p.display()))?;
    }

    let work_dir = site_ssl_dir(ws);
    fs::create_dir_all(&work_dir)
        .map_err(|e| format!("Gagal membuat folder ssl-ca/sites: {e}"))?;

    let pid = std::process::id();
    let csr_conf_path = work_dir.join(format!(".tmp_{subdomain}_{pid}_csr.cnf"));
    let csr_path = work_dir.join(format!(".tmp_{subdomain}_{pid}.csr"));
    let srl_path = ws.ca_dir.join("WebDevRootCA.srl");

    let mut san = format!("DNS:{subdomain},DNS:*.{subdomain}");
    if include_localhost {
        san.push_str(",DNS:localhost,IP:127.0.0.1");
    }

    let csr_config = format!(
        "\
[req]
default_bits = 2048
prompt = no
default_md = sha256
distinguished_name = dn
req_extensions = v3_req

[dn]
CN = {subdomain}
O = Antigravity Local Development
OU = Local Project

[v3_req]
subjectAltName = {san}
basicConstraints = critical,CA:FALSE
keyUsage = critical,digitalSignature,keyEncipherment
extendedKeyUsage = serverAuth

[v3_cert]
subjectAltName = {san}
basicConstraints = critical,CA:FALSE
keyUsage = critical,digitalSignature,keyEncipherment
extendedKeyUsage = serverAuth
subjectKeyIdentifier = hash
authorityKeyIdentifier = keyid,issuer
"
    );

    fs::write(&csr_conf_path, csr_config)
        .map_err(|e| format!("Gagal menulis CSR config: {e}"))?;

    let key_s = key_path.to_string_lossy().to_string();
    let csr_s = csr_path.to_string_lossy().to_string();
    let csr_conf_s = csr_conf_path.to_string_lossy().to_string();

    let req_res = proc_util::run_hidden_output(
        &openssl,
        &[
            "req",
            "-new",
            "-sha256",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-keyout",
            &key_s,
            "-out",
            &csr_s,
            "-config",
            &csr_conf_s,
        ],
        None,
        None,
    );

    if let Err(e) = req_res {
        let _ = fs::remove_file(&csr_conf_path);
        let _ = fs::remove_file(&csr_path);
        return Err(e);
    }
    let (ok1, _out1, err1) = req_res.unwrap();
    if !ok1 {
        let _ = fs::remove_file(&csr_conf_path);
        let _ = fs::remove_file(&csr_path);
        return Err(format!("OpenSSL req gagal untuk {subdomain}: {}", err1.trim()));
    }

    let ca_crt_s = ca_crt.to_string_lossy().to_string();
    let ca_key_s = ca_key.to_string_lossy().to_string();
    let srl_s = srl_path.to_string_lossy().to_string();
    let crt_s = crt_path.to_string_lossy().to_string();

    let x509_res = proc_util::run_hidden_output(
        &openssl,
        &[
            "x509",
            "-req",
            "-in",
            &csr_s,
            "-CA",
            &ca_crt_s,
            "-CAkey",
            &ca_key_s,
            "-CAserial",
            &srl_s,
            "-CAcreateserial",
            "-out",
            &crt_s,
            "-days",
            "825",
            "-sha256",
            "-extfile",
            &csr_conf_s,
            "-extensions",
            "v3_cert",
        ],
        None,
        None,
    );

    let _ = fs::remove_file(&csr_conf_path);
    let _ = fs::remove_file(&csr_path);

    let (ok2, _out2, err2) = x509_res?;
    if !ok2 {
        return Err(format!(
            "OpenSSL x509 gagal untuk {subdomain}: {}",
            err2.trim()
        ));
    }

    // Ensure canonical copy in ssl-ca/sites is always synchronized
    let (canon_crt, canon_key) = site_ssl_paths(ws, subdomain);
    if crt_path != canon_crt {
        let _ = fs::copy(crt_path, &canon_crt);
    }
    if key_path != canon_key {
        let _ = fs::copy(key_path, &canon_key);
    }

    Ok(())
}

/// Generates (or refreshes) the centralized SSL certificate for `<name>.test` in `<ca_dir>/sites/`
/// and updates its Nginx vhost config (if present) so it points to `<ca_dir>/sites/` outside `www/`.
pub fn generate_project_ssl_action(ws: &WorkspacePaths, name: &str) -> ActionResult {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.contains('/') || trimmed.contains('\\') || trimmed.contains("..") {
        return ActionResult {
            success: false,
            implemented: true,
            message: format!("Nama proyek tidak valid: '{trimmed}'."),
        };
    }

    let is_dashboard = matches!(
        trimmed.to_lowercase().as_str(),
        "webdevwin" | "dashboard" | "dashboard.test"
    );
    let subdomain = if is_dashboard {
        "webdevwin.test".to_string()
    } else {
        crate::core::projects::project_subdomain(trimmed)
    };
    let conf_stem = subdomain.trim_end_matches(".test");
    let raw_stem = trimmed.trim_end_matches(".test");
    let include_local = is_dashboard || conf_stem.eq_ignore_ascii_case("phpmyadmin");

    let (canon_crt, canon_key) = site_ssl_paths(ws, &subdomain);
    if let Err(e) = generate_cert_files(ws, &subdomain, &canon_crt, &canon_key, include_local) {
        return ActionResult {
            success: false,
            implemented: true,
            message: e,
        };
    }

    // Ensure the project's vhost .conf (if it exists) references the centralized ssl-ca/sites path
    let mut candidate_stems = vec![conf_stem.to_string()];
    if !raw_stem.eq_ignore_ascii_case(conf_stem) {
        candidate_stems.push(raw_stem.to_string());
    }
    for dir in all_sites_enabled_dirs(ws) {
        for stem in &candidate_stems {
            let conf_path = dir.join(format!("{stem}.conf"));
            if conf_path.is_file() {
                if let Ok(raw) = fs::read_to_string(&conf_path) {
                    let updated = rewrite_vhost_ssl_directives(&raw, &canon_crt, &canon_key);
                    if updated != raw {
                        clear_readonly_if_needed(&conf_path);
                        let _ = fs::write(&conf_path, updated.as_bytes());
                    }
                }
            }
        }
    }

    if nginx::is_nginx_process_running() {
        let _ = nginx::reload_nginx(ws);
    }

    ActionResult {
        success: true,
        implemented: true,
        message: format!(
            "Sertifikat SSL untuk {subdomain} berhasil dibuat di {} (aman dari deploy/update proyek).",
            canon_crt.display()
        ),
    }
}

#[derive(Debug, Default)]
pub struct ParsedVhostMeta {
    pub server_names: Vec<String>,
    pub root_raw: Option<String>,
    pub ssl_cert_raw: Option<String>,
    pub ssl_key_raw: Option<String>,
}

fn strip_quotes_and_semicolon(val: &str) -> String {
    val.trim()
        .trim_end_matches(';')
        .trim()
        .trim_matches('"')
        .trim_matches('\'')
        .trim()
        .to_string()
}

pub fn parse_vhost_meta(content: &str) -> ParsedVhostMeta {
    let mut meta = ParsedVhostMeta::default();

    for raw_line in content.lines() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("server_name") {
            if rest.starts_with(char::is_whitespace) {
                for tok in strip_quotes_and_semicolon(rest).split_whitespace() {
                    if !tok.is_empty() && !meta.server_names.iter().any(|s| s.eq_ignore_ascii_case(tok)) {
                        meta.server_names.push(tok.to_string());
                    }
                }
            }
        } else if let Some(rest) = line.strip_prefix("ssl_certificate_key") {
            if rest.starts_with(char::is_whitespace) && meta.ssl_key_raw.is_none() {
                let v = strip_quotes_and_semicolon(rest);
                if !v.is_empty() {
                    meta.ssl_key_raw = Some(v);
                }
            }
        } else if let Some(rest) = line.strip_prefix("ssl_certificate") {
            if rest.starts_with(char::is_whitespace) && meta.ssl_cert_raw.is_none() {
                let v = strip_quotes_and_semicolon(rest);
                if !v.is_empty() {
                    meta.ssl_cert_raw = Some(v);
                }
            }
        } else if let Some(rest) = line.strip_prefix("root") {
            if rest.starts_with(char::is_whitespace) && meta.root_raw.is_none() {
                let v = strip_quotes_and_semicolon(rest);
                if !v.is_empty() {
                    meta.root_raw = Some(v);
                }
            }
        }
    }

    meta
}

fn normalize_os_separators(raw: &str) -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(raw.replace('/', "\\"))
    } else {
        PathBuf::from(raw.replace('\\', "/"))
    }
}

pub fn resolve_nginx_conf_relative_path(ws: &WorkspacePaths, raw: &str) -> PathBuf {
    let p = normalize_os_separators(raw);
    if p.is_absolute() {
        return p;
    }
    let from_conf = ws.nginx_dir.join("conf").join(&p);
    if from_conf.exists() {
        return from_conf;
    }
    let from_prefix = ws.nginx_dir.join(&p);
    if from_prefix.exists() {
        return from_prefix;
    }
    from_conf
}

pub fn resolve_nginx_root_path(ws: &WorkspacePaths, raw: &str) -> PathBuf {
    let p = normalize_os_separators(raw);
    if p.is_absolute() {
        return p;
    }
    let from_prefix = ws.nginx_dir.join(&p);
    if from_prefix.exists() {
        return from_prefix;
    }
    let from_conf = ws.nginx_dir.join("conf").join(&p);
    if from_conf.exists() {
        return from_conf;
    }
    from_prefix
}

pub fn all_sites_enabled_dirs(ws: &WorkspacePaths) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    for cand in [
        ws.sites_enabled_dir.clone(),
        ws.nginx_dir.join("conf").join("sites-enabled"),
        ws.base_dir.join("nginx").join("conf").join("sites-enabled"),
    ] {
        if cand.is_dir() && !dirs.contains(&cand) {
            dirs.push(cand);
        }
    }
    dirs
}

pub fn all_sites_disabled_dirs(ws: &WorkspacePaths) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    for cand in [
        ws.nginx_dir.join("conf").join("sites-disabled"),
        ws.base_dir.join("nginx").join("conf").join("sites-disabled"),
    ] {
        if cand.is_dir() && !dirs.contains(&cand) {
            dirs.push(cand);
        }
    }
    dirs
}

fn path_is_inside_www(raw_path: &str, ws: &WorkspacePaths, active_www: &Path) -> bool {
    let norm = raw_path.replace('\\', "/").to_lowercase();
    for www in [active_www, ws.www_dir.as_path()] {
        let www_slash = www.to_string_lossy().replace('\\', "/").to_lowercase();
        let www_trimmed = www_slash.trim_end_matches('/');
        if !www_trimmed.is_empty() && norm.starts_with(&format!("{www_trimmed}/")) {
            return true;
        }
    }
    norm.contains("/www/")
}

pub fn rewrite_vhost_ssl_directives(content: &str, canon_crt: &Path, canon_key: &Path) -> String {
    let line_ending = if content.contains("\r\n") { "\r\n" } else { "\n" };
    let crt_slash = to_nginx_slash_path(canon_crt);
    let key_slash = to_nginx_slash_path(canon_key);

    let mut out_lines: Vec<String> = Vec::new();
    for line in content.lines() {
        let trimmed_start = line.trim_start();
        let indent = &line[..line.len() - trimmed_start.len()];

        if !trimmed_start.starts_with('#') {
            if let Some(rest) = trimmed_start.strip_prefix("ssl_certificate_key") {
                if rest.starts_with(char::is_whitespace) && trimmed_start.contains(';') {
                    out_lines.push(format!("{indent}ssl_certificate_key \"{key_slash}\";"));
                    continue;
                }
            }
            if let Some(rest) = trimmed_start.strip_prefix("ssl_certificate") {
                if rest.starts_with(char::is_whitespace) && trimmed_start.contains(';') {
                    out_lines.push(format!("{indent}ssl_certificate     \"{crt_slash}\";"));
                    continue;
                }
            }
        }

        out_lines.push(line.to_string());
    }

    let mut joined = out_lines.join(line_ending);
    if content.ends_with('\n') {
        joined.push_str(line_ending);
    }
    joined
}

fn project_exists_for_vhost(
    ws: &WorkspacePaths,
    active_www: &Path,
    stem: &str,
    content: &str,
    meta: &ParsedVhostMeta,
) -> bool {
    let stem_lower = stem.to_lowercase();

    if stem_lower == "phpmyadmin" {
        if active_www.join("phpmyadmin").is_dir() || ws.www_dir.join("phpmyadmin").is_dir() {
            return true;
        }
        if let Some(ref root_raw) = meta.root_raw {
            if resolve_nginx_root_path(ws, root_raw).is_dir() {
                return true;
            }
        }
        return false;
    }

    if stem_lower == "webdevwin" || stem_lower == "dashboard" {
        if ws.base_dir.join("webdevwin").is_dir()
            || active_www.join(stem).is_dir()
            || ws.www_dir.join(stem).is_dir()
        {
            return true;
        }
        if let Some(ref root_raw) = meta.root_raw {
            if resolve_nginx_root_path(ws, root_raw).is_dir() {
                return true;
            }
        }
        return false;
    }

    if active_www.join(stem).is_dir() || ws.www_dir.join(stem).is_dir() {
        return true;
    }

    if let Some(ref root_raw) = meta.root_raw {
        let resolved_root = resolve_nginx_root_path(ws, root_raw);
        if resolved_root.is_dir() {
            return true;
        }
    }

    // Also check server_name stem in case filename differs from folder name (e.g. 01-myapp.conf -> myapp.test)
    for sn in &meta.server_names {
        if let Some(proj) = sn.strip_suffix(".test") {
            if active_www.join(proj).is_dir() || ws.www_dir.join(proj).is_dir() {
                return true;
            }
        }
    }

    // If a custom manual vhost has NO `root` directive and does not reference `www/` or `ssl-ca/sites/`
    // or WebDevDock/Antigravity markers, preserve it rather than treating it as a deleted `www` project.
    if meta.root_raw.is_none() {
        let is_managed = content.contains("Antigravity")
            || content.contains("WebDevDock")
            || meta
                .ssl_cert_raw
                .as_deref()
                .map(|c| {
                    path_is_inside_www(c, ws, active_www)
                        || c.replace('\\', "/").to_lowercase().contains("/ssl-ca/sites/")
                })
                .unwrap_or(false);
        if !is_managed {
            return true;
        }
    }

    false
}

/// Scans all enabled Nginx vhosts before Nginx config validation / start / reload:
/// 1. Automatically removes orphan vhost `.conf` files whose project folder was already deleted
///    (so deleted projects never leave broken vhost configs behind in `sites-enabled`).
/// 2. Centralizes project SSL certificates into `<ca_dir>/sites/<subdomain>.crt` & `.key`
///    (outside `www/`), restoring or auto-generating any missing certificate so project
///    redeploys/updates (e.g. `erapor-rdm`) that wipe `www/<project>/ssl/` never break Nginx!
pub fn ensure_all_vhost_ssl_certs(ws: &WorkspacePaths) -> Vec<String> {
    let mut actions = Vec::new();
    let settings = ws.load_settings();
    let active_www = ws.effective_www_dir(&settings);
    let _ = fs::create_dir_all(site_ssl_dir(ws));

    let mut seen_confs = HashSet::new();
    for dir in all_sites_enabled_dirs(ws) {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };

        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(ext) = path.extension().and_then(|s| s.to_str()) else {
                continue;
            };
            if !ext.eq_ignore_ascii_case("conf") {
                continue;
            }
            if !seen_confs.insert(path.clone()) {
                continue;
            }

            let Some(stem) = path.file_stem().and_then(|s| s.to_str()).map(str::to_string) else {
                continue;
            };
            let Ok(content) = fs::read_to_string(&path) else {
                continue;
            };

            let meta = parse_vhost_meta(&content);

            // 1. Orphan vhost cleanup: if project directory no longer exists, remove stale .conf
            if !project_exists_for_vhost(ws, &active_www, &stem, &content, &meta) {
                let subdomain = meta
                    .server_names
                    .first()
                    .cloned()
                    .unwrap_or_else(|| format!("{stem}.test"));
                if remove_file_robust(&path).is_ok() {
                    let (c_crt, c_key) = site_ssl_paths(ws, &subdomain);
                    let _ = remove_file_robust(&c_crt);
                    let _ = remove_file_robust(&c_key);
                    actions.push(format!(
                        "Vhost yatim dihapus karena folder proyek sudah tidak ada: {}.conf",
                        stem
                    ));
                }
                continue;
            }

            // 2. Validate, centralize, and auto-heal SSL certificates for HTTPS vhosts
            let (Some(cert_raw), Some(key_raw)) = (&meta.ssl_cert_raw, &meta.ssl_key_raw) else {
                continue;
            };

            let subdomain = meta
                .server_names
                .first()
                .cloned()
                .unwrap_or_else(|| format!("{stem}.test"));
            let (canon_crt, canon_key) = site_ssl_paths(ws, &subdomain);

            let current_crt = resolve_nginx_conf_relative_path(ws, cert_raw);
            let current_key = resolve_nginx_conf_relative_path(ws, key_raw);
            let current_exists = current_crt.is_file() && current_key.is_file();

            // Ensure canonical SSL pair exists in <ca_dir>/sites/
            if !canon_crt.is_file() || !canon_key.is_file() {
                if current_exists {
                    let _ = fs::copy(&current_crt, &canon_crt);
                    let _ = fs::copy(&current_key, &canon_key);
                } else {
                    let include_local = matches!(
                        subdomain.to_lowercase().as_str(),
                        "webdevwin.test" | "phpmyadmin.test" | "dashboard.test"
                    );
                    if let Err(e) =
                        generate_cert_files(ws, &subdomain, &canon_crt, &canon_key, include_local)
                    {
                        // Last-resort safety: quarantine broken vhost if cert generation fails so Nginx still starts
                        let disabled_dir = ws.nginx_dir.join("conf").join("sites-disabled");
                        if fs::create_dir_all(&disabled_dir).is_ok() {
                            let dst = disabled_dir.join(format!("{stem}.conf"));
                            let _ = remove_file_robust(&dst);
                            if fs::rename(&path, &dst).is_ok() {
                                actions.push(format!(
                                    "Quarantined vhost {stem}.conf (gagal auto-generate SSL: {e})"
                                ));
                            }
                        }
                        continue;
                    }
                    actions.push(format!("SSL otomatis dibuat ulang untuk {subdomain}"));
                }
            }

            // Keep portable relative phpmyadmin SSL path intact if it exists;
            // migrate all project vhosts pointing inside `www/<project>/ssl/` (or broken paths)
            // to centralized `<ca_dir>/sites/<subdomain>.crt` so project deploys/updates never wipe SSL!
            let is_portable_relative_pma = stem.eq_ignore_ascii_case("phpmyadmin")
                && !Path::new(cert_raw).is_absolute()
                && current_exists;

            let points_into_www = path_is_inside_www(cert_raw, ws, &active_www)
                || path_is_inside_www(key_raw, ws, &active_www);

            if !is_portable_relative_pma
                && (!current_exists || points_into_www)
                && canon_crt.is_file()
                && canon_key.is_file()
            {
                let updated = rewrite_vhost_ssl_directives(&content, &canon_crt, &canon_key);
                if updated != content {
                    clear_readonly_if_needed(&path);
                    if fs::write(&path, updated.as_bytes()).is_ok() {
                        actions.push(format!(
                            "Path SSL {stem}.conf dipindahkan ke lokasi terpusat ssl-ca/sites/{subdomain}.crt"
                        ));
                    }
                }
            }
        }
    }

    actions
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrites_only_ssl_certificate_directives_preserving_custom_locations() {
        let original = "\
server {
    listen 443 ssl;
    server_name erapor-rdm.test;
    root D:/Local-Server/www/erapor-rdm;

    ssl_certificate     \"D:/Local-Server/www/erapor-rdm/ssl/erapor-rdm.test.crt\";
    ssl_certificate_key \"D:/Local-Server/www/erapor-rdm/ssl/erapor-rdm.test.key\";

    location /api/ {
        proxy_pass http://127.0.0.1:6611;
    }
}
";
        let crt = PathBuf::from(r"D:\Local-Server\ssl-ca\sites\erapor-rdm.test.crt");
        let key = PathBuf::from(r"D:\Local-Server\ssl-ca\sites\erapor-rdm.test.key");
        let updated = rewrite_vhost_ssl_directives(original, &crt, &key);

        assert!(updated.contains("ssl_certificate     \"D:/Local-Server/ssl-ca/sites/erapor-rdm.test.crt\";"));
        assert!(updated.contains("ssl_certificate_key \"D:/Local-Server/ssl-ca/sites/erapor-rdm.test.key\";"));
        assert!(updated.contains("proxy_pass http://127.0.0.1:6611;"));
        assert!(!updated.contains("www/erapor-rdm/ssl"));
    }

    #[test]
    fn parses_vhost_meta_accurately() {
        let conf = "\
server {
    listen 80;
    server_name erapor-rdm.test;
}
server {
    listen 443 ssl;
    server_name erapor-rdm.test;
    root D:/Local-Server/www/erapor-rdm;
    ssl_certificate \"D:/Local-Server/www/erapor-rdm/ssl/erapor-rdm.test.crt\";
    ssl_certificate_key \"D:/Local-Server/www/erapor-rdm/ssl/erapor-rdm.test.key\";
}
";
        let meta = parse_vhost_meta(conf);
        assert_eq!(meta.server_names, vec!["erapor-rdm.test"]);
        assert_eq!(meta.root_raw.as_deref(), Some("D:/Local-Server/www/erapor-rdm"));
        assert_eq!(
            meta.ssl_cert_raw.as_deref(),
            Some("D:/Local-Server/www/erapor-rdm/ssl/erapor-rdm.test.crt")
        );
        assert_eq!(
            meta.ssl_key_raw.as_deref(),
            Some("D:/Local-Server/www/erapor-rdm/ssl/erapor-rdm.test.key")
        );
    }
}
