use std::collections::HashMap;
use std::fs::OpenOptions;
use std::path::Path;
use std::process::{Command, Stdio};

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(target_os = "windows")]
pub const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

pub fn run_hidden_output(
    exe: &Path,
    args: &[&str],
    work_dir: Option<&Path>,
    extra_env: Option<&HashMap<String, String>>,
) -> Result<(bool, String, String), String> {
    let mut cmd = Command::new(exe);
    cmd.args(args);
    cmd.stdin(Stdio::null());
    if let Some(dir) = work_dir {
        cmd.current_dir(dir);
    }
    if let Some(env_map) = extra_env {
        for (k, v) in env_map {
            cmd.env(k, v);
        }
    }
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd
        .output()
        .map_err(|e| format!("Failed executing {}: {e}", exe.display()))?;
    Ok((
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).to_string(),
        String::from_utf8_lossy(&out.stderr).to_string(),
    ))
}

pub fn spawn_detached(
    exe: &Path,
    args: &[String],
    work_dir: Option<&Path>,
    extra_env: Option<&HashMap<String, String>>,
    out_log: Option<&Path>,
    err_log: Option<&Path>,
) -> Result<u32, String> {
    let mut cmd = Command::new(exe);
    cmd.args(args);
    cmd.stdin(Stdio::null());
    if let Some(dir) = work_dir {
        cmd.current_dir(dir);
    }
    if let Some(env_map) = extra_env {
        for (k, v) in env_map {
            cmd.env(k, v);
        }
    }

    cmd.stdin(Stdio::null());

    if let Some(out_p) = out_log {
        if let Some(parent) = out_p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let f = OpenOptions::new()
            .create(true)
            .append(true)
            .open(out_p)
            .map_err(|e| format!("Failed opening stdout log {}: {e}", out_p.display()))?;
        cmd.stdout(Stdio::from(f));
    } else {
        cmd.stdout(Stdio::null());
    }

    if let Some(err_p) = err_log {
        if let Some(parent) = err_p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let f = OpenOptions::new()
            .create(true)
            .append(true)
            .open(err_p)
            .map_err(|e| format!("Failed opening stderr log {}: {e}", err_p.display()))?;
        cmd.stderr(Stdio::from(f));
    } else {
        cmd.stderr(Stdio::null());
    }

    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
    }

    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }

    let child = cmd
        .spawn()
        .map_err(|e| format!("Failed spawning {}: {e}", exe.display()))?;
    Ok(child.id())
}

pub fn is_pid_running(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    let mut sys = System::new();
    let target = Pid::from_u32(pid);
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[target]),
        true,
        ProcessRefreshKind::nothing(),
    );
    sys.process(target).is_some()
}

pub fn kill_process_tree(pid: u32) -> Result<(), String> {
    if pid == 0 || pid == std::process::id() {
        return Ok(());
    }

    #[cfg(target_os = "windows")]
    {
        let pid_str = pid.to_string();
        let (ok, _out, err) = run_hidden_output(
            Path::new("taskkill.exe"),
            &["/F", "/PID", &pid_str, "/T"],
            None,
            None,
        )?;
        if ok || !is_pid_running(pid) {
            return Ok(());
        }
        return Err(err.trim().to_string());
    }

    #[cfg(target_os = "linux")]
    {
        let neg_pgid = format!("-{pid}");
        let pid_str = pid.to_string();
        let _ = run_hidden_output(Path::new("kill"), &["-TERM", &neg_pgid], None, None);
        let _ = run_hidden_output(Path::new("kill"), &["-TERM", &pid_str], None, None);
        std::thread::sleep(std::time::Duration::from_millis(250));
        if is_pid_running(pid) {
            let _ = run_hidden_output(Path::new("kill"), &["-KILL", &neg_pgid], None, None);
            let _ = run_hidden_output(Path::new("kill"), &["-KILL", &pid_str], None, None);
        }
        Ok(())
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        Ok(())
    }
}

#[cfg(target_os = "windows")]
pub fn run_powershell_elevated(ps_command: &str) -> Result<(), String> {
    let esc = ps_command.replace('\'', "''");
    let outer = format!(
        "$p = Start-Process -FilePath 'powershell.exe' -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-Command','{esc}') -Verb RunAs -WindowStyle Hidden -PassThru -Wait; exit $p.ExitCode"
    );
    let (ok, _out, err) = run_hidden_output(
        Path::new("powershell.exe"),
        &["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &outer],
        None,
        None,
    )?;
    if ok {
        Ok(())
    } else {
        Err(err.trim().to_string())
    }
}

/// Kills any process listening on `port` (excluding self).
pub fn kill_processes_by_port(port: u16) {
    if port == 0 {
        return;
    }
    let self_pid = std::process::id();

    #[cfg(target_os = "windows")]
    {
        if let Ok((true, out, _)) = run_hidden_output(
            Path::new("netstat.exe"),
            &["-ano", "-p", "TCP"],
            None,
            None,
        ) {
            let suffix = format!(":{port}");
            let mut killed = std::collections::HashSet::new();
            for line in out.lines() {
                if !line.contains("LISTENING") {
                    continue;
                }
                let fields: Vec<&str> = line.split_whitespace().collect();
                if fields.len() < 5 {
                    continue;
                }
                if !fields[1].ends_with(&suffix) {
                    continue;
                }
                if let Ok(pid) = fields[fields.len() - 1].parse::<u32>() {
                    if pid > 0 && pid != self_pid && killed.insert(pid) {
                        let _ = kill_process_tree(pid);
                    }
                }
            }
        }
    }

    #[cfg(target_os = "linux")]
    {
        let _ = self_pid;
        let spec = format!("{port}/tcp");
        let _ = run_hidden_output(Path::new("fuser"), &["-k", "-TERM", &spec], None, None);
        std::thread::sleep(std::time::Duration::from_millis(200));
        let _ = run_hidden_output(Path::new("fuser"), &["-k", "-KILL", &spec], None, None);
    }
}

#[cfg(target_os = "windows")]
pub fn kill_processes_by_port_elevated(port: u16) -> Result<(), String> {
    let inner = format!(
        "$pids = (netstat -ano -p TCP | Select-String ':{port}\\s+.*LISTENING\\s+(\\d+)$' | ForEach-Object {{ $_.Matches[0].Groups[1].Value }} | Select-Object -Unique); foreach ($p in $pids) {{ taskkill.exe /F /PID $p /T 2>$null | Out-Null }}"
    );
    run_powershell_elevated(&inner)
}

/// Kills processes whose working directory or command line lives inside `dir` (excluding self).
pub fn kill_processes_in_dir(dir: &Path) {
    let norm_dir = dir
        .to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase();
    let norm_dir_slash = dir
        .to_string_lossy()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_lowercase();
    if norm_dir.len() < 4 {
        return;
    }

    let self_pid = std::process::id();
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_cmd(UpdateKind::Always)
            .with_cwd(UpdateKind::Always)
            .with_exe(UpdateKind::Always),
    );

    let mut targets = Vec::new();
    for (pid, proc_info) in sys.processes() {
        let p = pid.as_u32();
        if p == 0 || p == self_pid {
            continue;
        }
        let pname = proc_info.name().to_string_lossy().to_lowercase();
        // Never kill system shells/editors like explorer.exe or Code.exe broadly
        if pname == "explorer.exe" || pname == "code.exe" || pname == "webdevdock.exe" {
            continue;
        }

        let cwd_match = proc_info
            .cwd()
            .map(|c| {
                let s = c.to_string_lossy().replace('/', "\\").to_lowercase();
                s == norm_dir || s.starts_with(&format!("{norm_dir}\\"))
            })
            .unwrap_or(false);

        let exe_match = proc_info
            .exe()
            .map(|e| {
                let s = e.to_string_lossy().replace('/', "\\").to_lowercase();
                s.starts_with(&format!("{norm_dir}\\"))
            })
            .unwrap_or(false);

        let cmd_match = !cwd_match
            && !exe_match
            && proc_info.cmd().iter().any(|arg| {
                let s = arg.to_string_lossy().to_lowercase();
                s.contains(&norm_dir) || s.contains(&norm_dir_slash)
            });

        if cwd_match || exe_match || cmd_match {
            targets.push(p);
        }
    }

    for pid in targets {
        let _ = kill_process_tree(pid);
    }
}

pub fn env_with_prepended_path(
    mut extra: HashMap<String, String>,
    exe_path: &Path,
) -> HashMap<String, String> {
    if let Some(dir) = exe_path.parent() {
        let dir_str = dir.to_string_lossy().to_string();
        if !dir_str.is_empty() && dir_str != "." {
            let sep = if cfg!(windows) { ";" } else { ":" };
            let cur = std::env::var("PATH").unwrap_or_default();
            if !cur.to_lowercase().contains(&dir_str.to_lowercase()) {
                let next = if cur.is_empty() {
                    dir_str
                } else {
                    format!("{dir_str}{sep}{cur}")
                };
                extra.insert("PATH".to_string(), next);
            }
        }
    }
    extra
}
