use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::models::{
    AllDbCredentials, DbCredentials, DbPortSettings, OsBinaryPaths, SettingsV2, StartupPreferences,
    UiPreferences, WorkspaceInfo,
};
use crate::platform;

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct WorkspacePaths {
    pub base_dir: PathBuf,
    pub www_dir: PathBuf,
    pub nginx_dir: PathBuf,
    pub sites_enabled_dir: PathBuf,
    pub php_dir: PathBuf,
    pub bin_dir: PathBuf,
    pub ca_dir: PathBuf,
    pub state_dir: PathBuf,
    pub legacy_pm2_dir: PathBuf,
    pub hosts_file: PathBuf,
    pub settings_file: PathBuf,
    pub legacy_settings_file: PathBuf,
    pub portable_mode: String,
}

fn is_local_server_root(dir: &Path) -> bool {
    (dir.join("www").is_dir() && (dir.join("nginx").is_dir() || dir.join("runtime").is_dir()))
        || (dir.join("nginx").is_dir() && dir.join("php").is_dir())
}

fn find_bundled_runtime_root(exe_dir: &Path) -> Option<PathBuf> {
    let os_id = platform::current().os_id();
    let candidates = [
        exe_dir.join("bundle-runtime").join(os_id),
        exe_dir.join("resources").join("bundle-runtime").join(os_id),
        exe_dir
            .parent()
            .map(|p| p.join("lib").join("WebDevDock").join("bundle-runtime").join(os_id))
            .unwrap_or_default(),
    ];
    for cand in candidates {
        if !cand.as_os_str().is_empty() && cand.join("nginx").is_dir() {
            let _ = fs::create_dir_all(cand.join("www"));
            let _ = fs::create_dir_all(cand.join("config"));
            let _ = fs::create_dir_all(cand.join("nginx").join("logs"));
            let _ = fs::create_dir_all(cand.join("nginx").join("temp"));
            let _ = fs::create_dir_all(cand.join("nginx").join("conf").join("sites-enabled"));
            return Some(cand);
        }
    }
    None
}

fn find_base_dir_from(start: &Path) -> Option<PathBuf> {
    let mut cursor = Some(start);
    for _ in 0..8 {
        if let Some(dir) = cursor {
            if is_local_server_root(dir) {
                return Some(dir.to_path_buf());
            }
            cursor = dir.parent();
        } else {
            break;
        }
    }
    None
}

impl WorkspacePaths {
    pub fn detect() -> Self {
        let base_dir = Self::detect_base_dir();
        Self::from_base_dir(base_dir)
    }

    pub fn detect_base_dir() -> PathBuf {
        for key in ["WEBDEV_BASE_DIR", "WEBDEVDOCK_BASE_DIR", "WEBDEVWIN_BASE_DIR"] {
            if let Ok(val) = env::var(key) {
                let trimmed = val.trim();
                if !trimmed.is_empty() {
                    return PathBuf::from(trimmed);
                }
            }
        }

        if let Ok(exe) = env::current_exe() {
            if let Some(exe_dir) = exe.parent() {
                if let Some(found) = find_base_dir_from(exe_dir) {
                    return found;
                }
                if let Some(bundled) = find_bundled_runtime_root(exe_dir) {
                    return bundled;
                }
            }
        }

        if let Ok(cwd) = env::current_dir() {
            if let Some(found) = find_base_dir_from(&cwd) {
                return found;
            }
            return cwd;
        }

        PathBuf::from(".")
    }

    pub fn from_base_dir(base_dir: PathBuf) -> Self {
        let os_id = platform::current().os_id();
        let runtime_os_dir = base_dir.join("runtime").join(os_id);
        let runtime_isolated = runtime_os_dir.is_dir();

        let nginx_dir = if runtime_os_dir.join("nginx").is_dir() {
            runtime_os_dir.join("nginx")
        } else {
            base_dir.join("nginx")
        };

        let sites_enabled_dir = {
            let shared = base_dir.join("nginx").join("conf").join("sites-enabled");
            if shared.is_dir() {
                shared
            } else {
                nginx_dir.join("conf").join("sites-enabled")
            }
        };

        let php_dir = if runtime_os_dir.join("php").is_dir() {
            runtime_os_dir.join("php")
        } else {
            base_dir.join("php")
        };

        let bin_dir = if runtime_os_dir.join("bin").is_dir() {
            runtime_os_dir.join("bin")
        } else {
            base_dir.join("bin")
        };

        let state_dir = base_dir.join("runtime").join("state");
        let legacy_pm2_dir = base_dir.join(".pm2");
        let settings_file = base_dir.join("config").join("webdevdock-settings.json");
        let legacy_settings_file = base_dir.join("webdevwin").join("settings.json");

        Self {
            www_dir: base_dir.join("www"),
            nginx_dir,
            sites_enabled_dir,
            php_dir,
            bin_dir,
            ca_dir: base_dir.join("ssl-ca"),
            state_dir,
            legacy_pm2_dir,
            hosts_file: platform::current().hosts_file_path(),
            settings_file,
            legacy_settings_file,
            portable_mode: if runtime_isolated {
                "runtime-isolated".to_string()
            } else {
                "legacy-drop-in".to_string()
            },
            base_dir,
        }
    }

    pub fn effective_www_dir(&self, settings: &SettingsV2) -> PathBuf {
        let custom = settings.www_dir.trim();
        if !custom.is_empty() {
            let p = PathBuf::from(custom);
            if p.is_dir() {
                return p;
            }
        }
        self.www_dir.clone()
    }

    pub fn to_workspace_info(&self, settings: &SettingsV2, project_count: usize) -> WorkspaceInfo {
        let active_settings = if self.settings_file.exists() {
            &self.settings_file
        } else {
            &self.legacy_settings_file
        };
        let active_www = self.effective_www_dir(settings);
        WorkspaceInfo {
            app_name: "WebDevDock".to_string(),
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            os_id: platform::current().os_id().to_string(),
            base_dir: self.base_dir.to_string_lossy().to_string(),
            www_dir: active_www.to_string_lossy().to_string(),
            nginx_dir: self.nginx_dir.to_string_lossy().to_string(),
            sites_enabled_dir: self.sites_enabled_dir.to_string_lossy().to_string(),
            php_dir: self.php_dir.to_string_lossy().to_string(),
            bin_dir: self.bin_dir.to_string_lossy().to_string(),
            ca_dir: self.ca_dir.to_string_lossy().to_string(),
            hosts_file: self.hosts_file.to_string_lossy().to_string(),
            settings_file: active_settings.to_string_lossy().to_string(),
            portable_mode: self.portable_mode.clone(),
            project_count,
        }
    }

    pub fn load_settings(&self) -> SettingsV2 {
        if let Ok(raw) = fs::read_to_string(&self.settings_file) {
            if let Ok(parsed) = serde_json::from_str::<SettingsV2>(&raw) {
                return parsed;
            }
        }

        // Auto-migrate read from legacy webdevwin/settings.json (v1).
        // Note: Intentionally keep `disable_metrics = false` on initial migration
        // because WebDevDock uses native Rust sysinfo metrics with near-zero overhead.
        let mut settings = default_settings_v2();
        if let Ok(raw) = fs::read_to_string(&self.legacy_settings_file) {
            if let Ok(v1) = serde_json::from_str::<serde_json::Value>(&raw) {
                if let Some(url) = v1.get("phpmyadmin_url").and_then(|v| v.as_str()) {
                    settings.phpmyadmin_url = url.to_string();
                }
                if let Some(s) = v1.get("navicat").and_then(|v| v.as_str()) {
                    settings.windows.navicat = s.to_string();
                }
                if let Some(s) = v1.get("compass").and_then(|v| v.as_str()) {
                    settings.windows.compass = s.to_string();
                }
                if let Some(s) = v1.get("dbeaver").and_then(|v| v.as_str()) {
                    settings.windows.dbeaver = s.to_string();
                }
                if let Some(s) = v1.get("mysql_bin").and_then(|v| v.as_str()) {
                    settings.windows.mysql_bin = s.to_string();
                }
                if let Some(s) = v1.get("pgsql_bin").and_then(|v| v.as_str()) {
                    settings.windows.pgsql_bin = s.to_string();
                }
                if let Some(s) = v1.get("mongodb_bin").and_then(|v| v.as_str()) {
                    settings.windows.mongodb_bin = s.to_string();
                }
                if let Some(db_set) = v1.get("dbSettings") {
                    if let Some(p) = db_set.get("mysql_port").and_then(|v| v.as_u64()) {
                        settings.db_settings.mysql_port = p as u16;
                    }
                    if let Some(p) = db_set.get("pgsql_port").and_then(|v| v.as_u64()) {
                        settings.db_settings.pgsql_port = p as u16;
                    }
                    if let Some(p) = db_set.get("mongodb_port").and_then(|v| v.as_u64()) {
                        settings.db_settings.mongodb_port = p as u16;
                    }
                }
                if let Some(creds) = v1.get("dbCredentials") {
                    apply_legacy_cred(creds.get("mysql"), &mut settings.db_credentials.mysql);
                    apply_legacy_cred(creds.get("pgsql"), &mut settings.db_credentials.pgsql);
                    apply_legacy_cred(creds.get("mongodb"), &mut settings.db_credentials.mongodb);
                }
            }
        }
        settings
    }

    pub fn save_settings(&self, settings: &SettingsV2) -> Result<(), String> {
        if let Some(parent) = self.settings_file.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Failed creating config dir: {e}"))?;
        }
        let body = serde_json::to_string_pretty(settings)
            .map_err(|e| format!("Failed serializing settings: {e}"))?;
        fs::write(&self.settings_file, body)
            .map_err(|e| format!("Failed writing {}: {e}", self.settings_file.display()))
    }
}

fn apply_legacy_cred(src: Option<&serde_json::Value>, dst: &mut DbCredentials) {
    if let Some(obj) = src {
        if let Some(h) = obj.get("host").and_then(|v| v.as_str()) {
            dst.host = h.to_string();
        }
        if let Some(u) = obj.get("user").and_then(|v| v.as_str()) {
            dst.user = u.to_string();
        }
        if let Some(p) = obj.get("pass").and_then(|v| v.as_str()) {
            dst.pass = p.to_string();
        }
    }
}

pub fn default_settings_v2() -> SettingsV2 {
    SettingsV2 {
        schema_version: 2,
        phpmyadmin_url: "https://phpmyadmin.test".to_string(),
        disable_metrics: false,
        www_dir: String::new(),
        db_settings: DbPortSettings {
            mysql_port: 3306,
            pgsql_port: 5432,
            mongodb_port: 27017,
        },
        db_credentials: AllDbCredentials {
            mysql: DbCredentials {
                host: "127.0.0.1".to_string(),
                user: "root".to_string(),
                pass: String::new(),
            },
            pgsql: DbCredentials {
                host: "127.0.0.1".to_string(),
                user: "postgres".to_string(),
                pass: String::new(),
            },
            mongodb: DbCredentials {
                host: "127.0.0.1".to_string(),
                user: String::new(),
                pass: String::new(),
            },
        },
        windows: OsBinaryPaths {
            navicat: r"C:\Program Files\PremiumSoft\Navicat Premium 16\navicat.exe".to_string(),
            compass: String::new(),
            dbeaver: r"C:\Program Files\DBeaver\dbeaver.exe".to_string(),
            mysql_bin: r"C:\Program Files\MySQL\MySQL Server 8.0\bin\mysql.exe".to_string(),
            pgsql_bin: r"C:\Program Files\PostgreSQL\16\bin\psql.exe".to_string(),
            mongodb_bin: "mongosh".to_string(),
        },
        linux: OsBinaryPaths {
            navicat: "navicat".to_string(),
            compass: "mongodb-compass".to_string(),
            dbeaver: "dbeaver".to_string(),
            mysql_bin: "mysql".to_string(),
            pgsql_bin: "psql".to_string(),
            mongodb_bin: "mongosh".to_string(),
        },
        ui: UiPreferences::default(),
        startup: StartupPreferences::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_drop_in_local_server_layout() {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .expect("parent Local-Server dir")
            .to_path_buf();
        let ws = WorkspacePaths::from_base_dir(base.clone());
        assert_eq!(ws.base_dir, base);
        assert!(ws.www_dir.ends_with("www"));
        assert!(ws.ca_dir.ends_with("ssl-ca"));
    }

    #[test]
    fn resolves_custom_www_dir_when_valid() {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .expect("parent Local-Server dir")
            .to_path_buf();
        let ws = WorkspacePaths::from_base_dir(base.clone());
        let mut settings = default_settings_v2();
        assert_eq!(ws.effective_www_dir(&settings), ws.www_dir);

        settings.www_dir = base.to_string_lossy().to_string();
        assert_eq!(ws.effective_www_dir(&settings), base);

        settings.www_dir = base.join("__nonexistent_dir__").to_string_lossy().to_string();
        assert_eq!(ws.effective_www_dir(&settings), ws.www_dir);
    }
}
