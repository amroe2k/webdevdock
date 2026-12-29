use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::config::WorkspacePaths;
use crate::core::proc_util;
use crate::models::{ActionResult, DbCreateResult, DbCredentials, SettingsV2};
use crate::platform;

#[derive(Debug, Clone)]
pub struct DbCreateOutcome {
    pub db_name: String,
    pub existed: bool,
}

/// Sanitizes a project name into a safe lowercase database identifier prefixed with `db_`
/// (e.g. `"ExamDigital Pro"` -> `"db_examdigitalpro"`, `"My-Rust_App"` -> `"db_myrust_app"`).
/// Truncates to 63 bytes to respect PostgreSQL `NAMEDATALEN - 1`.
pub fn sanitize_db_name(raw_name: &str) -> Option<String> {
    let cleaned: String = raw_name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .map(|c| c.to_ascii_lowercase())
        .collect();
    if cleaned.is_empty() {
        return None;
    }
    let mut out = format!("db_{cleaned}");
    if out.len() > 63 {
        out.truncate(63);
    }
    Some(out)
}

fn contains_exact_line_ci(output: &str, target: &str) -> bool {
    output
        .lines()
        .any(|line| line.trim().eq_ignore_ascii_case(target))
}

fn is_loopback_host(host: &str) -> bool {
    let h = host.trim();
    h.is_empty()
        || h.eq_ignore_ascii_case("localhost")
        || h == "127.0.0.1"
        || h == "::1"
        || h == "[::1]"
}

fn is_local_db_port_reachable(port: u16) -> bool {
    if port == 0 {
        return false;
    }
    let timeout = Duration::from_millis(150);
    let v4 = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port);
    if TcpStream::connect_timeout(&v4, timeout).is_ok() {
        return true;
    }
    let v6 = SocketAddr::new(IpAddr::V6(Ipv6Addr::LOCALHOST), port);
    if TcpStream::connect_timeout(&v6, timeout).is_ok() {
        return true;
    }
    #[cfg(target_os = "linux")]
    {
        let sock1 = format!("/var/run/postgresql/.s.PGSQL.{port}");
        let sock2 = format!("/tmp/.s.PGSQL.{port}");
        if Path::new(&sock1).exists() || Path::new(&sock2).exists() {
            return true;
        }
    }
    false
}

/// Runs a short-lived DB CLI command with hidden window, null stdin (never blocks on password prompt),
/// and a hard timeout so hung connections cannot freeze worker threads.
fn run_cli_with_timeout(
    exe: &Path,
    args: &[String],
    extra_env: Option<&HashMap<String, String>>,
    timeout: Duration,
) -> Result<(bool, String, String), String> {
    let mut cmd = Command::new(exe);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    if let Some(env_map) = extra_env {
        for (k, v) in env_map {
            cmd.env(k, v);
        }
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(proc_util::CREATE_NO_WINDOW);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Gagal menjalankan '{}': {e}", exe.display()))?;

    let mut stdout_pipe = child.stdout.take();
    let mut stderr_pipe = child.stderr.take();

    let out_handle = thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(ref mut r) = stdout_pipe {
            let _ = r.read_to_end(&mut buf);
        }
        String::from_utf8_lossy(&buf).to_string()
    });

    let err_handle = thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(ref mut r) = stderr_pipe {
            let _ = r.read_to_end(&mut buf);
        }
        String::from_utf8_lossy(&buf).to_string()
    });

    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = out_handle.join();
                    let _ = err_handle.join();
                    return Err(format!(
                        "Timeout ({} detik) saat menghubungi database melalui '{}'.",
                        timeout.as_secs(),
                        exe.display()
                    ));
                }
                thread::sleep(Duration::from_millis(25));
            }
            Err(e) => {
                let _ = child.kill();
                return Err(format!("Gagal menunggu proses '{}': {e}", exe.display()));
            }
        }
    };

    let stdout = out_handle.join().unwrap_or_default();
    let stderr = err_handle.join().unwrap_or_default();
    Ok((status.success(), stdout, stderr))
}

fn check_candidate_exe(raw: &str, expected_names: &[&str]) -> Option<PathBuf> {
    let trimmed = raw.trim().trim_matches('"').trim();
    if trimmed.is_empty() {
        return None;
    }
    let p = Path::new(trimmed);
    if p.is_file() {
        // If the user mistakenly pointed to the server daemon (e.g. postgres.exe, mysqld.exe, mongod.exe)
        // instead of the CLI client (psql.exe, mysql.exe, mongosh.exe), prefer a sibling client binary if present.
        if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
            let matches_expected = expected_names.iter().any(|exp| {
                let exp_stem = Path::new(exp)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or(exp);
                stem.eq_ignore_ascii_case(exp_stem)
            });
            if !matches_expected {
                if let Some(parent) = p.parent() {
                    for &exp in expected_names {
                        let sibling = parent.join(exp);
                        if sibling.is_file() {
                            return Some(sibling);
                        }
                    }
                }
            }
        }
        return Some(p.to_path_buf());
    }

    if p.is_dir() {
        for &exp in expected_names {
            let direct = p.join(exp);
            if direct.is_file() {
                return Some(direct);
            }
            let in_bin = p.join("bin").join(exp);
            if in_bin.is_file() {
                return Some(in_bin);
            }
        }
        return None;
    }

    if !trimmed.contains('\\') && !trimmed.contains('/') {
        if let Ok(found) = which::which(trimmed) {
            return Some(found);
        }
    }

    None
}

/// Scans `parent_dir/*/<rel_subpath>` and returns the highest-versioned existing file
/// (sorting directory names descending using numeric version segments when possible).
fn find_versioned_binary_in(parent_dir: &Path, rel_subpath: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(parent_dir).ok()?;
    let mut dirs: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();

    dirs.sort_by(|a, b| {
        let an = a
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_lowercase();
        let bn = b
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_lowercase();
        let a_num: u32 = an
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse()
            .unwrap_or(0);
        let b_num: u32 = bn
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse()
            .unwrap_or(0);
        b_num.cmp(&a_num).then_with(|| bn.cmp(&an))
    });

    for dir in dirs {
        let cand = dir.join(rel_subpath);
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

pub fn resolve_pgsql_bin(
    ws: &WorkspacePaths,
    settings: &SettingsV2,
    override_bin: Option<&str>,
) -> Option<PathBuf> {
    let expected: &[&str] = if cfg!(windows) {
        &["psql.exe", "psql"]
    } else {
        &["psql"]
    };

    if let Some(ov) = override_bin {
        if let Some(found) = check_candidate_exe(ov, expected) {
            return Some(found);
        }
    }

    let configured = if platform::current().os_id() == "linux" {
        &settings.linux.pgsql_bin
    } else {
        &settings.windows.pgsql_bin
    };
    if let Some(found) = check_candidate_exe(configured, expected) {
        return Some(found);
    }

    // Portable workspace bin check
    for &exp in expected {
        for cand in [
            ws.bin_dir.join("pgsql").join("bin").join(exp),
            ws.bin_dir.join("postgresql").join("bin").join(exp),
            ws.bin_dir.join(exp),
        ] {
            if cand.is_file() {
                return Some(cand);
            }
        }
    }

    if let Ok(found) = which::which("psql") {
        return Some(found);
    }

    #[cfg(target_os = "windows")]
    {
        let rel = Path::new("bin").join("psql.exe");
        for root in [
            r"C:\Program Files\PostgreSQL",
            r"C:\Program Files (x86)\PostgreSQL",
            r"C:\laragon\bin\postgresql",
            r"D:\laragon\bin\postgresql",
        ] {
            if let Some(found) = find_versioned_binary_in(Path::new(root), &rel) {
                return Some(found);
            }
        }
        if let Ok(profile) = std::env::var("USERPROFILE") {
            let scoop = PathBuf::from(profile)
                .join("scoop")
                .join("apps")
                .join("postgresql")
                .join("current")
                .join("bin")
                .join("psql.exe");
            if scoop.is_file() {
                return Some(scoop);
            }
        }
    }

    #[cfg(target_os = "linux")]
    {
        for fixed in ["/usr/bin/psql", "/usr/local/bin/psql", "/snap/bin/psql"] {
            let p = Path::new(fixed);
            if p.is_file() {
                return Some(p.to_path_buf());
            }
        }
        if let Some(found) =
            find_versioned_binary_in(Path::new("/usr/lib/postgresql"), &Path::new("bin").join("psql"))
        {
            return Some(found);
        }
    }

    None
}

pub fn resolve_mysql_bin(
    ws: &WorkspacePaths,
    settings: &SettingsV2,
    override_bin: Option<&str>,
) -> Option<PathBuf> {
    let expected: &[&str] = if cfg!(windows) {
        &["mysql.exe", "mariadb.exe", "mysql", "mariadb"]
    } else {
        &["mysql", "mariadb"]
    };

    if let Some(ov) = override_bin {
        if let Some(found) = check_candidate_exe(ov, expected) {
            return Some(found);
        }
    }

    let configured = if platform::current().os_id() == "linux" {
        &settings.linux.mysql_bin
    } else {
        &settings.windows.mysql_bin
    };
    if let Some(found) = check_candidate_exe(configured, expected) {
        return Some(found);
    }

    for &exp in expected {
        for cand in [
            ws.bin_dir.join("mysql").join("bin").join(exp),
            ws.bin_dir.join("mariadb").join("bin").join(exp),
            ws.bin_dir.join(exp),
        ] {
            if cand.is_file() {
                return Some(cand);
            }
        }
    }

    for cmd in ["mysql", "mariadb"] {
        if let Ok(found) = which::which(cmd) {
            return Some(found);
        }
    }

    #[cfg(target_os = "windows")]
    {
        for (root, exe) in [
            (r"C:\Program Files\MySQL", "mysql.exe"),
            (r"C:\Program Files\MariaDB", "mysql.exe"),
            (r"C:\Program Files\MariaDB", "mariadb.exe"),
            (r"C:\laragon\bin\mysql", "mysql.exe"),
            (r"D:\laragon\bin\mysql", "mysql.exe"),
        ] {
            if let Some(found) =
                find_versioned_binary_in(Path::new(root), &Path::new("bin").join(exe))
            {
                return Some(found);
            }
        }
        for xampp in [r"C:\xampp\mysql\bin\mysql.exe", r"D:\xampp\mysql\bin\mysql.exe"] {
            let p = Path::new(xampp);
            if p.is_file() {
                return Some(p.to_path_buf());
            }
        }
    }

    #[cfg(target_os = "linux")]
    {
        for fixed in [
            "/usr/bin/mysql",
            "/usr/bin/mariadb",
            "/usr/local/bin/mysql",
            "/usr/local/bin/mariadb",
        ] {
            let p = Path::new(fixed);
            if p.is_file() {
                return Some(p.to_path_buf());
            }
        }
    }

    None
}

pub fn resolve_mongodb_bin(
    ws: &WorkspacePaths,
    settings: &SettingsV2,
    override_bin: Option<&str>,
) -> Option<PathBuf> {
    let expected: &[&str] = if cfg!(windows) {
        &["mongosh.exe", "mongo.exe", "mongosh", "mongo"]
    } else {
        &["mongosh", "mongo"]
    };

    if let Some(ov) = override_bin {
        if let Some(found) = check_candidate_exe(ov, expected) {
            return Some(found);
        }
    }

    let configured = if platform::current().os_id() == "linux" {
        &settings.linux.mongodb_bin
    } else {
        &settings.windows.mongodb_bin
    };
    if let Some(found) = check_candidate_exe(configured, expected) {
        return Some(found);
    }

    for &exp in expected {
        for cand in [
            ws.bin_dir.join("mongosh").join("bin").join(exp),
            ws.bin_dir.join("mongodb").join("bin").join(exp),
            ws.bin_dir.join(exp),
        ] {
            if cand.is_file() {
                return Some(cand);
            }
        }
    }

    for cmd in ["mongosh", "mongo"] {
        if let Ok(found) = which::which(cmd) {
            return Some(found);
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
            let p = PathBuf::from(local_app)
                .join("Programs")
                .join("mongosh")
                .join("mongosh.exe");
            if p.is_file() {
                return Some(p);
            }
        }
        for fixed in [
            r"C:\Program Files\mongosh\mongosh.exe",
            r"C:\Program Files\MongoDB\Tools\mongosh\mongosh.exe",
        ] {
            let p = Path::new(fixed);
            if p.is_file() {
                return Some(p.to_path_buf());
            }
        }
        if let Some(found) = find_versioned_binary_in(
            Path::new(r"C:\Program Files\MongoDB\Server"),
            &Path::new("bin").join("mongosh.exe"),
        ) {
            return Some(found);
        }
    }

    #[cfg(target_os = "linux")]
    {
        for fixed in ["/usr/bin/mongosh", "/usr/local/bin/mongosh", "/usr/bin/mongo"] {
            let p = Path::new(fixed);
            if p.is_file() {
                return Some(p.to_path_buf());
            }
        }
    }

    None
}

fn pg_host_candidates(configured_host: &str) -> Vec<String> {
    let trimmed = configured_host.trim();
    if trimmed.is_empty() || trimmed == "127.0.0.1" {
        vec!["127.0.0.1".to_string(), "localhost".to_string()]
    } else if trimmed.eq_ignore_ascii_case("localhost") {
        vec!["localhost".to_string(), "127.0.0.1".to_string()]
    } else {
        vec![trimmed.to_string()]
    }
}

fn build_pgsql_env(pgsql_bin: &Path, pass: &str) -> HashMap<String, String> {
    let mut env = HashMap::new();
    env.insert("PGCONNECT_TIMEOUT".to_string(), "5".to_string());
    env.insert("PGCLIENTENCODING".to_string(), "UTF8".to_string());
    env.insert("LC_MESSAGES".to_string(), "C".to_string());
    if !pass.is_empty() {
        env.insert("PGPASSWORD".to_string(), pass.to_string());
    }
    proc_util::env_with_prepended_path(env, pgsql_bin)
}

fn format_pgsql_error(raw_err: &str, host: &str, port: u16, user: &str) -> String {
    let lower = raw_err.to_lowercase();
    let clean = raw_err.trim();
    if lower.contains("password authentication failed")
        || lower.contains("authentication failed")
        || lower.contains("no password supplied")
        || lower.contains("fe_sendauth")
    {
        return format!(
            "Autentikasi PostgreSQL gagal untuk user '{user}' di {host}:{port}. Periksa Username & Password PostgreSQL pada System Settings -> Database Accounts. ({clean})"
        );
    }
    if lower.contains("no pg_hba.conf entry") {
        return format!(
            "Koneksi PostgreSQL ditolak oleh pg_hba.conf untuk user '{user}' dari '{host}'. Periksa pengaturan Host/User di System Settings -> Database Accounts. ({clean})"
        );
    }
    if lower.contains("permission denied to create database") {
        return format!(
            "User PostgreSQL '{user}' tidak memiliki hak CREATEDB. Gunakan akun superuser (seperti 'postgres') atau berikan izin CREATEDB. ({clean})"
        );
    }
    if lower.contains("could not connect to server")
        || lower.contains("connection refused")
        || lower.contains("connection to server at")
    {
        return format!(
            "Tidak dapat terhubung ke server PostgreSQL di {host}:{port}. Pastikan layanan PostgreSQL sudah aktif di tab System Metrics -> Stack Services. ({clean})"
        );
    }
    format!("Operasi PostgreSQL gagal: {clean}")
}

/// Executes a SQL command via `psql` with automatic fallback across loopback hosts (`localhost` <-> `127.0.0.1`)
/// and maintenance database (`postgres` -> `template1` if `postgres` DB was dropped).
fn run_psql_sql(
    pgsql_bin: &Path,
    creds: &DbCredentials,
    port: u16,
    sql: &str,
    tuples_only: bool,
    timeout: Duration,
) -> Result<String, String> {
    let eff_port = if port == 0 { 5432 } else { port };
    let eff_user = if creds.user.trim().is_empty() {
        "postgres"
    } else {
        creds.user.trim()
    };
    let hosts = pg_host_candidates(&creds.host);
    let primary_host = hosts.first().cloned().unwrap_or_else(|| "127.0.0.1".to_string());

    if is_loopback_host(&primary_host) && !is_local_db_port_reachable(eff_port) {
        return Err(format!(
            "Layanan PostgreSQL tidak aktif pada port {eff_port}. Silakan nyalakan service PostgreSQL terlebih dahulu di tab System Metrics -> Stack Services."
        ));
    }

    let env = build_pgsql_env(pgsql_bin, &creds.pass);
    let port_str = eff_port.to_string();
    let mut last_err = String::new();

    for (host_idx, host) in hosts.iter().enumerate() {
        for maint_db in ["postgres", "template1"] {
            let mut args = vec![
                "-X".to_string(),
                "-w".to_string(),
                "-v".to_string(),
                "ON_ERROR_STOP=1".to_string(),
                "-h".to_string(),
                host.clone(),
                "-p".to_string(),
                port_str.clone(),
                "-U".to_string(),
                eff_user.to_string(),
                "-d".to_string(),
                maint_db.to_string(),
            ];
            if tuples_only {
                args.push("-t".to_string());
                args.push("-A".to_string());
            }
            args.push("-c".to_string());
            args.push(sql.to_string());

            match run_cli_with_timeout(pgsql_bin, &args, Some(&env), timeout) {
                Ok((true, stdout, _)) => return Ok(stdout),
                Ok((false, stdout, stderr)) => {
                    let combined = if stderr.trim().is_empty() {
                        stdout.trim().to_string()
                    } else {
                        stderr.trim().to_string()
                    };
                    let lower = combined.to_lowercase();

                    // Already exists on CREATE DATABASE is handled by caller
                    if lower.contains("already exists") || lower.contains("42p04") {
                        return Err(combined);
                    }

                    // If maintenance database "postgres" doesn't exist, retry against "template1"
                    if maint_db == "postgres"
                        && lower.contains("database \"postgres\" does not exist")
                    {
                        last_err = combined;
                        continue;
                    }

                    // Retry secondary loopback host on connection / pg_hba / host-specific auth errors
                    let retryable_on_alt_host = host_idx + 1 < hosts.len()
                        && (lower.contains("could not connect")
                            || lower.contains("connection refused")
                            || lower.contains("connection to server")
                            || lower.contains("pg_hba.conf")
                            || lower.contains("authentication failed")
                            || lower.contains("no password supplied"));
                    last_err = combined;
                    if retryable_on_alt_host {
                        break;
                    }
                    return Err(format_pgsql_error(&last_err, host, eff_port, eff_user));
                }
                Err(exec_err) => {
                    last_err = exec_err;
                    if host_idx + 1 < hosts.len() {
                        break;
                    }
                    return Err(last_err);
                }
            }
        }
    }

    // Linux local socket fallback when loopback TCP failed and no `-h` works via Unix domain socket
    #[cfg(target_os = "linux")]
    if is_loopback_host(&primary_host) {
        let mut args = vec![
            "-X".to_string(),
            "-w".to_string(),
            "-v".to_string(),
            "ON_ERROR_STOP=1".to_string(),
            "-p".to_string(),
            port_str,
            "-U".to_string(),
            eff_user.to_string(),
            "-d".to_string(),
            "postgres".to_string(),
        ];
        if tuples_only {
            args.push("-t".to_string());
            args.push("-A".to_string());
        }
        args.push("-c".to_string());
        args.push(sql.to_string());
        if let Ok((true, stdout, _)) = run_cli_with_timeout(pgsql_bin, &args, Some(&env), timeout) {
            return Ok(stdout);
        }
    }

    Err(format_pgsql_error(
        &last_err,
        &primary_host,
        eff_port,
        eff_user,
    ))
}

fn ensure_pgsql_database(
    ws: &WorkspacePaths,
    settings: &SettingsV2,
    sanitized_db: &str,
) -> Result<DbCreateOutcome, String> {
    let pgsql_bin = resolve_pgsql_bin(ws, settings, None).ok_or_else(|| {
        "Binary PostgreSQL CLI (psql) tidak ditemukan di sistem. Pastikan PostgreSQL sudah terinstal atau atur lokasi 'PgSQL Bin' di System Settings -> General Settings.".to_string()
    })?;

    let creds = &settings.db_credentials.pgsql;
    let port = settings.db_settings.pgsql_port;
    let timeout = Duration::from_secs(10);

    let check_sql = format!(
        "SELECT datname FROM pg_database WHERE LOWER(datname) = LOWER('{sanitized_db}');"
    );
    let check_out = run_psql_sql(&pgsql_bin, creds, port, &check_sql, true, timeout)?;
    if contains_exact_line_ci(&check_out, sanitized_db) {
        return Ok(DbCreateOutcome {
            db_name: sanitized_db.to_string(),
            existed: true,
        });
    }

    let create_sql = format!("CREATE DATABASE \"{sanitized_db}\";");
    match run_psql_sql(&pgsql_bin, creds, port, &create_sql, false, timeout) {
        Ok(_) => Ok(DbCreateOutcome {
            db_name: sanitized_db.to_string(),
            existed: false,
        }),
        Err(err) => {
            let lower = err.to_lowercase();
            if lower.contains("already exists") || lower.contains("42p04") {
                Ok(DbCreateOutcome {
                    db_name: sanitized_db.to_string(),
                    existed: true,
                })
            } else {
                Err(err)
            }
        }
    }
}

fn build_mysql_args_and_env(
    mysql_bin: &Path,
    creds: &DbCredentials,
    port: u16,
) -> (Vec<String>, HashMap<String, String>) {
    let eff_host = if creds.host.trim().is_empty() {
        "127.0.0.1"
    } else {
        creds.host.trim()
    };
    let eff_user = if creds.user.trim().is_empty() {
        "root"
    } else {
        creds.user.trim()
    };
    let eff_port = if port == 0 { 3306 } else { port };

    let args = vec![
        "--connect-timeout=5".to_string(),
        "--protocol=TCP".to_string(),
        "-h".to_string(),
        eff_host.to_string(),
        "-P".to_string(),
        eff_port.to_string(),
        "-u".to_string(),
        eff_user.to_string(),
    ];

    let mut env = HashMap::new();
    if !creds.pass.is_empty() {
        env.insert("MYSQL_PWD".to_string(), creds.pass.clone());
    }
    let env = proc_util::env_with_prepended_path(env, mysql_bin);
    (args, env)
}

fn format_mysql_error(raw_err: &str, host: &str, port: u16, user: &str) -> String {
    let lower = raw_err.to_lowercase();
    let clean = raw_err.trim();
    if lower.contains("access denied") {
        return format!(
            "Autentikasi MySQL ditolak untuk user '{user}' di {host}:{port}. Periksa Username & Password MySQL pada System Settings -> Database Accounts. ({clean})"
        );
    }
    if lower.contains("can't connect to") || lower.contains("cannot connect") || lower.contains("2002") || lower.contains("2003") {
        return format!(
            "Tidak dapat terhubung ke server MySQL di {host}:{port}. Pastikan layanan MySQL sudah aktif di tab System Metrics -> Stack Services. ({clean})"
        );
    }
    format!("Operasi MySQL gagal: {clean}")
}

fn ensure_mysql_database(
    ws: &WorkspacePaths,
    settings: &SettingsV2,
    sanitized_db: &str,
) -> Result<DbCreateOutcome, String> {
    let mysql_bin = resolve_mysql_bin(ws, settings, None).ok_or_else(|| {
        "Binary MySQL CLI (mysql) tidak ditemukan di sistem. Pastikan MySQL/MariaDB sudah terinstal atau atur lokasi 'MySQL Bin' di System Settings -> General Settings.".to_string()
    })?;

    let creds = &settings.db_credentials.mysql;
    let port = if settings.db_settings.mysql_port == 0 {
        3306
    } else {
        settings.db_settings.mysql_port
    };
    let eff_host = if creds.host.trim().is_empty() {
        "127.0.0.1"
    } else {
        creds.host.trim()
    };
    let eff_user = if creds.user.trim().is_empty() {
        "root"
    } else {
        creds.user.trim()
    };

    if is_loopback_host(eff_host) && !is_local_db_port_reachable(port) {
        return Err(format!(
            "Layanan MySQL tidak aktif pada port {port}. Silakan nyalakan service MySQL terlebih dahulu di tab System Metrics -> Stack Services."
        ));
    }

    let (base_args, env) = build_mysql_args_and_env(&mysql_bin, creds, port);
    let timeout = Duration::from_secs(10);

    let mut check_args = base_args.clone();
    check_args.extend([
        "-N".to_string(),
        "-B".to_string(),
        "-e".to_string(),
        format!(
            "SELECT SCHEMA_NAME FROM INFORMATION_SCHEMA.SCHEMATA WHERE LOWER(SCHEMA_NAME) = LOWER('{sanitized_db}');"
        ),
    ]);

    let (ok, stdout, stderr) =
        run_cli_with_timeout(&mysql_bin, &check_args, Some(&env), timeout)?;
    if !ok {
        return Err(format_mysql_error(&stderr, eff_host, port, eff_user));
    }
    if contains_exact_line_ci(&stdout, sanitized_db) {
        return Ok(DbCreateOutcome {
            db_name: sanitized_db.to_string(),
            existed: true,
        });
    }

    let mut create_args = base_args;
    create_args.extend([
        "-e".to_string(),
        format!("CREATE DATABASE IF NOT EXISTS `{sanitized_db}`;"),
    ]);
    let (ok2, _out2, stderr2) =
        run_cli_with_timeout(&mysql_bin, &create_args, Some(&env), timeout)?;
    if !ok2 {
        return Err(format_mysql_error(&stderr2, eff_host, port, eff_user));
    }

    Ok(DbCreateOutcome {
        db_name: sanitized_db.to_string(),
        existed: false,
    })
}

fn percent_encode_userinfo(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn build_mongodb_uri(creds: &DbCredentials, port: u16, with_timeout_param: bool) -> String {
    let eff_host = if creds.host.trim().is_empty() {
        "127.0.0.1"
    } else {
        creds.host.trim()
    };
    let eff_port = if port == 0 { 27017 } else { port };
    let auth = if !creds.user.trim().is_empty() && !creds.pass.is_empty() {
        format!(
            "{}:{}@",
            percent_encode_userinfo(creds.user.trim()),
            percent_encode_userinfo(&creds.pass)
        )
    } else {
        String::new()
    };
    if with_timeout_param {
        format!("mongodb://{auth}{eff_host}:{eff_port}/admin?connectTimeoutMS=3000&serverSelectionTimeoutMS=3000")
    } else {
        format!("mongodb://{auth}{eff_host}:{eff_port}/admin")
    }
}

fn ensure_mongodb_database(
    ws: &WorkspacePaths,
    settings: &SettingsV2,
    sanitized_db: &str,
) -> Result<DbCreateOutcome, String> {
    let mongo_bin = resolve_mongodb_bin(ws, settings, None).ok_or_else(|| {
        "Binary MongoDB Shell (mongosh) tidak ditemukan di sistem. Pastikan mongosh sudah terinstal atau atur lokasi 'MongoDB Bin' di System Settings -> General Settings.".to_string()
    })?;

    let creds = &settings.db_credentials.mongodb;
    let port = if settings.db_settings.mongodb_port == 0 {
        27017
    } else {
        settings.db_settings.mongodb_port
    };
    let eff_host = if creds.host.trim().is_empty() {
        "127.0.0.1"
    } else {
        creds.host.trim()
    };

    if is_loopback_host(eff_host) && !is_local_db_port_reachable(port) {
        return Err(format!(
            "Layanan MongoDB tidak aktif pada port {port}. Silakan nyalakan service MongoDB terlebih dahulu di tab System Metrics -> Stack Services."
        ));
    }

    let uri = build_mongodb_uri(creds, port, true);
    let env = proc_util::env_with_prepended_path(HashMap::new(), &mongo_bin);
    let timeout = Duration::from_secs(10);

    let check_args = vec![
        uri.clone(),
        "--quiet".to_string(),
        "--eval".to_string(),
        format!("db.getMongo().getDBNames().includes('{sanitized_db}')"),
    ];
    if let Ok((true, out, _)) =
        run_cli_with_timeout(&mongo_bin, &check_args, Some(&env), timeout)
    {
        if out.trim() == "true" {
            return Ok(DbCreateOutcome {
                db_name: sanitized_db.to_string(),
                existed: true,
            });
        }
    }

    let create_args = vec![
        uri,
        "--quiet".to_string(),
        "--eval".to_string(),
        format!("db.getSiblingDB('{sanitized_db}').createCollection('init')"),
    ];
    let (ok, stdout, stderr) =
        run_cli_with_timeout(&mongo_bin, &create_args, Some(&env), timeout)?;
    if !ok {
        let detail = if stderr.trim().is_empty() {
            stdout.trim()
        } else {
            stderr.trim()
        };
        return Err(format!("Gagal membuat database MongoDB '{sanitized_db}': {detail}"));
    }

    Ok(DbCreateOutcome {
        db_name: sanitized_db.to_string(),
        existed: false,
    })
}

/// Ensures database `db_<sanitized_project_name>` exists on the target database engine
/// (`"pgsql"`, `"mysql"`, or `"mongodb"`), creating it if missing.
pub fn ensure_database(
    ws: &WorkspacePaths,
    db_type: &str,
    project_name: &str,
) -> Result<DbCreateOutcome, String> {
    let sanitized_db = sanitize_db_name(project_name)
        .ok_or_else(|| format!("Nama database tidak valid dari nama proyek '{project_name}'."))?;

    let settings = ws.load_settings();
    match db_type.trim().to_lowercase().as_str() {
        "pgsql" | "postgres" | "postgresql" => {
            ensure_pgsql_database(ws, &settings, &sanitized_db)
        }
        "mysql" | "mariadb" => ensure_mysql_database(ws, &settings, &sanitized_db),
        "mongodb" | "mongo" => ensure_mongodb_database(ws, &settings, &sanitized_db),
        other => Err(format!(
            "Tipe database '{other}' belum didukung untuk pembuatan otomatis."
        )),
    }
}

pub fn create_database_action(
    ws: &WorkspacePaths,
    db_type: &str,
    project_name: &str,
) -> DbCreateResult {
    let norm_type = db_type.trim().to_lowercase();
    let engine_label = match norm_type.as_str() {
        "pgsql" | "postgres" | "postgresql" => "PostgreSQL",
        "mysql" | "mariadb" => "MySQL",
        "mongodb" | "mongo" => "MongoDB",
        other => other,
    };

    match ensure_database(ws, db_type, project_name) {
        Ok(outcome) => {
            let message = if outcome.existed {
                format!(
                    "Database {engine_label} '{}' sudah tersedia.",
                    outcome.db_name
                )
            } else {
                format!(
                    "Database {engine_label} '{}' berhasil dibuat.",
                    outcome.db_name
                )
            };
            DbCreateResult {
                success: true,
                db_name: outcome.db_name,
                existed: outcome.existed,
                message,
            }
        }
        Err(err) => DbCreateResult {
            success: false,
            db_name: sanitize_db_name(project_name).unwrap_or_default(),
            existed: false,
            message: err,
        },
    }
}

pub fn test_connection_action(
    ws: &WorkspacePaths,
    db_type: &str,
    override_creds: Option<DbCredentials>,
    override_port: Option<u16>,
    override_bin: Option<String>,
) -> ActionResult {
    let settings = ws.load_settings();
    let bin_ref = override_bin.as_deref().filter(|s| !s.trim().is_empty());
    let timeout = Duration::from_secs(8);

    match db_type.trim().to_lowercase().as_str() {
        "pgsql" | "postgres" | "postgresql" => {
            let Some(pgsql_bin) = resolve_pgsql_bin(ws, &settings, bin_ref) else {
                return ActionResult {
                    success: false,
                    implemented: true,
                    message: "Binary PostgreSQL CLI (psql) tidak ditemukan. Atur lokasi 'PgSQL Bin' di System Settings -> General Settings.".to_string(),
                };
            };
            let creds = override_creds.unwrap_or_else(|| settings.db_credentials.pgsql.clone());
            let port = override_port
                .filter(|&p| p > 0)
                .unwrap_or(settings.db_settings.pgsql_port);
            let eff_port = if port == 0 { 5432 } else { port };
            let eff_host = if creds.host.trim().is_empty() {
                "127.0.0.1".to_string()
            } else {
                creds.host.trim().to_string()
            };
            let eff_user = if creds.user.trim().is_empty() {
                "postgres".to_string()
            } else {
                creds.user.trim().to_string()
            };

            match run_psql_sql(&pgsql_bin, &creds, eff_port, "SELECT 1;", true, timeout) {
                Ok(_) => ActionResult {
                    success: true,
                    implemented: true,
                    message: format!(
                        "Koneksi PostgreSQL berhasil ({eff_host}:{eff_port}, user '{eff_user}')."
                    ),
                },
                Err(message) => ActionResult {
                    success: false,
                    implemented: true,
                    message,
                },
            }
        }

        "mysql" | "mariadb" => {
            let Some(mysql_bin) = resolve_mysql_bin(ws, &settings, bin_ref) else {
                return ActionResult {
                    success: false,
                    implemented: true,
                    message: "Binary MySQL CLI (mysql) tidak ditemukan. Atur lokasi 'MySQL Bin' di System Settings -> General Settings.".to_string(),
                };
            };
            let creds = override_creds.unwrap_or_else(|| settings.db_credentials.mysql.clone());
            let port = override_port
                .filter(|&p| p > 0)
                .unwrap_or(settings.db_settings.mysql_port);
            let eff_port = if port == 0 { 3306 } else { port };
            let eff_host = if creds.host.trim().is_empty() {
                "127.0.0.1".to_string()
            } else {
                creds.host.trim().to_string()
            };
            let eff_user = if creds.user.trim().is_empty() {
                "root".to_string()
            } else {
                creds.user.trim().to_string()
            };

            if is_loopback_host(&eff_host) && !is_local_db_port_reachable(eff_port) {
                return ActionResult {
                    success: false,
                    implemented: true,
                    message: format!(
                        "Layanan MySQL tidak aktif pada port {eff_port}. Silakan nyalakan service MySQL terlebih dahulu."
                    ),
                };
            }

            let (mut args, env) = build_mysql_args_and_env(&mysql_bin, &creds, eff_port);
            args.extend(["-N".to_string(), "-B".to_string(), "-e".to_string(), "SELECT 1;".to_string()]);
            match run_cli_with_timeout(&mysql_bin, &args, Some(&env), timeout) {
                Ok((true, _, _)) => ActionResult {
                    success: true,
                    implemented: true,
                    message: format!(
                        "Koneksi MySQL berhasil ({eff_host}:{eff_port}, user '{eff_user}')."
                    ),
                },
                Ok((false, _out, stderr)) => ActionResult {
                    success: false,
                    implemented: true,
                    message: format_mysql_error(&stderr, &eff_host, eff_port, &eff_user),
                },
                Err(message) => ActionResult {
                    success: false,
                    implemented: true,
                    message,
                },
            }
        }

        "mongodb" | "mongo" => {
            let Some(mongo_bin) = resolve_mongodb_bin(ws, &settings, bin_ref) else {
                return ActionResult {
                    success: false,
                    implemented: true,
                    message: "Binary MongoDB Shell (mongosh) tidak ditemukan. Atur lokasi 'MongoDB Bin' di System Settings -> General Settings.".to_string(),
                };
            };
            let creds = override_creds.unwrap_or_else(|| settings.db_credentials.mongodb.clone());
            let port = override_port
                .filter(|&p| p > 0)
                .unwrap_or(settings.db_settings.mongodb_port);
            let eff_port = if port == 0 { 27017 } else { port };
            let eff_host = if creds.host.trim().is_empty() {
                "127.0.0.1".to_string()
            } else {
                creds.host.trim().to_string()
            };

            if is_loopback_host(&eff_host) && !is_local_db_port_reachable(eff_port) {
                return ActionResult {
                    success: false,
                    implemented: true,
                    message: format!(
                        "Layanan MongoDB tidak aktif pada port {eff_port}. Silakan nyalakan service MongoDB terlebih dahulu."
                    ),
                };
            }

            let uri = build_mongodb_uri(&creds, eff_port, true);
            let env = proc_util::env_with_prepended_path(HashMap::new(), &mongo_bin);
            let args = vec![
                uri,
                "--quiet".to_string(),
                "--eval".to_string(),
                "db.adminCommand('ping')".to_string(),
            ];
            match run_cli_with_timeout(&mongo_bin, &args, Some(&env), timeout) {
                Ok((true, _, _)) => ActionResult {
                    success: true,
                    implemented: true,
                    message: format!("Koneksi MongoDB berhasil ({eff_host}:{eff_port})."),
                },
                Ok((false, stdout, stderr)) => {
                    let detail = if stderr.trim().is_empty() {
                        stdout.trim()
                    } else {
                        stderr.trim()
                    };
                    ActionResult {
                        success: false,
                        implemented: true,
                        message: format!("Koneksi MongoDB gagal: {detail}"),
                    }
                }
                Err(message) => ActionResult {
                    success: false,
                    implemented: true,
                    message,
                },
            }
        }

        other => ActionResult {
            success: false,
            implemented: false,
            message: format!("Tipe database '{other}' tidak dikenali."),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_db_names_compatibly_with_legacy() {
        assert_eq!(sanitize_db_name("presensi").as_deref(), Some("db_presensi"));
        assert_eq!(
            sanitize_db_name("presensi-geo").as_deref(),
            Some("db_presensigeo")
        );
        assert_eq!(
            sanitize_db_name("My-Rust_App").as_deref(),
            Some("db_myrust_app")
        );
        assert_eq!(
            sanitize_db_name("go-service-1").as_deref(),
            Some("db_goservice1")
        );
        assert_eq!(
            sanitize_db_name("ExamDigital Pro").as_deref(),
            Some("db_examdigitalpro")
        );
        assert_eq!(sanitize_db_name("---"), None);

        let very_long = "a".repeat(100);
        let sanitized = sanitize_db_name(&very_long).expect("valid");
        assert_eq!(sanitized.len(), 63);
        assert!(sanitized.starts_with("db_"));
    }

    #[test]
    fn matches_exact_database_line_case_insensitively() {
        assert!(!contains_exact_line_ci(
            "db_presensigeo\ndb_todonext\n",
            "db_presensi"
        ));
        assert!(!contains_exact_line_ci("db_todonext\r\n", "db_todo"));
        assert!(contains_exact_line_ci(
            "  db_presensi  \r\ndb_presensigeo\r\n",
            "db_presensi"
        ));
        assert!(contains_exact_line_ci("DB_PRESENSI\n", "db_presensi"));
        assert!(!contains_exact_line_ci("", "db_presensi"));
    }

    #[test]
    fn resolves_sibling_psql_when_pointed_to_dir_or_server_daemon() {
        let tmp = std::env::temp_dir().join(format!(
            "webdevdock_pgbin_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&tmp);
        let bin_dir = tmp.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();

        let psql_name = if cfg!(windows) { "psql.exe" } else { "psql" };
        let daemon_name = if cfg!(windows) {
            "postgres.exe"
        } else {
            "postgres"
        };
        let psql_file = bin_dir.join(psql_name);
        let daemon_file = bin_dir.join(daemon_name);
        fs::write(&psql_file, b"dummy").unwrap();
        fs::write(&daemon_file, b"dummy").unwrap();

        let expected: &[&str] = if cfg!(windows) {
            &["psql.exe", "psql"]
        } else {
            &["psql"]
        };

        // Directory root -> resolves bin/psql(.exe)
        assert_eq!(
            check_candidate_exe(&tmp.to_string_lossy(), expected),
            Some(psql_file.clone())
        );
        // Bin directory -> resolves psql(.exe)
        assert_eq!(
            check_candidate_exe(&bin_dir.to_string_lossy(), expected),
            Some(psql_file.clone())
        );
        // Pointed to postgres(.exe) daemon -> resolves sibling psql(.exe)
        assert_eq!(
            check_candidate_exe(&daemon_file.to_string_lossy(), expected),
            Some(psql_file)
        );

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    #[ignore = "Live integration smoke test creating & dropping a temp PostgreSQL DB"]
    fn live_pgsql_create_and_cleanup() {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .expect("Local-Server root")
            .to_path_buf();
        let ws = WorkspacePaths::from_base_dir(base);
        let settings = ws.load_settings();

        // 1. Test connection
        let conn = test_connection_action(&ws, "pgsql", None, None, None);
        assert!(conn.success, "PgSQL test_connection failed: {}", conn.message);

        // 2. Create temporary DB (first time -> existed == false)
        let temp_proj = format!("wdd_pg_autotest_{}", std::process::id());
        let expected_db = sanitize_db_name(&temp_proj).unwrap();
        let pgsql_bin = resolve_pgsql_bin(&ws, &settings, None).expect("psql bin");

        // Ensure clean slate
        let _ = run_psql_sql(
            &pgsql_bin,
            &settings.db_credentials.pgsql,
            settings.db_settings.pgsql_port,
            &format!("DROP DATABASE IF EXISTS \"{expected_db}\";"),
            false,
            Duration::from_secs(10),
        );

        let first = ensure_database(&ws, "pgsql", &temp_proj).expect("create temp pg db");
        assert_eq!(first.db_name, expected_db);
        assert!(!first.existed, "First creation should report existed=false");

        // 3. Second call -> existed == true (idempotent)
        let second = ensure_database(&ws, "pgsql", &temp_proj).expect("ensure existing pg db");
        assert_eq!(second.db_name, expected_db);
        assert!(second.existed, "Second call should report existed=true");

        // 4. Clean up temporary DB
        run_psql_sql(
            &pgsql_bin,
            &settings.db_credentials.pgsql,
            settings.db_settings.pgsql_port,
            &format!("DROP DATABASE IF EXISTS \"{expected_db}\";"),
            false,
            Duration::from_secs(10),
        )
        .expect("cleanup temp pg db");
    }
}
