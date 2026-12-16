use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

use crate::config::WorkspacePaths;
use crate::core::proc_util;
use crate::models::ActionResult;
use crate::platform;

fn normalize_php_digits(version: &str) -> String {
    version.chars().filter(|c| c.is_ascii_digit()).collect()
}

fn php_port_from_digits(digits: &str) -> Result<u16, String> {
    format!("90{digits}")
        .parse::<u16>()
        .map_err(|_| format!("Versi PHP tidak valid: {digits}"))
}

fn resolve_php_cgi_binary(ws: &WorkspacePaths, version: &str, digits: &str) -> Result<(PathBuf, PathBuf), String> {
    let php_dir = ws.php_dir.join(format!("php{digits}"));
    let cgi_name = platform::current().php_cgi_exe_name();
    let local = php_dir.join(cgi_name);
    if local.exists() {
        return Ok((local, php_dir));
    }

    #[cfg(target_os = "linux")]
    {
        for cand_name in [
            format!("php-cgi{version}"),
            format!("php-cgi{digits}"),
            "php-cgi".to_string(),
        ] {
            if let Ok(found) = which::which(&cand_name) {
                let work = found
                    .parent()
                    .map(PathBuf::from)
                    .unwrap_or_else(|| ws.php_dir.clone());
                return Ok((found, work));
            }
        }
    }

    let _ = version;
    Err(format!(
        "Binary PHP CGI tidak ditemukan di {}. Pastikan folder php/php{digits} tersedia.",
        local.display()
    ))
}

fn wait_port_state(port: u16, want_open: bool, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if platform::is_local_port_open(port) == want_open {
            return true;
        }
        thread::sleep(Duration::from_millis(120));
    }
    platform::is_local_port_open(port) == want_open
}

fn pid_file_path(ws: &WorkspacePaths, digits: &str) -> PathBuf {
    ws.state_dir.join("pids").join(format!("php-{digits}.pid"))
}

pub fn is_php_installed(ws: &WorkspacePaths, version: &str) -> bool {
    let digits = normalize_php_digits(version);
    if digits.is_empty() {
        return false;
    }
    resolve_php_cgi_binary(ws, version, &digits).is_ok()
}

pub fn start_php(ws: &WorkspacePaths, version: &str) -> Result<String, String> {
    let digits = normalize_php_digits(version);
    if digits.is_empty() {
        return Err(format!("Versi PHP tidak valid: {version}"));
    }
    let port = php_port_from_digits(&digits)?;
    if platform::is_local_port_open(port) {
        return Ok(format!("PHP {version} sudah berjalan di port {port}."));
    }

    let (php_cgi, php_dir) = resolve_php_cgi_binary(ws, version, &digits)?;

    let mut env = HashMap::new();
    // Prevent php-cgi from exiting after 500 requests
    env.insert("PHP_FCGI_MAX_REQUESTS".to_string(), "0".to_string());

    let args = vec!["-b".to_string(), format!("127.0.0.1:{port}")];
    let pid = proc_util::spawn_detached(&php_cgi, &args, Some(&php_dir), Some(&env), None, None)?;

    let pid_file = pid_file_path(ws, &digits);
    if let Some(parent) = pid_file.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(&pid_file, pid.to_string());

    if wait_port_state(port, true, Duration::from_millis(2500)) {
        Ok(format!("PHP {version} berhasil dijalankan pada port {port} (PID {pid})."))
    } else {
        Err(format!(
            "PHP {version} gagal listening di 127.0.0.1:{port}. Periksa php.ini atau konflik port."
        ))
    }
}

pub fn stop_php(ws: &WorkspacePaths, version: &str) -> Result<String, String> {
    let digits = normalize_php_digits(version);
    if digits.is_empty() {
        return Err(format!("Versi PHP tidak valid: {version}"));
    }
    let port = php_port_from_digits(&digits)?;

    // 1. Kill tracked PID if recorded
    let pid_file = pid_file_path(ws, &digits);
    if let Ok(raw) = fs::read_to_string(&pid_file) {
        if let Ok(pid) = raw.trim().parse::<u32>() {
            let _ = proc_util::kill_process_tree(pid);
        }
        let _ = fs::remove_file(&pid_file);
    }

    // 2. Kill any process listening on the PHP FastCGI port
    if platform::is_local_port_open(port) {
        proc_util::kill_processes_by_port(port);
    }

    // 3. Also match php-cgi processes whose command line references this port
    if platform::is_local_port_open(port) {
        let port_token = format!(":{port}");
        let mut sys = System::new();
        sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always),
        );
        for (pid, proc_info) in sys.processes() {
            let pname = proc_info.name().to_string_lossy().to_lowercase();
            if pname.contains("php-cgi") {
                let cmdline = proc_info
                    .cmd()
                    .iter()
                    .map(|s| s.to_string_lossy())
                    .collect::<Vec<_>>()
                    .join(" ");
                if cmdline.contains(&port_token) {
                    let _ = proc_util::kill_process_tree(pid.as_u32());
                }
            }
        }
    }

    if wait_port_state(port, false, Duration::from_millis(1800)) {
        return Ok(format!("PHP {version} (port {port}) berhasil dihentikan."));
    }

    // 4. Elevated fallback on Windows (if php-cgi was originally started as Admin)
    #[cfg(target_os = "windows")]
    {
        let _ = proc_util::kill_processes_by_port_elevated(port);
        if wait_port_state(port, false, Duration::from_millis(2000)) {
            return Ok(format!(
                "PHP {version} (port {port}) berhasil dihentikan (Administrator)."
            ));
        }
    }

    Err(format!(
        "Gagal menghentikan PHP {version} di port {port}. Pastikan hak akses mencukupi."
    ))
}

pub fn toggle_php(ws: &WorkspacePaths, version: &str, command: &str) -> ActionResult {
    let res = match command {
        "start" => start_php(ws, version),
        "stop" => stop_php(ws, version),
        "restart" => {
            let _ = stop_php(ws, version);
            thread::sleep(Duration::from_millis(250));
            start_php(ws, version)
        }
        other => Err(format!("Aksi PHP tidak dikenali: {other}")),
    };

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_local_server_php83_binary() {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .expect("Local-Server root")
            .to_path_buf();
        let ws = WorkspacePaths::from_base_dir(base);
        let (bin, _dir) = resolve_php_cgi_binary(&ws, "8.3", "83").expect("php83 cgi should exist");
        assert!(bin.exists());
    }
}
