use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::thread;
use std::time::Duration;

use chrono::{DateTime, Utc};

use crate::config::WorkspacePaths;
use crate::core::{nginx, proc_util, runner};
use crate::models::{ActionResult, Project};
use crate::platform;

#[derive(Debug, Clone, Default)]
pub struct VhostProxyInfo {
    pub primary_port: Option<u16>,
    pub all_ports: Vec<u16>,
    pub entries: Vec<(String, u16)>,
}

fn parse_env_file(content: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            let key = k.trim();
            let val = v.trim();
            if !key.is_empty() && !val.is_empty() {
                map.insert(key.to_string(), val.to_string());
            }
        }
    }
    map
}

/// Fast zero-spawn Git branch reader directly from `.git/HEAD`.
fn read_git_branch(project_dir: &Path) -> Option<String> {
    let git_path = project_dir.join(".git");
    if !git_path.exists() {
        return None;
    }
    let head_path = if git_path.is_dir() {
        git_path.join("HEAD")
    } else {
        // Handle git worktree/submodule `.git` file pointing to `gitdir: ...`
        let raw = fs::read_to_string(&git_path).ok()?;
        let target = raw.trim().strip_prefix("gitdir:")?.trim();
        let resolved = if Path::new(target).is_absolute() {
            Path::new(target).to_path_buf()
        } else {
            project_dir.join(target)
        };
        resolved.join("HEAD")
    };

    let head = fs::read_to_string(head_path).ok()?;
    let trimmed = head.trim();
    if let Some(branch) = trimmed.strip_prefix("ref: refs/heads/") {
        Some(branch.to_string())
    } else if trimmed.len() >= 7 {
        Some(trimmed[..7].to_string())
    } else {
        None
    }
}

fn is_proxy_framework(fw: &str) -> bool {
    matches!(fw, "Node" | "React" | "Astro" | "Rust" | "Go")
}

fn extract_fastcgi_port(vhost_content: &str) -> Option<String> {
    for line in vhost_content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("fastcgi_pass") {
            let token = rest.trim().trim_end_matches(';').trim();
            if let Some((_, port)) = token.rsplit_once(':') {
                let digits: String = port.chars().filter(|c| c.is_ascii_digit()).collect();
                if !digits.is_empty() {
                    return Some(digits);
                }
            }
        }
    }
    None
}

fn parse_local_proxy_port(proxy_pass_line: &str) -> Option<u16> {
    let rest = proxy_pass_line.trim().strip_prefix("proxy_pass")?.trim();
    let target = rest.trim_end_matches(';').trim();
    let after_scheme = target
        .strip_prefix("http://")
        .or_else(|| target.strip_prefix("https://"))?;
    let host_port = after_scheme.split('/').next()?;
    let (host, port_str) = host_port.rsplit_once(':')?;
    if !matches!(host, "127.0.0.1" | "localhost" | "[::1]") {
        return None;
    }
    port_str.parse::<u16>().ok()
}

/// Parses an Nginx vhost config to find all local `proxy_pass` ports and the primary `location /` port.
pub fn extract_vhost_proxy_info(vhost_content: &str) -> VhostProxyInfo {
    let mut info = VhostProxyInfo::default();
    let mut current_location: Option<String> = None;
    let mut location_depth: i32 = 0;

    for raw_line in vhost_content.lines() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }

        if let Some(rest) = line.strip_prefix("location ") {
            let header = rest.split('{').next().unwrap_or("").trim();
            let parts: Vec<&str> = header.split_whitespace().collect();
            let loc_path = if parts.len() >= 2 && matches!(parts[0], "=" | "~" | "~*" | "^~") {
                parts[1].to_string()
            } else {
                parts.first().copied().unwrap_or("/").to_string()
            };
            current_location = Some(loc_path);
            location_depth = 0;
        }

        if current_location.is_some() {
            let opens = line.chars().filter(|&c| c == '{').count() as i32;
            let closes = line.chars().filter(|&c| c == '}').count() as i32;
            location_depth += opens - closes;
        }

        if line.starts_with("proxy_pass ") {
            if let Some(port) = parse_local_proxy_port(line) {
                let loc = current_location
                    .clone()
                    .unwrap_or_else(|| "/".to_string());
                info.entries.push((loc.clone(), port));
                if !info.all_ports.contains(&port) {
                    info.all_ports.push(port);
                }
                if loc == "/" {
                    info.primary_port = Some(port);
                }
            }
        }

        if current_location.is_some() && location_depth <= 0 && line.contains('}') {
            current_location = None;
            location_depth = 0;
        }
    }

    if info.primary_port.is_none() {
        info.primary_port = info.all_ports.first().copied();
    }

    info
}

pub fn read_vhost_proxy_info(ws: &WorkspacePaths, name: &str) -> VhostProxyInfo {
    let vhost_path = ws.sites_enabled_dir.join(format!("{name}.conf"));
    match fs::read_to_string(vhost_path) {
        Ok(raw) => extract_vhost_proxy_info(&raw),
        Err(_) => VhostProxyInfo::default(),
    }
}

fn count_proxy_passes(vhost_content: &str) -> usize {
    vhost_content
        .lines()
        .filter(|l| {
            let t = l.trim();
            !t.starts_with('#') && t.starts_with("proxy_pass ")
        })
        .count()
}

pub fn scan_projects(ws: &WorkspacePaths) -> Vec<Project> {
    let settings = ws.load_settings();
    let www_dir = ws.effective_www_dir(&settings);
    scan_projects_in(ws, &www_dir)
}

pub fn scan_projects_in(ws: &WorkspacePaths, www_dir: &Path) -> Vec<Project> {
    let mut results = Vec::new();
    let Ok(entries) = fs::read_dir(www_dir) else {
        return results;
    };

    let mut dirs: Vec<_> = entries
        .filter_map(|e| e.ok())
        .filter(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            e.file_type().map(|t| t.is_dir()).unwrap_or(false)
                && !name.starts_with('.')
                && !matches!(name.as_str(), "dashboard" | "webdevwin" | "phpmyadmin")
        })
        .collect();

    dirs.sort_by_key(|e| e.file_name().to_string_lossy().to_lowercase());

    // Defer proxy port probes until after the scan loop so all proxy project ports
    // are checked concurrently in a single ~20ms batch instead of sequentially.
    let mut proxy_checks: Vec<(usize, Option<u16>, usize, String, String)> = Vec::new();

    for entry in dirs {
        let name = entry.file_name().to_string_lossy().to_string();
        let folder = entry.path();
        let env_path = folder.join(".env_origin");
        let vhost_path = ws.sites_enabled_dir.join(format!("{name}.conf"));

        let mut is_configured = true;
        let details = match fs::read_to_string(&env_path) {
            Ok(raw) => parse_env_file(&raw),
            Err(_) => {
                is_configured = false;
                HashMap::new()
            }
        };

        let vhost_content = fs::read_to_string(&vhost_path).ok();
        if vhost_content.is_none() {
            is_configured = false;
        }

        let mut is_node = false;
        let mut sub_framework = String::new();
        if folder.join("Cargo.toml").exists() {
            sub_framework = "Rust".to_string();
        } else if folder.join("go.mod").exists() {
            sub_framework = "Go".to_string();
        }

        if let Ok(pkg_raw) = fs::read_to_string(folder.join("package.json")) {
            if let Ok(pkg) = serde_json::from_str::<serde_json::Value>(&pkg_raw) {
                is_node = true;
                if sub_framework.is_empty() {
                    let has_dep = |k: &str| {
                        pkg.get("dependencies").and_then(|d| d.get(k)).is_some()
                            || pkg.get("devDependencies").and_then(|d| d.get(k)).is_some()
                    };
                    if has_dep("next") {
                        sub_framework = "Next.js".to_string();
                    } else if has_dep("astro") {
                        sub_framework = "Astro".to_string();
                    } else if has_dep("@nestjs/core") {
                        sub_framework = "NestJS".to_string();
                    } else if has_dep("react") {
                        sub_framework = "React".to_string();
                    } else if has_dep("vue") {
                        sub_framework = "Vue.js".to_string();
                    }
                }
            }
        }

        if sub_framework.is_empty() {
            if folder.join("artisan").exists() {
                sub_framework = "Laravel".to_string();
            } else if folder.join("spark").exists() {
                sub_framework = "CodeIgniter 4".to_string();
            } else if folder.join("wp-settings.php").exists() {
                sub_framework = "WordPress".to_string();
            } else if let Ok(idx) = fs::read_to_string(folder.join("index.php")) {
                if idx.contains("BASEPATH") && idx.contains("system") {
                    sub_framework = "CodeIgniter 3".to_string();
                } else if idx.contains("<?php") {
                    sub_framework = "PHP Native".to_string();
                }
            }
        }

        if sub_framework.is_empty() {
            sub_framework = if is_node {
                "Node.js".to_string()
            } else {
                "Static HTML".to_string()
            };
        }

        let has_git = folder.join(".git").exists();
        let git_branch = if has_git {
            read_git_branch(&folder).unwrap_or_default()
        } else {
            String::new()
        };

        let (size, created_at) = read_folder_stats(&folder);

        let default_fw = if sub_framework == "Rust" {
            "Rust"
        } else if sub_framework == "Go" {
            "Go"
        } else if is_node {
            "Node"
        } else {
            "PHP"
        };

        let raw_fw = details
            .get("FRAMEWORK")
            .or_else(|| details.get("framework"))
            .map(String::as_str)
            .unwrap_or(default_fw);

        let framework = match raw_fw.to_uppercase().as_str() {
            "NODE" => "Node",
            "REACT" => "React",
            "ASTRO" => "Astro",
            "RUST" => "Rust",
            "GO" => "Go",
            "STATIC" => "Static",
            _ => "PHP",
        }
        .to_string();

        let php_version = details
            .get("PHP_VERSION")
            .or_else(|| details.get("php_version"))
            .cloned()
            .unwrap_or_default();

        let mut node_port = details
            .get("NODE_PORT")
            .or_else(|| details.get("node_port"))
            .cloned()
            .unwrap_or_default();

        let db = details
            .get("DB_CONNECTION")
            .or_else(|| details.get("db_connection"))
            .cloned()
            .unwrap_or_default();

        let mut php_config_mismatch = false;
        let mut vhost_php_version = String::new();
        let mut has_custom_vhost = false;
        let mut vhost_proxy = VhostProxyInfo::default();

        if let Some(conf) = &vhost_content {
            vhost_proxy = extract_vhost_proxy_info(conf);
            if count_proxy_passes(conf) > 1 {
                has_custom_vhost = true;
            }
            // Prefer the actual Nginx `location /` proxy_pass port so UI and runner
            // never drift out of sync with Nginx (preventing 502 Bad Gateway).
            if is_proxy_framework(&framework) {
                if let Some(primary) = vhost_proxy.primary_port {
                    node_port = primary.to_string();
                }
            }
            let raw_php_digits: String = php_version
                .chars()
                .filter(|c| c.is_ascii_digit())
                .collect();
            if !raw_php_digits.is_empty() {
                if let Some(vhost_port) = extract_fastcgi_port(conf) {
                    let mut vhost_ver = if vhost_port.starts_with("90") && vhost_port.len() == 4 {
                        vhost_port[2..].to_string()
                    } else {
                        vhost_port
                    };
                    if vhost_ver == "9000" {
                        vhost_ver = "74".to_string();
                    }
                    if vhost_ver != raw_php_digits {
                        php_config_mismatch = true;
                        vhost_php_version = vhost_ver;
                    }
                }
            }
        }

        let idx = results.len();
        if is_proxy_framework(&framework) {
            proxy_checks.push((
                idx,
                vhost_proxy.primary_port,
                vhost_proxy.all_ports.len(),
                name.clone(),
                node_port.clone(),
            ));
        }

        results.push(Project {
            url: format!("https://{name}.test"),
            name,
            path: folder.to_string_lossy().to_string(),
            php_version,
            node_port,
            db,
            ssl: is_configured,
            framework,
            node_active: false,
            sub_framework,
            git_branch,
            has_git,
            size,
            created_at,
            php_config_mismatch,
            vhost_php_version,
            has_custom_vhost,
        });
    }

    if !proxy_checks.is_empty() {
        let probe_ports: Vec<u16> = proxy_checks
            .iter()
            .filter_map(|(_, primary, _, _, node_port)| {
                primary.or_else(|| node_port.parse::<u16>().ok())
            })
            .collect();
        let open_ports = platform::check_local_ports_open(&probe_ports);

        for (idx, primary, all_count, proj_name, node_port) in proxy_checks {
            let active = if let Some(p) = primary {
                open_ports.contains(&p)
                    || (all_count <= 1 && runner::is_tracked_pid_active(ws, &proj_name))
            } else {
                node_port
                    .parse::<u16>()
                    .map(|p| open_ports.contains(&p))
                    .unwrap_or(false)
                    || runner::is_tracked_pid_active(ws, &proj_name)
            };
            results[idx].node_active = active;
        }
    }

    results
}

fn read_folder_stats(folder: &Path) -> (String, String) {
    let created_at = fs::metadata(folder)
        .ok()
        .and_then(|m| m.created().or_else(|_| m.modified()).ok())
        .map(|t| {
            let dt: DateTime<Utc> = t.into();
            dt.to_rfc3339()
        })
        .unwrap_or_default();

    let mut total = 0u64;
    if let Ok(entries) = fs::read_dir(folder) {
        for e in entries.flatten() {
            if let Ok(meta) = e.metadata() {
                if meta.is_file() {
                    total = total.saturating_add(meta.len());
                }
            }
        }
    }

    let size = if total > 1024 * 1024 {
        format!("{:.1} MB+", total as f64 / (1024.0 * 1024.0))
    } else if total > 1024 {
        format!("{:.1} KB+", total as f64 / 1024.0)
    } else {
        format!("{total} B+")
    };

    (size, created_at)
}

fn is_valid_project_name(name: &str) -> bool {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed == "."
        || trimmed == ".."
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
    {
        return false;
    }
    !matches!(
        trimmed.to_lowercase().as_str(),
        "dashboard" | "webdevwin" | "phpmyadmin"
    )
}

pub fn line_has_host(line: &str, host: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return false;
    }
    trimmed
        .split_whitespace()
        .any(|token| token.eq_ignore_ascii_case(host))
}

fn remove_host_entry(hosts_file: &Path, subdomain: &str) -> Result<bool, String> {
    let Ok(raw) = fs::read_to_string(hosts_file) else {
        return Ok(false);
    };
    let line_ending = if raw.contains("\r\n") { "\r\n" } else { "\n" };
    let mut removed = false;
    let kept: Vec<&str> = raw
        .lines()
        .filter(|line| {
            if line_has_host(line, subdomain) {
                removed = true;
                false
            } else {
                true
            }
        })
        .collect();

    if !removed {
        return Ok(false);
    }

    let mut updated = kept.join(line_ending);
    if raw.ends_with('\n') {
        updated.push_str(line_ending);
    }

    if fs::write(hosts_file, updated.as_bytes()).is_ok() {
        return Ok(true);
    }

    // Elevated fallback for OS hosts file
    let tmp = std::env::temp_dir().join("webdevdock_hosts_del.tmp");
    fs::write(&tmp, updated.as_bytes())
        .map_err(|e| format!("Gagal membuat file hosts sementara: {e}"))?;

    #[cfg(target_os = "windows")]
    let elevated = {
        let tmp_esc = tmp.to_string_lossy().replace('\'', "''");
        let dst_esc = hosts_file.to_string_lossy().replace('\'', "''");
        let ps = format!("Copy-Item -Path '{tmp_esc}' -Destination '{dst_esc}' -Force");
        proc_util::run_powershell_elevated(&ps)
    };

    #[cfg(target_os = "linux")]
    let elevated = {
        let tmp_s = tmp.to_string_lossy().to_string();
        let dst_s = hosts_file.to_string_lossy().to_string();
        match proc_util::run_hidden_output(Path::new("pkexec"), &["cp", &tmp_s, &dst_s], None, None)
        {
            Ok((true, _, _)) => Ok(()),
            Ok((false, _, err)) => Err(err),
            Err(e) => Err(e),
        }
    };

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    let elevated: Result<(), String> = Err("Unsupported OS for elevated hosts write".to_string());

    let _ = fs::remove_file(&tmp);
    elevated.map(|()| true)
}

fn clear_readonly_recursive(path: &Path) {
    if let Ok(meta) = fs::symlink_metadata(path) {
        if meta.file_type().is_symlink() {
            return;
        }
        let mut perms = meta.permissions();
        if perms.readonly() {
            perms.set_readonly(false);
            let _ = fs::set_permissions(path, perms);
        }
        if meta.is_dir() {
            if let Ok(entries) = fs::read_dir(path) {
                for entry in entries.flatten() {
                    clear_readonly_recursive(&entry.path());
                }
            }
        }
    }
}

fn is_lock_error(err: &str) -> bool {
    let lower = err.to_lowercase();
    lower.contains("being used by another process")
        || lower.contains("access is denied")
        || lower.contains("permission denied")
        || lower.contains("directory is not empty")
        || lower.contains("sharing violation")
        || lower.contains("os error 5")
        || lower.contains("os error 32")
}

pub fn remove_dir_robust(project_path: &Path) -> Result<(), String> {
    if !project_path.exists() {
        return Ok(());
    }

    let mut last_err = String::new();
    for attempt in 0..5u64 {
        if attempt > 0 {
            clear_readonly_recursive(project_path);
            thread::sleep(Duration::from_millis(attempt * 250));
        }
        match fs::remove_dir_all(project_path) {
            Ok(()) => return Ok(()),
            Err(e) => {
                last_err = e.to_string();
                if !project_path.exists() {
                    return Ok(());
                }
                if attempt == 1 && is_lock_error(&last_err) {
                    proc_util::kill_processes_in_dir(project_path);
                }
            }
        }
    }

    // Windows fallback: cmd /c rmdir /s /q handles long paths & some stubborn attributes cleanly
    #[cfg(target_os = "windows")]
    {
        clear_readonly_recursive(project_path);
        let path_str = project_path.to_string_lossy().to_string();
        let _ = proc_util::run_hidden_output(
            Path::new("cmd.exe"),
            &["/c", "rmdir", "/s", "/q", &path_str],
            None,
            None,
        );
        if !project_path.exists() {
            return Ok(());
        }
    }

    if is_lock_error(&last_err) {
        return Err(format!(
            "Folder proyek '{}' masih dipakai oleh proses lain (misalnya VS Code, Terminal, atau File Explorer). Tutup aplikasi yang membuka folder tersebut lalu coba hapus lagi. ({last_err})",
            project_path.display()
        ));
    }

    Err(format!(
        "Gagal menghapus folder '{}': {last_err}",
        project_path.display()
    ))
}

/// Safely deletes a project: stops its processes & ports, removes Nginx vhost,
/// cleans up hosts entry and logs, deletes the folder, and reloads Nginx.
pub fn delete_project(ws: &WorkspacePaths, name: &str) -> ActionResult {
    let trimmed = name.trim();
    if !is_valid_project_name(trimmed) {
        return ActionResult {
            success: false,
            implemented: true,
            message: format!("Nama proyek tidak valid atau dilindungi: '{trimmed}'."),
        };
    }

    let settings = ws.load_settings();
    let active_www = ws.effective_www_dir(&settings);
    let project_path = active_www.join(trimmed);
    let conf_path = ws.sites_enabled_dir.join(format!("{trimmed}.conf"));
    let subdomain = format!("{trimmed}.test");

    if !project_path.exists() && !conf_path.exists() {
        return ActionResult {
            success: false,
            implemented: true,
            message: format!("Proyek '{trimmed}' tidak ditemukan."),
        };
    }

    // 1. Stop all managed processes, vhost ports, and any processes running inside project folder
    let _ = runner::stop_project(ws, trimmed, &project_path, "");
    if project_path.exists() {
        proc_util::kill_processes_in_dir(&project_path);
        thread::sleep(Duration::from_millis(200));
    }

    // 2. Remove Nginx vhost config BEFORE deleting folder (avoids broken SSL cert references)
    let mut notes = Vec::new();
    if conf_path.exists() {
        if let Err(e) = fs::remove_file(&conf_path) {
            return ActionResult {
                success: false,
                implemented: true,
                message: format!("Gagal menghapus konfigurasi vhost {}: {e}", conf_path.display()),
            };
        }
        notes.push("vhost dihapus");
    }

    // 3. Remove tracked PID and log files
    let _ = fs::remove_file(ws.legacy_pm2_dir.join("pids").join(format!("{trimmed}.json")));
    for log_dir in [ws.legacy_pm2_dir.join("logs"), ws.state_dir.join("logs")] {
        let _ = fs::remove_file(log_dir.join(format!("{trimmed}-out.log")));
        let _ = fs::remove_file(log_dir.join(format!("{trimmed}-error.log")));
    }

    // 4. Delete the project folder robustly (handles read-only .git pack files & retries)
    if project_path.exists() {
        if let Err(e) = remove_dir_robust(&project_path) {
            return ActionResult {
                success: false,
                implemented: true,
                message: e,
            };
        }
        notes.push("folder dihapus");
    }

    // 5. Remove subdomain entry from OS hosts file (non-fatal if UAC cancelled)
    match remove_host_entry(&ws.hosts_file, &subdomain) {
        Ok(true) => notes.push("hosts dibersihkan"),
        Ok(false) => {}
        Err(_) => notes.push("hosts perlu dibersihkan manual (izin Admin ditolak)"),
    }

    // 6. Reload Nginx so the deleted site is dropped immediately
    if nginx::is_nginx_process_running() {
        if nginx::test_config(ws).is_ok() {
            let _ = nginx::reload_nginx(ws);
            notes.push("Nginx direload");
        }
    }

    let detail = if notes.is_empty() {
        String::new()
    } else {
        format!(" ({})", notes.join(", "))
    };

    ActionResult {
        success: true,
        implemented: true,
        message: format!("Proyek '{trimmed}' berhasil dihapus{detail}."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn scans_real_www_projects_if_present() {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .expect("Local-Server root")
            .to_path_buf();
        let ws = WorkspacePaths::from_base_dir(base);
        let projects = scan_projects(&ws);
        assert!(!projects.is_empty(), "Expected projects in Local-Server/www");
        if let Some(kd) = projects.iter().find(|p| p.name == "kelas-digital") {
            assert!(
                kd.has_custom_vhost,
                "kelas-digital multi-upstream vhost should be flagged as custom"
            );
            assert_eq!(
                kd.node_port, "6612",
                "kelas-digital primary port should reflect location / proxy_pass 6612"
            );
        }
    }

    #[test]
    fn extracts_multi_upstream_vhost_ports() {
        let conf = r#"
server {
    listen 443 ssl;
    location /api/ {
        proxy_pass http://127.0.0.1:6611;
    }
    location /admin/ {
        proxy_pass http://127.0.0.1:6613;
    }
    location /cbt/ {
        proxy_pass http://127.0.0.1:6614;
    }
    location / {
        proxy_pass http://127.0.0.1:6612;
    }
}
"#;
        let info = extract_vhost_proxy_info(conf);
        assert_eq!(info.primary_port, Some(6612));
        assert_eq!(info.all_ports, vec![6611, 6613, 6614, 6612]);
    }

    #[test]
    fn line_has_host_matches_exact_token_only() {
        assert!(line_has_host("127.0.0.1 presensi.test", "presensi.test"));
        assert!(!line_has_host("127.0.0.1 presensi-geo.test", "presensi.test"));
        assert!(!line_has_host("# 127.0.0.1 presensi.test", "presensi.test"));
    }

    #[test]
    fn removes_dir_with_readonly_git_pack_files() {
        let tmp = std::env::temp_dir().join(format!(
            "webdevdock_del_test_{}",
            std::process::id()
        ));
        let pack_dir = tmp.join(".git").join("objects").join("pack");
        fs::create_dir_all(&pack_dir).unwrap();
        let pack_file = pack_dir.join("pack-test.idx");
        fs::write(&pack_file, b"readonly-data").unwrap();
        let mut perms = fs::metadata(&pack_file).unwrap().permissions();
        perms.set_readonly(true);
        fs::set_permissions(&pack_file, perms).unwrap();

        remove_dir_robust(&tmp).expect("remove_dir_robust should remove readonly files");
        assert!(!tmp.exists());
    }

    #[test]
    fn deletes_temp_project_and_vhost_cleanly() {
        let root = std::env::temp_dir().join(format!(
            "webdevdock_ws_del_{}",
            std::process::id()
        ));
        let www = root.join("www");
        let sites = root.join("nginx").join("conf").join("sites-enabled");
        let proj = www.join("demo-react-del");
        fs::create_dir_all(proj.join(".git").join("objects")).unwrap();
        fs::create_dir_all(&sites).unwrap();
        fs::write(proj.join("index.html"), b"<h1>hello</h1>").unwrap();
        let ro_file = proj.join(".git").join("objects").join("pack.idx");
        fs::write(&ro_file, b"ro").unwrap();
        let mut perms = fs::metadata(&ro_file).unwrap().permissions();
        perms.set_readonly(true);
        fs::set_permissions(&ro_file, perms).unwrap();

        let conf = sites.join("demo-react-del.conf");
        fs::write(&conf, b"server { server_name demo-react-del.test; }").unwrap();

        let hosts = root.join("hosts.tmp");
        fs::write(
            &hosts,
            b"127.0.0.1 localhost\n127.0.0.1 demo-react-del.test\n127.0.0.1 demo-react-del-2.test\n",
        )
        .unwrap();

        let mut ws = WorkspacePaths::from_base_dir(root.clone());
        ws.hosts_file = hosts.clone();

        let res = delete_project(&ws, "demo-react-del");
        assert!(res.success, "delete_project should succeed: {}", res.message);
        assert!(!proj.exists(), "project folder should be deleted");
        assert!(!conf.exists(), "vhost conf should be deleted");
        let hosts_after = fs::read_to_string(&hosts).unwrap();
        assert!(!hosts_after.contains("127.0.0.1 demo-react-del.test"));
        assert!(hosts_after.contains("127.0.0.1 demo-react-del-2.test"));

        let _ = fs::remove_dir_all(&root);
    }
}
