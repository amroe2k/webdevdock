use std::path::Path;

use crate::core::proc_util;
use crate::models::ActionResult;

#[cfg(target_os = "windows")]
fn service_candidates(service: &str) -> Option<&'static [&'static str]> {
    match service {
        "mysql" => Some(&["MySQL80", "MySQL84", "MySQL", "mysql", "MariaDB", "mariadb"]),
        "pgsql" => Some(&[
            "postgresql-x64-17",
            "postgresql-x64-16",
            "postgresql-x64-15",
            "postgresql-x64-14",
            "postgres",
        ]),
        "mongodb" => Some(&["MongoDB", "mongodb"]),
        _ => None,
    }
}

#[cfg(target_os = "linux")]
fn service_candidates(service: &str) -> Option<&'static [&'static str]> {
    match service {
        "mysql" => Some(&["mysql", "mariadb", "mysqld"]),
        "pgsql" => Some(&["postgresql", "postgresql@16-main", "postgresql@15-main"]),
        "mongodb" => Some(&["mongod", "mongodb"]),
        _ => None,
    }
}

#[cfg(target_os = "windows")]
fn find_installed_service(candidates: &[&str]) -> Option<String> {
    for &svc in candidates {
        if let Ok((true, _, _)) =
            proc_util::run_hidden_output(Path::new("sc.exe"), &["query", svc], None, None)
        {
            return Some(svc.to_string());
        }
    }
    None
}

#[cfg(target_os = "windows")]
fn run_windows_service_cmd(svc_name: &str, action: &str) -> Result<String, String> {
    if action == "restart" {
        let _ = proc_util::run_hidden_output(Path::new("net.exe"), &["stop", svc_name], None, None);
        if let Ok((true, _, _)) =
            proc_util::run_hidden_output(Path::new("net.exe"), &["start", svc_name], None, None)
        {
            return Ok(format!("{svc_name} berhasil di-restart."));
        }
        // Fallback single elevated UAC prompt for stop + start
        let esc = svc_name.replace('\'', "''");
        let ps = format!("net.exe stop '{esc}' 2>$null; Start-Sleep -Milliseconds 400; net.exe start '{esc}'");
        proc_util::run_powershell_elevated(&ps)
            .map_err(|e| format!("Gagal me-restart {svc_name}: {e}"))?;
        return Ok(format!("{svc_name} berhasil di-restart (Administrator)."));
    }

    let (ok, stdout, stderr) =
        proc_util::run_hidden_output(Path::new("net.exe"), &[action, svc_name], None, None)?;
    if ok {
        return Ok(format!("{svc_name} berhasil di-{action}."));
    }

    let combined = format!("{stdout}\n{stderr}").to_lowercase();
    if combined.contains("already been started") {
        return Ok(format!("{svc_name} sudah dalam keadaan berjalan."));
    }
    if combined.contains("is not started") {
        return Ok(format!("{svc_name} sudah dalam keadaan berhenti."));
    }

    // Automatic UAC elevation fallback for non-admin desktop session
    let esc = svc_name.replace('\'', "''");
    let ps = format!("net.exe {action} '{esc}'");
    match proc_util::run_powershell_elevated(&ps) {
        Ok(()) => Ok(format!("{svc_name} berhasil di-{action} (Administrator).")),
        Err(elev_err) => {
            let detail = if !elev_err.is_empty() {
                elev_err
            } else {
                stderr.trim().to_string()
            };
            Err(format!(
                "Gagal menjalankan '{action}' pada service {svc_name}. Pastikan Anda mengizinkan prompt UAC Administrator. ({detail})"
            ))
        }
    }
}

#[cfg(target_os = "linux")]
fn find_installed_service(candidates: &[&str]) -> Option<String> {
    for &unit in candidates {
        let unit_full = format!("{unit}.service");
        if let Ok((true, out, _)) = proc_util::run_hidden_output(
            Path::new("systemctl"),
            &["list-unit-files", &unit_full],
            None,
            None,
        ) {
            if out.contains(&unit_full) {
                return Some(unit.to_string());
            }
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn run_linux_service_cmd(unit: &str, action: &str) -> Result<String, String> {
    if let Ok((true, _, _)) =
        proc_util::run_hidden_output(Path::new("systemctl"), &[action, unit], None, None)
    {
        return Ok(format!("{unit} berhasil di-{action}."));
    }

    let (ok, _out, err) = proc_util::run_hidden_output(
        Path::new("pkexec"),
        &["systemctl", action, unit],
        None,
        None,
    )?;
    if ok {
        Ok(format!("{unit} berhasil di-{action} (pkexec)."))
    } else {
        Err(format!(
            "Gagal menjalankan 'systemctl {action} {unit}': {}",
            err.trim()
        ))
    }
}

pub fn toggle_db_service(service: &str, action: &str) -> ActionResult {
    if !matches!(action, "start" | "stop" | "restart") {
        return ActionResult {
            success: false,
            implemented: true,
            message: format!("Aksi service tidak valid: {action}"),
        };
    }

    #[cfg(any(target_os = "windows", target_os = "linux"))]
    {
        let Some(candidates) = service_candidates(service) else {
            return ActionResult {
                success: false,
                implemented: true,
                message: format!("Service database tidak dikenali: {service}"),
            };
        };

        let Some(svc_name) = find_installed_service(candidates) else {
            return ActionResult {
                success: false,
                implemented: true,
                message: format!(
                    "Service untuk {service} tidak ditemukan di sistem. Dicari: {}",
                    candidates.join(", ")
                ),
            };
        };

        #[cfg(target_os = "windows")]
        let res = run_windows_service_cmd(&svc_name, action);

        #[cfg(target_os = "linux")]
        let res = run_linux_service_cmd(&svc_name, action);

        match res {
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

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = service;
        ActionResult {
            success: false,
            implemented: false,
            message: "Database service toggle hanya didukung di Windows & Linux.".to_string(),
        }
    }
}
