use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

use crate::config::WorkspacePaths;
use crate::core::ssl;
use crate::models::ActionResult;
use crate::platform;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(target_os = "windows")]
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

fn run_hidden_output(exe: &Path, args: &[&str], work_dir: Option<&Path>) -> Result<(bool, String, String), String> {
    let mut cmd = Command::new(exe);
    cmd.args(args);
    if let Some(dir) = work_dir {
        cmd.current_dir(dir);
    }
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd
        .output()
        .map_err(|e| format!("Failed executing {}: {e}", exe.display()))?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    Ok((out.status.success(), stdout, stderr))
}

pub fn resolve_nginx_binary(ws: &WorkspacePaths) -> Result<PathBuf, String> {
    let exe_name = platform::current().nginx_exe_name();
    let local = ws.nginx_dir.join(exe_name);
    if local.exists() {
        return Ok(local);
    }

    #[cfg(target_os = "linux")]
    {
        if let Ok(found) = which::which("nginx") {
            return Ok(found);
        }
        for cand in ["/usr/sbin/nginx", "/usr/bin/nginx", "/usr/local/sbin/nginx"] {
            let p = PathBuf::from(cand);
            if p.exists() {
                return Ok(p);
            }
        }
    }

    Err(format!(
        "Nginx binary tidak ditemukan di {}. Pastikan folder nginx/ tersedia.",
        local.display()
    ))
}

pub fn is_nginx_process_running() -> bool {
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing(),
    );
    for proc in sys.processes().values() {
        let name = proc.name().to_string_lossy().to_lowercase();
        if name == "nginx" || name == "nginx.exe" {
            return true;
        }
    }
    false
}

fn wait_for_nginx_state(want_running: bool, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if is_nginx_process_running() == want_running {
            return true;
        }
        thread::sleep(Duration::from_millis(150));
    }
    is_nginx_process_running() == want_running
}

fn read_recent_error_log(ws: &WorkspacePaths) -> String {
    let err_log = ws.nginx_dir.join("logs").join("error.log");
    let Ok(raw) = fs::read_to_string(&err_log) else {
        return String::new();
    };
    let lines: Vec<&str> = raw.lines().filter(|l| !l.trim().is_empty()).collect();
    let start = lines.len().saturating_sub(5);
    lines[start..].join("\n")
}

pub fn test_config(ws: &WorkspacePaths) -> Result<(), String> {
    let _ = ssl::ensure_all_vhost_ssl_certs(ws);
    test_config_raw(ws)
}

pub fn test_config_raw(ws: &WorkspacePaths) -> Result<(), String> {
    let nginx_bin = resolve_nginx_binary(ws)?;
    let _ = fs::create_dir_all(ws.nginx_dir.join("logs"));
    let _ = fs::create_dir_all(ws.nginx_dir.join("temp"));

    let prefix = ws.nginx_dir.to_string_lossy().to_string();
    let (ok, stdout, stderr) = run_hidden_output(&nginx_bin, &["-p", &prefix, "-t"], Some(&ws.nginx_dir))?;
    if ok {
        Ok(())
    } else {
        let detail = if !stderr.trim().is_empty() {
            stderr.trim().to_string()
        } else {
            stdout.trim().to_string()
        };
        Err(format!("Konfigurasi Nginx tidak valid:\n{detail}"))
    }
}

fn spawn_nginx_detached(ws: &WorkspacePaths, nginx_bin: &Path) -> Result<(), String> {
    let _ = fs::create_dir_all(ws.nginx_dir.join("logs"));
    let _ = fs::create_dir_all(ws.nginx_dir.join("temp"));
    let prefix = ws.nginx_dir.to_string_lossy().to_string();

    let mut cmd = Command::new(nginx_bin);
    cmd.args(["-p", &prefix])
        .current_dir(&ws.nginx_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
    }

    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }

    cmd.spawn()
        .map_err(|e| format!("Gagal menjalankan {}: {e}", nginx_bin.display()))?;
    Ok(())
}

#[cfg(target_os = "windows")]
fn try_windows_task(task_name: &str) -> bool {
    let full = format!(r"WebDevWin\{task_name}");
    run_hidden_output(Path::new("schtasks.exe"), &["/Run", "/TN", &full], None)
        .map(|(ok, _, _)| ok)
        .unwrap_or(false)
}

#[cfg(target_os = "windows")]
fn run_powershell_elevated(ps_command: &str) -> Result<(), String> {
    let esc = ps_command.replace('\'', "''");
    let outer = format!(
        "$p = Start-Process -FilePath 'powershell.exe' -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-Command','{esc}') -Verb RunAs -WindowStyle Hidden -PassThru -Wait; exit $p.ExitCode"
    );
    let (ok, _out, err) = run_hidden_output(
        Path::new("powershell.exe"),
        &["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &outer],
        None,
    )?;
    if ok {
        Ok(())
    } else {
        Err(err.trim().to_string())
    }
}

pub fn start_nginx(ws: &WorkspacePaths) -> Result<String, String> {
    if is_nginx_process_running() {
        return Ok("Nginx sudah berjalan.".to_string());
    }

    test_config(ws)?;
    let nginx_bin = resolve_nginx_binary(ws)?;

    // 1. Direct detached start (works without Admin on Windows if ports 80/443 are free,
    //    and without root on Linux if setcap cap_net_bind_service=+ep is applied).
    if spawn_nginx_detached(ws, &nginx_bin).is_ok() {
        // Give Nginx a moment to bind ports; ensure it does not immediately crash on bind error
        thread::sleep(Duration::from_millis(450));
        if wait_for_nginx_state(true, Duration::from_millis(1800)) {
            return Ok("Nginx berhasil dijalankan.".to_string());
        }
    }

    // 2. OS-specific elevated fallback
    #[cfg(target_os = "windows")]
    {
        if try_windows_task("StartNginx") && wait_for_nginx_state(true, Duration::from_millis(2000)) {
            return Ok("Nginx berhasil dijalankan (Task Scheduler).".to_string());
        }

        let exe_esc = nginx_bin.to_string_lossy().replace('\'', "''");
        let dir_esc = ws.nginx_dir.to_string_lossy().replace('\'', "''");
        let inner = format!(
            "Start-Process -FilePath '{exe_esc}' -ArgumentList '-p','{dir_esc}' -WorkingDirectory '{dir_esc}' -WindowStyle Hidden"
        );
        if run_powershell_elevated(&inner).is_ok()
            && wait_for_nginx_state(true, Duration::from_millis(2500))
        {
            return Ok("Nginx berhasil dijalankan (Administrator).".to_string());
        }
    }

    #[cfg(target_os = "linux")]
    {
        let prefix = ws.nginx_dir.to_string_lossy().to_string();
        let bin_str = nginx_bin.to_string_lossy().to_string();
        if let Ok((true, _, _)) = run_hidden_output(
            Path::new("pkexec"),
            &[&bin_str, "-p", &prefix],
            Some(&ws.nginx_dir),
        ) {
            if wait_for_nginx_state(true, Duration::from_millis(2000)) {
                return Ok("Nginx berhasil dijalankan (pkexec).".to_string());
            }
        }
    }

    let log_tail = read_recent_error_log(ws);
    if !log_tail.is_empty() {
        Err(format!(
            "Nginx gagal start (kemungkinan port 80/443 dipakai aplikasi lain atau butuh hak Administrator).\n\nError log terakhir:\n{log_tail}"
        ))
    } else {
        Err("Nginx gagal start. Pastikan port 80/443 tidak dipakai aplikasi lain (IIS/Apache/XAMPP) dan izinkan elevasi jika diminta.".to_string())
    }
}

pub fn stop_nginx(ws: &WorkspacePaths) -> Result<String, String> {
    if !is_nginx_process_running() {
        return Ok("Nginx sudah berhenti.".to_string());
    }

    let nginx_bin = resolve_nginx_binary(ws)?;
    let prefix = ws.nginx_dir.to_string_lossy().to_string();

    // 1. Try graceful stop
    let _ = run_hidden_output(&nginx_bin, &["-p", &prefix, "-s", "stop"], Some(&ws.nginx_dir));
    if wait_for_nginx_state(false, Duration::from_millis(1500)) {
        return Ok("Nginx berhasil dihentikan.".to_string());
    }

    // 2. OS-specific force kill & elevated fallback
    #[cfg(target_os = "windows")]
    {
        let _ = run_hidden_output(
            Path::new("taskkill.exe"),
            &["/F", "/IM", "nginx.exe", "/T"],
            None,
        );
        if wait_for_nginx_state(false, Duration::from_millis(1500)) {
            return Ok("Nginx berhasil dihentikan.".to_string());
        }

        if try_windows_task("StopNginx") && wait_for_nginx_state(false, Duration::from_millis(2000))
        {
            return Ok("Nginx berhasil dihentikan (Task Scheduler).".to_string());
        }

        if run_powershell_elevated("taskkill.exe /F /IM nginx.exe /T").is_ok()
            && wait_for_nginx_state(false, Duration::from_millis(2000))
        {
            return Ok("Nginx berhasil dihentikan (Administrator).".to_string());
        }
    }

    #[cfg(target_os = "linux")]
    {
        let _ = run_hidden_output(Path::new("pkill"), &["-TERM", "nginx"], None);
        if wait_for_nginx_state(false, Duration::from_millis(1500)) {
            return Ok("Nginx berhasil dihentikan.".to_string());
        }
        let _ = run_hidden_output(Path::new("pkexec"), &["pkill", "-TERM", "nginx"], None);
        if wait_for_nginx_state(false, Duration::from_millis(2000)) {
            return Ok("Nginx berhasil dihentikan (pkexec).".to_string());
        }
    }

    Err("Gagal menghentikan Nginx (proses berjalan sebagai Administrator/root). Izinkan prompt elevasi atau jalankan WebDevDock dengan hak yang sesuai.".to_string())
}

pub fn reload_nginx(ws: &WorkspacePaths) -> Result<String, String> {
    test_config(ws)?;
    if !is_nginx_process_running() {
        return start_nginx(ws);
    }

    let nginx_bin = resolve_nginx_binary(ws)?;
    let prefix = ws.nginx_dir.to_string_lossy().to_string();
    if let Ok((true, _, _)) =
        run_hidden_output(&nginx_bin, &["-p", &prefix, "-s", "reload"], Some(&ws.nginx_dir))
    {
        return Ok("Konfigurasi Nginx berhasil di-reload.".to_string());
    }

    #[cfg(target_os = "windows")]
    {
        if try_windows_task("ReloadNginx") {
            return Ok("Konfigurasi Nginx berhasil di-reload (Task Scheduler).".to_string());
        }
        let exe_esc = nginx_bin.to_string_lossy().replace('\'', "''");
        let dir_esc = ws.nginx_dir.to_string_lossy().replace('\'', "''");
        let cmd = format!(
            "$p = Start-Process -FilePath '{exe_esc}' -ArgumentList @('-p','{dir_esc}','-s','reload') -WorkingDirectory '{dir_esc}' -WindowStyle Hidden -PassThru -Wait; exit $p.ExitCode"
        );
        if run_powershell_elevated(&cmd).is_ok() {
            return Ok("Konfigurasi Nginx berhasil di-reload (Administrator).".to_string());
        }
    }

    #[cfg(target_os = "linux")]
    {
        let bin_str = nginx_bin.to_string_lossy().to_string();
        if let Ok((true, _, _)) = run_hidden_output(
            Path::new("pkexec"),
            &[&bin_str, "-p", &prefix, "-s", "reload"],
            Some(&ws.nginx_dir),
        ) {
            return Ok("Konfigurasi Nginx berhasil di-reload (pkexec).".to_string());
        }
    }

    // Fallback to clean restart
    restart_nginx(ws)
}

pub fn restart_nginx(ws: &WorkspacePaths) -> Result<String, String> {
    test_config(ws)?;
    if is_nginx_process_running() {
        stop_nginx(ws)?;
        thread::sleep(Duration::from_millis(350));
    }
    start_nginx(ws)?;
    Ok("Nginx berhasil di-restart.".to_string())
}

pub fn toggle_nginx(ws: &WorkspacePaths, command: &str) -> ActionResult {
    let res = match command {
        "start" => start_nginx(ws),
        "stop" => stop_nginx(ws),
        "reload" => reload_nginx(ws),
        "restart" => restart_nginx(ws),
        other => Err(format!("Aksi Nginx tidak dikenali: {other}")),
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
    fn validates_local_server_nginx_config() {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .expect("Local-Server root")
            .to_path_buf();
        let ws = WorkspacePaths::from_base_dir(base);
        let bin = resolve_nginx_binary(&ws).expect("nginx binary should exist");
        assert!(bin.exists());
        test_config(&ws).expect("nginx -t should pass on Local-Server");
    }
}
