use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tauri::State;

use crate::config::WorkspacePaths;
use crate::core::metrics::MetricsCollector;
use crate::core::projects;
use crate::models::{
    ActionResult, DbCreateResult, DbCredentials, FileReadResult, FullSystemStatus, Project,
    ProjectLogs, SettingsV2, WorkspaceInfo,
};
use crate::platform;

pub struct AppState {
    pub workspace: WorkspacePaths,
    pub metrics: Arc<Mutex<MetricsCollector>>,
    pub startup_notice: Mutex<Option<ActionResult>>,
}

fn tail_lines(path: &Path, count: usize) -> Result<String, String> {
    let raw = fs::read_to_string(path).map_err(|e| format!("Failed reading {}: {e}", path.display()))?;
    let lines: Vec<&str> = raw.lines().collect();
    let start = lines.len().saturating_sub(count);
    Ok(lines[start..].join("\n"))
}

fn resolve_config_path(ws: &WorkspacePaths, file_type: &str, name: Option<&str>) -> Result<PathBuf, String> {
    match file_type {
        "hosts" => Ok(ws.hosts_file.clone()),
        "vhost" => {
            let n = name.filter(|s| !s.trim().is_empty()).ok_or("Missing vhost project name")?;
            Ok(ws.sites_enabled_dir.join(format!("{n}.conf")))
        }
        "php_ini" => {
            let n = name.filter(|s| !s.trim().is_empty()).ok_or("Missing PHP version")?;
            let digits: String = n.chars().filter(|c| c.is_ascii_digit()).collect();
            Ok(ws.php_dir.join(format!("php{digits}")).join("php.ini"))
        }
        _ => Err(format!("Invalid file type: {file_type}")),
    }
}

#[tauri::command]
pub async fn get_workspace_info(state: State<'_, AppState>) -> Result<WorkspaceInfo, String> {
    let ws = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let settings = ws.load_settings();
        let active_www = ws.effective_www_dir(&settings);
        let count = fs::read_dir(&active_www)
            .map(|entries| {
                entries
                    .filter_map(|e| e.ok())
                    .filter(|e| {
                        let name = e.file_name().to_string_lossy().to_string();
                        e.file_type().map(|t| t.is_dir()).unwrap_or(false)
                            && !name.starts_with('.')
                            && !matches!(name.as_str(), "dashboard" | "webdevwin" | "phpmyadmin")
                    })
                    .count()
            })
            .unwrap_or(0);
        ws.to_workspace_info(&settings, count)
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))
}

#[tauri::command]
pub async fn get_system_status(state: State<'_, AppState>) -> Result<FullSystemStatus, String> {
    let ws = state.workspace.clone();
    let metrics = Arc::clone(&state.metrics);
    tauri::async_runtime::spawn_blocking(move || {
        let settings = ws.load_settings();
        let mut collector = metrics
            .lock()
            .map_err(|_| "Metrics state lock poisoned".to_string())?;
        Ok(collector.collect(&ws, settings.disable_metrics))
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))?
}

#[tauri::command]
pub async fn list_projects(state: State<'_, AppState>) -> Result<Vec<Project>, String> {
    let ws = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || projects::scan_projects(&ws))
        .await
        .map_err(|e| format!("Task join error: {e}"))
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<SettingsV2, String> {
    let ws = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || ws.load_settings())
        .await
        .map_err(|e| format!("Task join error: {e}"))
}

#[tauri::command]
pub async fn save_settings(
    state: State<'_, AppState>,
    settings: SettingsV2,
) -> Result<ActionResult, String> {
    let ws = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let custom_www = settings.www_dir.trim();
        if !custom_www.is_empty() && !Path::new(custom_www).is_dir() {
            return ActionResult {
                success: false,
                implemented: true,
                message: format!(
                    "Folder WWW tidak ditemukan: \"{custom_www}\". Pilih folder yang valid."
                ),
            };
        }

        match ws.save_settings(&settings) {
            Ok(()) => ActionResult {
                success: true,
                implemented: true,
                message: format!("Disimpan ke {}", ws.settings_file.to_string_lossy()),
            },
            Err(e) => ActionResult {
                success: false,
                implemented: true,
                message: e,
            },
        }
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))
}

#[tauri::command]
pub fn read_config_file(
    state: State<'_, AppState>,
    file_type: String,
    name: Option<String>,
) -> Result<FileReadResult, String> {
    let path = resolve_config_path(&state.workspace, &file_type, name.as_deref())?;
    let content = fs::read_to_string(&path)
        .map_err(|e| format!("Failed to read file {}: {e}", path.display()))?;
    Ok(FileReadResult {
        content,
        path: path.to_string_lossy().to_string(),
    })
}

#[tauri::command]
pub async fn write_config_file(
    state: State<'_, AppState>,
    file_type: String,
    name: Option<String>,
    content: String,
) -> Result<ActionResult, String> {
    let ws = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let path = match resolve_config_path(&ws, &file_type, name.as_deref()) {
            Ok(p) => p,
            Err(e) => {
                return ActionResult {
                    success: false,
                    implemented: true,
                    message: e,
                }
            }
        };

        let previous = if file_type == "vhost" {
            fs::read(&path).ok()
        } else {
            None
        };

        if let Err(e) = fs::write(&path, content.as_bytes()) {
            // Elevated fallback when writing OS hosts file without Admin/root
            if file_type == "hosts" {
                let tmp = std::env::temp_dir().join("webdevdock_hosts.tmp");
                if fs::write(&tmp, content.as_bytes()).is_ok() {
                    #[cfg(target_os = "windows")]
                    {
                        let tmp_esc = tmp.to_string_lossy().replace('\'', "''");
                        let dst_esc = path.to_string_lossy().replace('\'', "''");
                        let ps = format!("Copy-Item -Path '{tmp_esc}' -Destination '{dst_esc}' -Force");
                        if crate::core::proc_util::run_powershell_elevated(&ps).is_ok() {
                            let _ = fs::remove_file(&tmp);
                            return ActionResult {
                                success: true,
                                implemented: true,
                                message: format!(
                                    "Berhasil menyimpan {} (Administrator).",
                                    path.display()
                                ),
                            };
                        }
                    }
                    #[cfg(target_os = "linux")]
                    {
                        let tmp_s = tmp.to_string_lossy().to_string();
                        let dst_s = path.to_string_lossy().to_string();
                        if let Ok((true, _, _)) = crate::core::proc_util::run_hidden_output(
                            Path::new("pkexec"),
                            &["cp", &tmp_s, &dst_s],
                            None,
                            None,
                        ) {
                            let _ = fs::remove_file(&tmp);
                            return ActionResult {
                                success: true,
                                implemented: true,
                                message: format!("Berhasil menyimpan {} (pkexec).", path.display()),
                            };
                        }
                    }
                    let _ = fs::remove_file(&tmp);
                }
            }
            return ActionResult {
                success: false,
                implemented: true,
                message: format!("Gagal menyimpan {}: {e}", path.display()),
            };
        }

        if file_type == "vhost" {
            if let Err(val_err) = crate::core::nginx::test_config(&ws) {
                // Atomic rollback
                if let Some(old) = previous {
                    let _ = fs::write(&path, old);
                } else {
                    let _ = fs::remove_file(&path);
                }
                return ActionResult {
                    success: false,
                    implemented: true,
                    message: val_err,
                };
            }
            if crate::core::nginx::is_nginx_process_running() {
                if let Err(rel_err) = crate::core::nginx::reload_nginx(&ws) {
                    return ActionResult {
                        success: false,
                        implemented: true,
                        message: format!("File tersimpan, namun gagal reload Nginx: {rel_err}"),
                    };
                }
            }
        }

        ActionResult {
            success: true,
            implemented: true,
            message: format!("Berhasil menyimpan {}.", path.display()),
        }
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))
}

#[tauri::command]
pub fn get_nginx_logs(state: State<'_, AppState>, log_type: String) -> String {
    let logs_dir = state.workspace.nginx_dir.join("logs");
    let path = match log_type.as_str() {
        "nginx_access" => logs_dir.join("access.log"),
        _ => logs_dir.join("error.log"),
    };
    match tail_lines(&path, 100) {
        Ok(text) if !text.trim().is_empty() => text,
        Ok(_) => format!("Log file at {} is currently empty.", path.display()),
        Err(_) => format!("Logs currently empty or unreadable at {}", path.display()),
    }
}

#[tauri::command]
pub fn get_project_logs(state: State<'_, AppState>, name: String) -> ProjectLogs {
    let candidates = [
        state.workspace.state_dir.join("logs"),
        state.workspace.legacy_pm2_dir.join("logs"),
    ];
    let mut out_text = String::new();
    let mut err_text = String::new();
    for dir in &candidates {
        let out_p = dir.join(format!("{name}-out.log"));
        let err_p = dir.join(format!("{name}-error.log"));
        if out_text.is_empty() && out_p.exists() {
            out_text = tail_lines(&out_p, 100).unwrap_or_default();
        }
        if err_text.is_empty() && err_p.exists() {
            err_text = tail_lines(&err_p, 100).unwrap_or_default();
        }
    }
    ProjectLogs {
        output: out_text,
        error: err_text,
    }
}

#[tauri::command]
pub fn open_folder(state: State<'_, AppState>, target: String) -> ActionResult {
    let settings = state.workspace.load_settings();
    let path: PathBuf = match target.as_str() {
        "www" => state.workspace.effective_www_dir(&settings),
        "nginx" => state.workspace.nginx_dir.clone(),
        "ssl-ca" => state.workspace.ca_dir.clone(),
        "php" => state.workspace.php_dir.clone(),
        "bin" => state.workspace.bin_dir.clone(),
        other => {
            let p = PathBuf::from(other);
            if p.is_absolute() {
                p
            } else {
                state.workspace.base_dir.join(p)
            }
        }
    };

    match platform::current().open_path(&path) {
        Ok(()) => ActionResult {
            success: true,
            implemented: true,
            message: format!("Opened {}", path.display()),
        },
        Err(e) => ActionResult {
            success: false,
            implemented: true,
            message: e,
        },
    }
}

#[tauri::command]
pub fn open_url(url: String) -> ActionResult {
    match platform::current().open_url(&url) {
        Ok(()) => ActionResult {
            success: true,
            implemented: true,
            message: format!("Opened {url}"),
        },
        Err(e) => ActionResult {
            success: false,
            implemented: true,
            message: e,
        },
    }
}

#[tauri::command]
pub fn open_app(state: State<'_, AppState>, app_name: String) -> ActionResult {
    let settings = state.workspace.load_settings();
    let profile = if platform::current().os_id() == "linux" {
        &settings.linux
    } else {
        &settings.windows
    };
    let configured = match app_name.as_str() {
        "navicat" => &profile.navicat,
        "compass" => &profile.compass,
        "dbeaver" => &profile.dbeaver,
        _ => {
            return ActionResult {
                success: false,
                implemented: true,
                message: format!("Unknown application: {app_name}"),
            }
        }
    };

    let trimmed = configured.trim();
    if trimmed.is_empty() {
        return ActionResult {
            success: false,
            implemented: true,
            message: format!("Path untuk {app_name} belum dikonfigurasi di System Settings."),
        };
    }

    let p = Path::new(trimmed);
    if (trimmed.contains('\\') || trimmed.contains('/')) && !p.exists() {
        return ActionResult {
            success: false,
            implemented: true,
            message: format!("File tidak ditemukan: \"{trimmed}\". Periksa System Settings."),
        };
    }

    match platform::current().launch_app(trimmed) {
        Ok(()) => ActionResult {
            success: true,
            implemented: true,
            message: format!("{app_name} launched."),
        },
        Err(e) => ActionResult {
            success: false,
            implemented: true,
            message: e,
        },
    }
}

#[tauri::command]
pub async fn open_system_tool(kind: String) -> Result<ActionResult, String> {
    tauri::async_runtime::spawn_blocking(move || match platform::current().open_system_tool(&kind) {
        Ok(()) => ActionResult {
            success: true,
            implemented: true,
            message: format!("Opened {kind}"),
        },
        Err(e) => ActionResult {
            success: false,
            implemented: true,
            message: e,
        },
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))
}

#[tauri::command]
pub fn consume_startup_notice(state: State<'_, AppState>) -> Option<ActionResult> {
    state.startup_notice.lock().ok()?.take()
}

#[tauri::command]
pub async fn toggle_all_services(
    state: State<'_, AppState>,
    command: String,
) -> Result<ActionResult, String> {
    let ws = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let settings = ws.load_settings();
        match command.as_str() {
            "start" => crate::core::stack::start_stack(&ws, &settings, true, true),
            "stop" => crate::core::stack::stop_stack(&ws),
            other => ActionResult {
                success: false,
                implemented: true,
                message: format!("Aksi Stack tidak dikenali: {other}"),
            },
        }
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))
}

#[tauri::command]
pub async fn toggle_nginx(
    state: State<'_, AppState>,
    command: String,
) -> Result<ActionResult, String> {
    let ws = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || crate::core::nginx::toggle_nginx(&ws, &command))
        .await
        .map_err(|e| format!("Task join error: {e}"))
}

#[tauri::command]
pub async fn toggle_php(
    state: State<'_, AppState>,
    version: String,
    command: String,
) -> Result<ActionResult, String> {
    let ws = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || crate::core::php::toggle_php(&ws, &version, &command))
        .await
        .map_err(|e| format!("Task join error: {e}"))
}

#[tauri::command]
pub async fn toggle_db_service(service: String, command: String) -> Result<ActionResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::core::db_service::toggle_db_service(&service, &command)
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))
}

#[tauri::command]
pub async fn toggle_project_runtime(
    state: State<'_, AppState>,
    name: String,
    action: String,
    path: String,
    port: String,
) -> Result<ActionResult, String> {
    let ws = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || {
        crate::core::runner::toggle_project_runtime(&ws, &name, &action, &path, &port)
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))
}

#[tauri::command]
pub async fn create_project(
    state: State<'_, AppState>,
    name: String,
    framework: String,
    php_version: String,
    node_port: String,
    db: String,
) -> Result<ActionResult, String> {
    let ws = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || {
        projects::create_project(&ws, &name, &framework, &php_version, &node_port, &db)
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))
}

#[tauri::command]
pub async fn delete_project(
    state: State<'_, AppState>,
    name: String,
) -> Result<ActionResult, String> {
    let ws = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || projects::delete_project(&ws, &name))
        .await
        .map_err(|e| format!("Task join error: {e}"))
}

#[tauri::command]
pub async fn fix_project(
    state: State<'_, AppState>,
    name: String,
    framework: String,
    php_version: String,
    node_port: String,
    db: String,
) -> Result<ActionResult, String> {
    let ws = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || {
        projects::fix_project(&ws, &name, &framework, &php_version, &node_port, &db)
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))
}

#[tauri::command]
pub async fn generate_root_ca(state: State<'_, AppState>) -> Result<ActionResult, String> {
    let ws = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || crate::core::ssl::generate_root_ca_action(&ws))
        .await
        .map_err(|e| format!("Task join error: {e}"))
}

#[tauri::command]
pub async fn generate_project_ssl(
    state: State<'_, AppState>,
    name: String,
) -> Result<ActionResult, String> {
    let ws = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || {
        crate::core::ssl::generate_project_ssl_action(&ws, &name)
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))
}

#[tauri::command]
pub async fn create_database(
    state: State<'_, AppState>,
    db_type: String,
    db_name: String,
) -> Result<DbCreateResult, String> {
    let ws = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || {
        crate::core::db::create_database_action(&ws, &db_type, &db_name)
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))
}

#[tauri::command]
pub async fn test_db_connection(
    state: State<'_, AppState>,
    db_type: String,
    host: Option<String>,
    port: Option<u16>,
    user: Option<String>,
    pass: Option<String>,
    bin_path: Option<String>,
) -> Result<ActionResult, String> {
    let ws = state.workspace.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let override_creds = if host.is_some() || user.is_some() || pass.is_some() {
            let saved = ws.load_settings();
            let base = match db_type.trim().to_lowercase().as_str() {
                "pgsql" | "postgres" | "postgresql" => saved.db_credentials.pgsql,
                "mongodb" | "mongo" => saved.db_credentials.mongodb,
                _ => saved.db_credentials.mysql,
            };
            Some(DbCredentials {
                host: host.unwrap_or(base.host),
                user: user.unwrap_or(base.user),
                pass: pass.unwrap_or(base.pass),
            })
        } else {
            None
        };
        crate::core::db::test_connection_action(&ws, &db_type, override_creds, port, bin_path)
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))
}

#[tauri::command]
pub fn setup_composer() -> ActionResult {
    ActionResult {
        success: false,
        implemented: false,
        message: "Download & Setup Composer portable dijadwalkan pada Fase 5.".to_string(),
    }
}

#[tauri::command]
pub fn setup_nvm() -> ActionResult {
    ActionResult {
        success: false,
        implemented: false,
        message: "Setup NVM/Node portable dijadwalkan pada Fase 5.".to_string(),
    }
}

#[tauri::command]
pub fn fix_path() -> ActionResult {
    ActionResult {
        success: false,
        implemented: false,
        message: "Fix Path Conflicts lintas OS dijadwalkan pada Fase 5.".to_string(),
    }
}

#[tauri::command]
pub fn run_maintenance(script_name: String) -> ActionResult {
    ActionResult {
        success: false,
        implemented: false,
        message: format!("Maintenance '{script_name}' lintas OS dijadwalkan pada Fase 5."),
    }
}
