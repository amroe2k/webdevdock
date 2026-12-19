use std::collections::BTreeSet;

use crate::config::WorkspacePaths;
use crate::core::{nginx, php, projects, ssl};
use crate::models::{ActionResult, SettingsV2};
use crate::platform;

pub const KNOWN_PHP_VERSIONS: [&str; 6] = ["7.4", "8.0", "8.1", "8.2", "8.3", "8.4"];

/// Normalizes inputs like "83", "8.3", "PHP 8.3", "74" into dotted form ("8.3", "7.4")
/// if it matches a known supported PHP version.
pub fn normalize_php_dotted(raw: &str) -> Option<String> {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() < 2 {
        return None;
    }
    let dotted = format!("{}.{}", &digits[0..1], &digits[1..2]);
    if KNOWN_PHP_VERSIONS.contains(&dotted.as_str()) {
        Some(dotted)
    } else {
        None
    }
}

fn php_port(version: &str) -> Option<u16> {
    let digits: String = version.chars().filter(|c| c.is_ascii_digit()).collect();
    format!("90{digits}").parse::<u16>().ok()
}

/// Scans projects in the active WWW directory plus phpMyAdmin (PHP 8.2)
/// to determine the minimal set of installed PHP FastCGI versions needed.
pub fn detect_smart_php_versions(ws: &WorkspacePaths, settings: &SettingsV2) -> Vec<String> {
    let mut selected = BTreeSet::new();
    let active_www = ws.effective_www_dir(settings);

    for project in projects::scan_projects_in(ws, &active_www) {
        for cand in [project.php_version.as_str(), project.vhost_php_version.as_str()] {
            if let Some(ver) = normalize_php_dotted(cand) {
                if php::is_php_installed(ws, &ver) {
                    selected.insert(ver);
                }
            }
        }
    }

    // phpMyAdmin relies on PHP 8.2 (port 9082) in bundled & drop-in setups
    let has_phpmyadmin = active_www.join("phpmyadmin").is_dir()
        || ws.www_dir.join("phpmyadmin").is_dir()
        || ws.sites_enabled_dir.join("phpmyadmin.conf").is_file();
    if has_phpmyadmin && php::is_php_installed(ws, "8.2") {
        selected.insert("8.2".to_string());
    }

    // Fallback for a brand-new empty www/ folder: start one sensible default version
    if selected.is_empty() {
        for preferred in ["8.3", "8.2", "8.4", "8.1", "8.0", "7.4"] {
            if php::is_php_installed(ws, preferred) {
                selected.insert(preferred.to_string());
                break;
            }
        }
    }

    selected.into_iter().collect()
}

/// Resolves which PHP FastCGI versions should be started according to user startup preferences.
pub fn resolve_target_php_versions(ws: &WorkspacePaths, settings: &SettingsV2) -> Vec<String> {
    match settings.startup.auto_start_php_mode.as_str() {
        "all" => KNOWN_PHP_VERSIONS
            .iter()
            .filter(|v| php::is_php_installed(ws, v))
            .map(|v| (*v).to_string())
            .collect(),
        "custom" => {
            let mut set = BTreeSet::new();
            for raw in &settings.startup.auto_start_php_versions {
                if let Some(ver) = normalize_php_dotted(raw) {
                    if php::is_php_installed(ws, &ver) {
                        set.insert(ver);
                    }
                }
            }
            set.into_iter().collect()
        }
        _ => detect_smart_php_versions(ws, settings),
    }
}

/// Starts PHP FastCGI (target versions) and/or Nginx in one coordinated operation.
pub fn start_stack(
    ws: &WorkspacePaths,
    settings: &SettingsV2,
    start_nginx_flag: bool,
    start_php_flag: bool,
) -> ActionResult {
    // Self-heal missing/in-www SSL certificates and sweep orphan vhosts first
    let _ = ssl::ensure_all_vhost_ssl_certs(ws);

    let mut started_php = Vec::new();
    let mut already_php = Vec::new();
    let mut errors = Vec::new();

    if start_php_flag {
        let targets = resolve_target_php_versions(ws, settings);
        for ver in targets {
            let port_open = php_port(&ver)
                .map(platform::is_local_port_open)
                .unwrap_or(false);
            if port_open {
                already_php.push(ver);
                continue;
            }
            match php::start_php(ws, &ver) {
                Ok(_) => started_php.push(ver),
                Err(e) => errors.push(format!("PHP {ver}: {e}")),
            }
        }
    }

    let mut nginx_summary = None;
    if start_nginx_flag {
        if nginx::is_nginx_process_running() {
            nginx_summary = Some("Nginx (sudah aktif)");
        } else {
            match nginx::start_nginx(ws) {
                Ok(_) => nginx_summary = Some("Nginx aktif"),
                Err(e) => errors.push(format!("Nginx: {e}")),
            }
        }
    }

    let mut parts = Vec::new();
    if let Some(n) = nginx_summary {
        parts.push(n.to_string());
    }
    if !started_php.is_empty() {
        parts.push(format!("PHP {} dinyalakan", started_php.join(", ")));
    }
    if !already_php.is_empty() {
        parts.push(format!("PHP {} sudah aktif", already_php.join(", ")));
    }

    if errors.is_empty() {
        let message = if parts.is_empty() {
            "Tidak ada layanan yang perlu dijalankan.".to_string()
        } else {
            format!("{}.", parts.join(" • "))
        };
        ActionResult {
            success: true,
            implemented: true,
            message,
        }
    } else {
        let prefix = if parts.is_empty() {
            String::new()
        } else {
            format!("{}. ", parts.join(" • "))
        };
        ActionResult {
            success: false,
            implemented: true,
            message: format!("{prefix}Sebagian gagal: {}", errors.join(" | ")),
        }
    }
}

/// Stops Nginx and all currently active PHP FastCGI instances.
pub fn stop_stack(ws: &WorkspacePaths) -> ActionResult {
    let mut stopped_parts = Vec::new();
    let mut errors = Vec::new();

    if nginx::is_nginx_process_running() {
        match nginx::stop_nginx(ws) {
            Ok(_) => stopped_parts.push("Nginx dihentikan".to_string()),
            Err(e) => errors.push(format!("Nginx: {e}")),
        }
    }

    let mut stopped_php = Vec::new();
    for ver in KNOWN_PHP_VERSIONS {
        let active = php_port(ver)
            .map(platform::is_local_port_open)
            .unwrap_or(false);
        if active {
            match php::stop_php(ws, ver) {
                Ok(_) => stopped_php.push(ver.to_string()),
                Err(e) => errors.push(format!("PHP {ver}: {e}")),
            }
        }
    }

    if !stopped_php.is_empty() {
        stopped_parts.push(format!("PHP {} dihentikan", stopped_php.join(", ")));
    }

    if errors.is_empty() {
        let message = if stopped_parts.is_empty() {
            "Nginx dan semua PHP FastCGI sudah berhenti.".to_string()
        } else {
            format!("{}.", stopped_parts.join(" • "))
        };
        ActionResult {
            success: true,
            implemented: true,
            message,
        }
    } else {
        let prefix = if stopped_parts.is_empty() {
            String::new()
        } else {
            format!("{}. ", stopped_parts.join(" • "))
        };
        ActionResult {
            success: false,
            implemented: true,
            message: format!("{prefix}Sebagian gagal dihentikan: {}", errors.join(" | ")),
        }
    }
}

/// Invoked once on WebDevDock launch according to `settings.startup`.
pub fn run_startup_autostart(ws: &WorkspacePaths) -> Option<ActionResult> {
    let settings = ws.load_settings();
    if !settings.startup.auto_start_nginx && !settings.startup.auto_start_php {
        return None;
    }
    Some(start_stack(
        ws,
        &settings,
        settings.startup.auto_start_nginx,
        settings.startup.auto_start_php,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn normalizes_php_versions_correctly() {
        assert_eq!(normalize_php_dotted("83"), Some("8.3".to_string()));
        assert_eq!(normalize_php_dotted("8.2"), Some("8.2".to_string()));
        assert_eq!(normalize_php_dotted("74"), Some("7.4".to_string()));
        assert_eq!(normalize_php_dotted("none"), None);
        assert_eq!(normalize_php_dotted(""), None);
    }

    #[test]
    fn detects_smart_php_versions_including_phpmyadmin_82() {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .expect("Local-Server root")
            .to_path_buf();
        let ws = WorkspacePaths::from_base_dir(base);
        let settings = ws.load_settings();
        let detected = detect_smart_php_versions(&ws, &settings);
        assert!(
            !detected.is_empty(),
            "Smart detection should pick at least one installed PHP version"
        );
        if ws.www_dir.join("phpmyadmin").is_dir() && php::is_php_installed(&ws, "8.2") {
            assert!(
                detected.contains(&"8.2".to_string()),
                "Smart detection should include PHP 8.2 when phpMyAdmin is present, got: {detected:?}"
            );
        }
    }
}
