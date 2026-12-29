use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use chrono::Utc;
use serde::{Deserialize, Serialize};

use crate::config::WorkspacePaths;
use crate::core::{proc_util, projects};
use crate::models::ActionResult;
use crate::platform;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChildPidRecord {
    pub pid: u32,
    pub label: String,
    pub port: String,
    pub script: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PidRecord {
    pub pid: u32,
    pub name: String,
    pub port: String,
    pub script: String,
    pub started_at: String,
    #[serde(default)]
    pub children: Vec<ChildPidRecord>,
}

fn pid_file_path(ws: &WorkspacePaths, name: &str) -> PathBuf {
    ws.legacy_pm2_dir.join("pids").join(format!("{name}.json"))
}

fn logs_dir_path(ws: &WorkspacePaths) -> PathBuf {
    ws.legacy_pm2_dir.join("logs")
}

pub fn is_tracked_pid_active(ws: &WorkspacePaths, name: &str) -> bool {
    let pid_file = pid_file_path(ws, name);
    let Ok(raw) = fs::read_to_string(&pid_file) else {
        return false;
    };
    let Ok(rec) = serde_json::from_str::<PidRecord>(&raw) else {
        return false;
    };
    let main_alive = proc_util::is_pid_running(rec.pid);
    let any_child_alive = rec
        .children
        .iter()
        .any(|c| proc_util::is_pid_running(c.pid));
    if main_alive || any_child_alive {
        true
    } else {
        let _ = fs::remove_file(&pid_file);
        false
    }
}

fn resolve_node_exe(ws: &WorkspacePaths) -> PathBuf {
    let bin_name = if cfg!(windows) { "node.exe" } else { "node" };
    let local = ws.bin_dir.join("nodejs").join(bin_name);
    if local.exists() {
        return local;
    }
    if let Ok(found) = which::which("node") {
        return found;
    }
    PathBuf::from("node")
}

pub fn resolve_npm_exe(ws: &WorkspacePaths) -> PathBuf {
    let npm_name = if cfg!(windows) { "npm.cmd" } else { "npm" };
    let node_exe = resolve_node_exe(ws);
    if let Some(parent) = node_exe.parent() {
        let sibling = parent.join(npm_name);
        if sibling.is_file() {
            return sibling;
        }
    }
    let local = ws.bin_dir.join("nodejs").join(npm_name);
    if local.is_file() {
        return local;
    }
    if let Ok(found) = which::which("npm") {
        return found;
    }
    PathBuf::from(npm_name)
}

pub fn run_npm_install(ws: &WorkspacePaths, dir: &Path) -> Result<(), String> {
    if !dir.join("package.json").is_file() {
        return Err(format!("package.json tidak ditemukan di {}", dir.display()));
    }
    let node_exe = resolve_node_exe(ws);
    let npm_exe = resolve_npm_exe(ws);
    let env = proc_util::env_with_prepended_path(HashMap::new(), &node_exe);
    let (ok, out, err) = proc_util::run_hidden_output(
        &npm_exe,
        &["install", "--no-audit", "--no-fund"],
        Some(dir),
        Some(&env),
    )
    .map_err(|e| format!("Gagal menjalankan npm install di {}: {e}", dir.display()))?;

    if ok {
        return Ok(());
    }
    let detail = if !err.trim().is_empty() {
        err.lines()
            .filter(|l| !l.trim().is_empty())
            .rev()
            .take(5)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        out.lines()
            .filter(|l| !l.trim().is_empty())
            .rev()
            .take(5)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n")
    };
    Err(format!(
        "npm install gagal di {}: {}",
        dir.display(),
        if detail.is_empty() {
            "periksa koneksi internet / npm".to_string()
        } else {
            detail
        }
    ))
}

fn resolve_cargo_exe(ws: &WorkspacePaths) -> PathBuf {
    if let Ok(found) = which::which("cargo") {
        return found;
    }
    let bin_name = if cfg!(windows) { "cargo.exe" } else { "cargo" };
    let mut candidates = Vec::new();
    if let Ok(cargo_home) = std::env::var("CARGO_HOME") {
        candidates.push(PathBuf::from(cargo_home).join("bin").join(bin_name));
    }
    if let Ok(home) = std::env::var("HOME") {
        candidates.push(PathBuf::from(home).join(".cargo").join("bin").join(bin_name));
    }
    if let Ok(profile) = std::env::var("USERPROFILE") {
        candidates.push(
            PathBuf::from(profile)
                .join(".cargo")
                .join("bin")
                .join(bin_name),
        );
    }
    candidates.push(ws.bin_dir.join("cargo").join("bin").join(bin_name));
    candidates.push(ws.bin_dir.join("rust").join("bin").join(bin_name));
    #[cfg(target_os = "windows")]
    candidates.push(PathBuf::from(r"C:\ProgramData\chocolatey\bin\cargo.exe"));

    for c in candidates {
        if c.exists() {
            return c;
        }
    }
    PathBuf::from("cargo")
}

fn resolve_go_exe(ws: &WorkspacePaths) -> PathBuf {
    if let Ok(found) = which::which("go") {
        return found;
    }
    let bin_name = if cfg!(windows) { "go.exe" } else { "go" };
    let mut candidates = Vec::new();
    if let Ok(goroot) = std::env::var("GOROOT") {
        candidates.push(PathBuf::from(goroot).join("bin").join(bin_name));
    }
    #[cfg(target_os = "windows")]
    candidates.push(PathBuf::from(r"C:\Program Files\Go\bin\go.exe"));
    #[cfg(target_os = "linux")]
    candidates.push(PathBuf::from("/usr/local/go/bin/go"));
    candidates.push(ws.bin_dir.join("go").join("bin").join(bin_name));

    for c in candidates {
        if c.exists() {
            return c;
        }
    }
    PathBuf::from("go")
}

#[derive(Debug, Clone)]
struct NodeEntry {
    script_path: PathBuf,
    args: Vec<String>,
    node_env: String,
}

fn find_node_bin(work_dir: &Path, project_root: &Path, parts: &[&str]) -> Option<PathBuf> {
    let mut local = work_dir.join("node_modules");
    for p in parts {
        local.push(p);
    }
    if local.exists() {
        return Some(local);
    }
    if work_dir != project_root {
        let mut hoisted = project_root.join("node_modules");
        for p in parts {
            hoisted.push(p);
        }
        if hoisted.exists() {
            return Some(hoisted);
        }
    }
    None
}

fn ensure_node_bin(
    ws: &WorkspacePaths,
    dir: &Path,
    project_root: &Path,
    parts: &[&str],
) -> Result<Option<PathBuf>, String> {
    if let Some(found) = find_node_bin(dir, project_root, parts) {
        return Ok(Some(found));
    }
    if dir.join("package.json").is_file() {
        run_npm_install(ws, dir)?;
        return Ok(find_node_bin(dir, project_root, parts));
    }
    Ok(None)
}

fn detect_node_entry(
    ws: &WorkspacePaths,
    name: &str,
    dir: &Path,
    project_root: &Path,
    effective_port: &str,
) -> Result<Option<NodeEntry>, String> {
    let pkg_path = dir.join("package.json");
    let Ok(pkg_raw) = fs::read_to_string(&pkg_path) else {
        return Ok(None);
    };
    let pkg: serde_json::Value = serde_json::from_str(&pkg_raw)
        .map_err(|e| format!("package.json tidak valid di {}: {e}", dir.display()))?;

    let has_dep = |k: &str| {
        pkg.get("dependencies").and_then(|d| d.get(k)).is_some()
            || pkg.get("devDependencies").and_then(|d| d.get(k)).is_some()
    };
    let start_script = pkg
        .get("scripts")
        .and_then(|s| s.get("start"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let mut script_path: Option<PathBuf> = None;
    let mut args: Vec<String> = Vec::new();
    let mut node_env = "production".to_string();

    if has_dep("next") {
        let Some(next_bin) =
            ensure_node_bin(ws, dir, project_root, &["next", "dist", "bin", "next"])?
        else {
            return Err(format!(
                "Next.js tidak ditemukan di {name}. Jalankan 'npm install' di folder proyek terlebih dahulu."
            ));
        };
        script_path = Some(next_bin);
        if dir.join(".next").join("BUILD_ID").exists() {
            args = vec![
                "start".into(),
                "-p".into(),
                effective_port.into(),
                "-H".into(),
                "127.0.0.1".into(),
            ];
        } else {
            args = vec![
                "dev".into(),
                "-p".into(),
                effective_port.into(),
                "-H".into(),
                "127.0.0.1".into(),
            ];
            node_env = "development".to_string();
        }
    } else if has_dep("astro") {
        let ssr_entry = dir.join("dist").join("server").join("entry.mjs");
        if ssr_entry.exists() {
            script_path = Some(ssr_entry);
        } else {
            let Some(astro_bin) =
                ensure_node_bin(ws, dir, project_root, &["astro", "astro.js"])?
            else {
                return Err(format!(
                    "Astro tidak ditemukan di {name}. Jalankan 'npm install' di folder proyek terlebih dahulu."
                ));
            };
            script_path = Some(astro_bin);
            let allowed = format!("{},localhost,127.0.0.1", projects::project_subdomain(name));
            if dir.join("dist").join("index.html").exists() {
                args = vec![
                    "preview".into(),
                    "--port".into(),
                    effective_port.into(),
                    "--host".into(),
                    "127.0.0.1".into(),
                    "--allowed-hosts".into(),
                    allowed,
                ];
            } else {
                args = vec![
                    "dev".into(),
                    "--port".into(),
                    effective_port.into(),
                    "--host".into(),
                    "127.0.0.1".into(),
                    "--allowed-hosts".into(),
                    allowed,
                ];
                node_env = "development".to_string();
            }
        }
    } else if has_dep("vite") && (start_script.is_empty() || start_script.contains("vite")) {
        let Some(vite_bin) =
            ensure_node_bin(ws, dir, project_root, &["vite", "bin", "vite.js"])?
        else {
            return Err(format!(
                "Vite tidak ditemukan di {}. Jalankan 'npm install' di folder tersebut terlebih dahulu.",
                dir.display()
            ));
        };
        let vite_port = if effective_port.trim().is_empty() {
            "5173"
        } else {
            effective_port.trim()
        };
        script_path = Some(vite_bin);
        args = vec![
            "--port".into(),
            vite_port.into(),
            "--host".into(),
            "127.0.0.1".into(),
            "--strictPort".into(),
        ];
        node_env = "development".to_string();
    } else if !start_script.is_empty() {
        if start_script.contains("next") {
            if let Some(next_bin) =
                ensure_node_bin(ws, dir, project_root, &["next", "dist", "bin", "next"])?
            {
                script_path = Some(next_bin);
                args = vec![
                    "start".into(),
                    "-p".into(),
                    effective_port.into(),
                    "-H".into(),
                    "127.0.0.1".into(),
                ];
            }
        } else if let Some(rest) = start_script
            .strip_prefix("node ")
            .or_else(|| start_script.strip_prefix("nodemon "))
        {
            let first = rest.split_whitespace().next().unwrap_or("").trim();
            if !first.is_empty() {
                script_path = Some(dir.join(first));
            }
        }
    }

    if script_path.is_none() {
        for cand in ["index.js", "server.js", "app.js", "main.js"] {
            let p = dir.join(cand);
            if p.exists() {
                script_path = Some(p);
                break;
            }
        }
    }

    Ok(script_path.map(|sp| NodeEntry {
        script_path: sp,
        args,
        node_env,
    }))
}

fn collect_sub_app_dirs(project_path: &Path) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let mut seen = HashSet::new();

    // 1. Monorepo `apps/*` subdirectories
    if let Ok(entries) = fs::read_dir(project_path.join("apps")) {
        for entry in entries.flatten() {
            let d = entry.path();
            if d.is_dir() && d.join("package.json").exists() && seen.insert(d.clone()) {
                dirs.push(d);
            }
        }
    }

    // 2. Direct child directories containing package.json (frontend, admin, cbt, web, client, etc.)
    if let Ok(entries) = fs::read_dir(project_path) {
        for entry in entries.flatten() {
            let d = entry.path();
            if !d.is_dir() {
                continue;
            }
            let Some(name) = d.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            let lower = name.to_lowercase();
            if lower.starts_with('.')
                || matches!(
                    lower.as_str(),
                    "node_modules"
                        | "shared"
                        | "packages"
                        | "target"
                        | "dist"
                        | "build"
                        | "ssl"
                        | "storage"
                        | "docs"
                        | "scripts"
                        | "packaging"
                        | "backup"
                        | "public"
                        | "src"
                )
            {
                continue;
            }
            // Skip native/mobile/desktop wrapper folders (e.g. exambro-desktop, cbt-desktop)
            if lower.contains("desktop")
                || lower.contains("android")
                || lower.contains("mobile")
                || lower.contains("exambro")
            {
                continue;
            }
            if d.join("package.json").exists() && seen.insert(d.clone()) {
                dirs.push(d);
            }
        }
    }

    dirs.sort();
    dirs
}

fn sub_app_config_blob(dir: &Path) -> String {
    let mut blob = fs::read_to_string(dir.join("package.json")).unwrap_or_default();
    for cfg in [
        "vite.config.ts",
        "vite.config.js",
        "vite.config.mjs",
        "vite.config.cjs",
        "next.config.ts",
        "next.config.mjs",
        "next.config.js",
        "astro.config.mjs",
        "astro.config.ts",
    ] {
        if let Ok(raw) = fs::read_to_string(dir.join(cfg)) {
            blob.push('\n');
            blob.push_str(&raw);
        }
    }
    blob
}

fn find_monorepo_sub_app(name: &str, project_path: &Path, port: &str) -> Option<PathBuf> {
    let candidates = collect_sub_app_dirs(project_path);
    if candidates.is_empty() {
        return None;
    }

    let name_lower = name.to_lowercase();
    let mut best: Option<(i32, PathBuf)> = None;
    for dir in candidates {
        let blob = sub_app_config_blob(&dir);
        let pkg_name = fs::read_to_string(dir.join("package.json"))
            .ok()
            .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
            .and_then(|v| v.get("name").and_then(|n| n.as_str()).map(str::to_string))
            .unwrap_or_default();
        let mut score = 0;
        if pkg_name.eq_ignore_ascii_case(name) {
            score += 10;
        }
        if !port.is_empty() && blob.contains(port) {
            score += 8;
        }
        if let Some(base) = dir.file_name().and_then(|s| s.to_str()) {
            let bl = base.to_lowercase();
            if !bl.is_empty() && name_lower.contains(&bl) {
                score += 4;
            }
            if matches!(bl.as_str(), "frontend" | "web" | "client") {
                score += 2;
            }
        }
        if best.as_ref().map(|(s, _)| score > *s).unwrap_or(true) {
            best = Some((score, dir));
        }
    }
    best.map(|(_, d)| d)
}

/// Maps multi-upstream vhost ports (e.g. 6612 -> frontend/, 6613 -> admin/, 6614 -> cbt/)
/// to matching Node/Vite sub-apps inside `project_path`.
fn match_sub_apps_for_vhost_ports(
    project_path: &Path,
    vhost: &projects::VhostProxyInfo,
) -> Vec<(u16, PathBuf)> {
    let sub_dirs = collect_sub_app_dirs(project_path);
    if sub_dirs.is_empty() {
        return Vec::new();
    }

    let blobs: Vec<(PathBuf, String, String)> = sub_dirs
        .into_iter()
        .map(|d| {
            let base = d
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();
            let blob = sub_app_config_blob(&d);
            (d, base, blob)
        })
        .collect();

    let mut used_dirs = HashSet::new();
    let mut matched = Vec::new();

    for &port in &vhost.all_ports {
        let port_str = port.to_string();
        let loc_hint: Option<String> = vhost
            .entries
            .iter()
            .find(|(_, p)| *p == port)
            .map(|(loc, _)| loc.trim_matches('/').to_lowercase());

        // Skip API / Swagger ports — those belong to the Rust/Go/Node backend
        if matches!(loc_hint.as_deref(), Some("api") | Some("swagger-ui")) {
            continue;
        }

        let mut best: Option<(i32, PathBuf)> = None;
        for (dir, base, blob) in &blobs {
            if used_dirs.contains(dir) {
                continue;
            }
            let mut score = 0;
            if blob.contains(&port_str) {
                score += 12;
            }
            if let Some(hint) = &loc_hint {
                if !hint.is_empty() && base == hint {
                    score += 8;
                } else if hint.is_empty() && matches!(base.as_str(), "frontend" | "web" | "client")
                {
                    score += 6;
                }
            }
            if score > 0 && best.as_ref().map(|(s, _)| score > *s).unwrap_or(true) {
                best = Some((score, dir.clone()));
            }
        }

        if let Some((_, dir)) = best {
            used_dirs.insert(dir.clone());
            matched.push((port, dir));
        }
    }

    matched
}

fn read_env_origin_map(project_path: &Path) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Ok(raw) = fs::read_to_string(project_path.join(".env_origin")) else {
        return map;
    };
    for line in raw.lines() {
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim().to_uppercase();
            let val = v.trim();
            if !key.is_empty() && !val.is_empty() {
                map.insert(key, val.to_string());
            }
        }
    }
    map
}

fn read_env_node_port(project_path: &Path) -> Option<String> {
    read_env_origin_map(project_path).get("NODE_PORT").cloned()
}

/// Returns true when a project directory has no user source files yet
/// (only WebDevDock metadata like `.env_origin` or dotfiles).
fn is_project_dir_empty_for_scaffold(project_path: &Path) -> bool {
    let Ok(entries) = fs::read_dir(project_path) else {
        return false;
    };
    for entry in entries.flatten() {
        let fname = entry.file_name().to_string_lossy().to_string();
        if fname.starts_with('.') || fname.eq_ignore_ascii_case("ssl") {
            continue;
        }
        return false;
    }
    true
}

fn wait_port_closed(port: u16, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if !platform::is_local_port_open(port) {
            return true;
        }
        thread::sleep(Duration::from_millis(120));
    }
    !platform::is_local_port_open(port)
}

fn wait_port_ready(port: u16, watched_pids: &[u32], timeout: Duration) -> (bool, bool) {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if port > 0 && platform::is_local_port_open(port) {
            return (true, true);
        }
        let any_alive = watched_pids.iter().any(|&p| proc_util::is_pid_running(p));
        if !any_alive {
            return (false, false);
        }
        thread::sleep(Duration::from_millis(250));
    }
    let port_open = port > 0 && platform::is_local_port_open(port);
    let any_alive = watched_pids.iter().any(|&p| proc_util::is_pid_running(p));
    (port_open, any_alive)
}

fn read_tail(path: &Path, lines: usize) -> String {
    let Ok(raw) = fs::read_to_string(path) else {
        return String::new();
    };
    let all: Vec<&str> = raw.lines().filter(|l| !l.trim().is_empty()).collect();
    let start = all.len().saturating_sub(lines);
    all[start..].join("\n")
}

fn spawn_node_service(
    ws: &WorkspacePaths,
    work_dir: &Path,
    entry: &NodeEntry,
    port: &str,
    out_log: &Path,
    err_log: &Path,
) -> Result<u32, String> {
    let node_exe = resolve_node_exe(ws);
    let mut spawn_args = vec![entry.script_path.to_string_lossy().to_string()];
    spawn_args.extend(entry.args.clone());

    let mut env = HashMap::new();
    env.insert("HOST".to_string(), "127.0.0.1".to_string());
    env.insert("HOSTNAME".to_string(), "127.0.0.1".to_string());
    env.insert("PORT".to_string(), port.to_string());
    env.insert("VITE_PORT".to_string(), port.to_string());
    env.insert("NODE_ENV".to_string(), entry.node_env.clone());
    let env = proc_util::env_with_prepended_path(env, &node_exe);

    proc_util::spawn_detached(
        &node_exe,
        &spawn_args,
        Some(work_dir),
        Some(&env),
        Some(out_log),
        Some(err_log),
    )
}

fn parse_cargo_toml_bin_name(cargo_toml: &Path, preferred_name: &str) -> Option<String> {
    let raw = fs::read_to_string(cargo_toml).ok()?;
    let mut section = String::new();
    let mut default_run: Option<String> = None;
    let mut pkg_name: Option<String> = None;
    let mut bin_names: Vec<String> = Vec::new();

    for raw_line in raw.lines() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line.to_string();
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            let val = v.trim().trim_matches('"').trim_matches('\'').to_string();
            if val.is_empty() {
                continue;
            }
            match (section.as_str(), key) {
                ("[package]", "default-run") => default_run = Some(val),
                ("[package]", "name") => pkg_name = Some(val),
                ("[[bin]]", "name") => bin_names.push(val),
                _ => {}
            }
        }
    }

    if let Some(dr) = default_run {
        return Some(dr);
    }
    if let Some(exact) = bin_names
        .iter()
        .find(|b| b.eq_ignore_ascii_case(preferred_name))
    {
        return Some(exact.clone());
    }
    if let Some(first_bin) = bin_names.first() {
        return Some(first_bin.clone());
    }
    pkg_name
}

/// Detects the backend binary name for single-crate or Cargo workspace projects
/// (e.g. `presensi` workspace with `backend/`, `admin/src-tauri`, `frontend/src-tauri`).
fn detect_rust_bin_name(project_name: &str, project_path: &Path) -> Option<String> {
    let root_toml = project_path.join("Cargo.toml");
    let backend_toml = project_path.join("backend").join("Cargo.toml");

    // 1. If root Cargo.toml is a package with default-run or matching bin/name, use it
    if let Some(root_bin) = parse_cargo_toml_bin_name(&root_toml, project_name) {
        return Some(root_bin);
    }
    // 2. Cargo workspace monorepo: prefer `backend/Cargo.toml`
    if backend_toml.exists() {
        if let Some(backend_bin) = parse_cargo_toml_bin_name(&backend_toml, project_name) {
            return Some(backend_bin);
        }
    }
    // 3. Check if a prebuilt release binary matching project_name already exists
    let exe_suffix = if cfg!(windows) { ".exe" } else { "" };
    if project_path
        .join("target")
        .join("release")
        .join(format!("{project_name}{exe_suffix}"))
        .is_file()
    {
        return Some(project_name.to_string());
    }
    None
}

#[cfg(target_os = "windows")]
fn append_windows_toolchain_paths(env: &mut HashMap<String, String>) {
    let mut extra_dirs: Vec<PathBuf> = Vec::new();
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let base = PathBuf::from(&profile);
        extra_dirs.push(base.join("scoop").join("apps").join("mingw").join("current").join("bin"));
        extra_dirs.push(base.join("scoop").join("shims"));
        extra_dirs.push(
            base.join("scoop")
                .join("apps")
                .join("rustup")
                .join("current")
                .join(".cargo")
                .join("bin"),
        );
        extra_dirs.push(base.join(".cargo").join("bin"));
    }
    extra_dirs.push(PathBuf::from(r"C:\msys64\ucrt64\bin"));
    extra_dirs.push(PathBuf::from(r"C:\msys64\mingw64\bin"));
    extra_dirs.push(PathBuf::from(r"C:\mingw64\bin"));
    extra_dirs.push(PathBuf::from(r"C:\ProgramData\chocolatey\bin"));

    let mut cur = env
        .get("PATH")
        .cloned()
        .or_else(|| std::env::var("PATH").ok())
        .unwrap_or_default();

    let mut prepends = Vec::new();
    for dir in extra_dirs {
        if dir.is_dir() {
            let s = dir.to_string_lossy().to_string();
            if !cur.to_lowercase().contains(&s.to_lowercase())
                && !prepends.iter().any(|p: &String| p.eq_ignore_ascii_case(&s))
            {
                prepends.push(s);
            }
        }
    }
    if !prepends.is_empty() {
        let prefix = prepends.join(";");
        cur = if cur.is_empty() {
            prefix
        } else {
            format!("{prefix};{cur}")
        };
        env.insert("PATH".to_string(), cur);
    }
}

fn spawn_rust_or_go_backend(
    ws: &WorkspacePaths,
    project_name: &str,
    project_path: &Path,
    is_rust: bool,
    port: &str,
    out_log: &Path,
    err_log: &Path,
) -> Result<(u32, String), String> {
    let mut env = HashMap::new();
    env.insert("PORT".to_string(), port.to_string());

    if is_rust {
        let bin_name = detect_rust_bin_name(project_name, project_path);

        // Fast path: if the compiled release binary already exists, run it directly!
        // Avoids unnecessary recompilation, gcc/dlltool PATH issues, and workspace multi-bin ambiguity.
        if let Some(ref bname) = bin_name {
            let exe_suffix = if cfg!(windows) { ".exe" } else { "" };
            let prebuilt = project_path
                .join("target")
                .join("release")
                .join(format!("{bname}{exe_suffix}"));
            if prebuilt.is_file() {
                let mut env = proc_util::env_with_prepended_path(env, &prebuilt);
                #[cfg(target_os = "windows")]
                append_windows_toolchain_paths(&mut env);
                let pid = proc_util::spawn_detached(
                    &prebuilt,
                    &[],
                    Some(project_path),
                    Some(&env),
                    Some(out_log),
                    Some(err_log),
                )
                .map_err(|e| format!("Gagal menjalankan binary Rust {}: {e}", prebuilt.display()))?;
                return Ok((pid, prebuilt.to_string_lossy().to_string()));
            }
        }

        let exe = resolve_cargo_exe(ws);
        let mut args = vec!["run".to_string(), "--release".to_string()];
        if let Some(bname) = bin_name {
            args.push("--bin".to_string());
            args.push(bname);
        }
        let mut env = proc_util::env_with_prepended_path(env, &exe);
        #[cfg(target_os = "windows")]
        append_windows_toolchain_paths(&mut env);

        let pid = proc_util::spawn_detached(
            &exe,
            &args,
            Some(project_path),
            Some(&env),
            Some(out_log),
            Some(err_log),
        )
        .map_err(|e| format!("Gagal menjalankan backend Rust: {e}"))?;
        let label_cmd = format!("{} {}", exe.display(), args.join(" "));
        return Ok((pid, label_cmd));
    }

    let exe = resolve_go_exe(ws);
    let args = vec!["run".to_string(), ".".to_string()];
    let env = proc_util::env_with_prepended_path(env, &exe);
    let pid = proc_util::spawn_detached(
        &exe,
        &args,
        Some(project_path),
        Some(&env),
        Some(out_log),
        Some(err_log),
    )
    .map_err(|e| format!("Gagal menjalankan backend Go: {e}"))?;
    let label_cmd = format!("{} {}", exe.display(), args.join(" "));
    Ok((pid, label_cmd))
}

pub fn stop_project(
    ws: &WorkspacePaths,
    name: &str,
    project_path: &Path,
    port: &str,
) -> Result<String, String> {
    let pid_file = pid_file_path(ws, name);
    let mut ports_to_stop: Vec<u16> = Vec::new();

    let mut add_port = |raw: &str| {
        if let Ok(p) = raw.trim().parse::<u16>() {
            if p > 0 && !ports_to_stop.contains(&p) {
                ports_to_stop.push(p);
            }
        }
    };

    add_port(port);

    if let Ok(raw) = fs::read_to_string(&pid_file) {
        if let Ok(rec) = serde_json::from_str::<PidRecord>(&raw) {
            if rec.pid > 0 {
                let _ = proc_util::kill_process_tree(rec.pid);
            }
            add_port(&rec.port);
            for child in &rec.children {
                if child.pid > 0 {
                    let _ = proc_util::kill_process_tree(child.pid);
                }
                add_port(&child.port);
            }
        }
        let _ = fs::remove_file(&pid_file);
    }

    // Include every proxy_pass port declared in Nginx vhost so multi-service stacks stop completely
    let vhost_proxy = projects::read_vhost_proxy_info(ws, name);
    for p in vhost_proxy.all_ports {
        add_port(&p.to_string());
    }

    if let Some(env_port) = read_env_node_port(project_path) {
        add_port(&env_port);
    }

    for port_num in &ports_to_stop {
        if platform::is_local_port_open(*port_num) {
            proc_util::kill_processes_by_port(*port_num);
            let _ = wait_port_closed(*port_num, Duration::from_millis(1200));
        }

        #[cfg(target_os = "windows")]
        if platform::is_local_port_open(*port_num) {
            let _ = proc_util::kill_processes_by_port_elevated(*port_num);
            let _ = wait_port_closed(*port_num, Duration::from_millis(1500));
        }
    }

    let still_open: Vec<String> = ports_to_stop
        .iter()
        .filter(|&&p| platform::is_local_port_open(p))
        .map(|p| p.to_string())
        .collect();

    if !still_open.is_empty() {
        return Err(format!(
            "Gagal menghentikan {name} di port {} (proses berjalan sebagai Administrator).",
            still_open.join(", ")
        ));
    }

    Ok(format!("{name} berhasil dihentikan."))
}

pub fn start_project(
    ws: &WorkspacePaths,
    name: &str,
    project_path: &Path,
    port: &str,
) -> Result<String, String> {
    if !project_path.exists() {
        return Err(format!(
            "Folder proyek tidak ditemukan: {}",
            project_path.display()
        ));
    }

    let vhost_proxy = projects::read_vhost_proxy_info(ws, name);

    let pid_file = pid_file_path(ws, name);
    if pid_file.exists() {
        let _ = stop_project(ws, name, project_path, port);
        thread::sleep(Duration::from_millis(250));
    }

    // Prefer the actual Nginx `location /` proxy_pass port so upstream ALWAYS matches Nginx
    let effective_port = if let Some(primary) = vhost_proxy.primary_port {
        primary.to_string()
    } else if !port.trim().is_empty() {
        port.trim().to_string()
    } else {
        read_env_node_port(project_path).unwrap_or_else(|| "3000".to_string())
    };

    let log_dir = logs_dir_path(ws);
    fs::create_dir_all(&log_dir).map_err(|e| format!("Gagal membuat folder log: {e}"))?;
    let out_log = log_dir.join(format!("{name}-out.log"));
    let err_log = log_dir.join(format!("{name}-error.log"));

    // Auto-scaffold starter files if the project was created without starter files
    // (empty folder containing only .env_origin) and its framework is a proxy runtime.
    if is_project_dir_empty_for_scaffold(project_path) {
        let env_meta = read_env_origin_map(project_path);
        if let Some(raw_fw) = env_meta.get("FRAMEWORK") {
            let fw = match raw_fw.to_uppercase().as_str() {
                "REACT" => "React",
                "NODE" => "Node",
                "ASTRO" => "Astro",
                "GO" => "Go",
                "RUST" => "Rust",
                _ => "",
            };
            if projects::is_proxy_framework(fw) {
                let db = env_meta.get("DB_CONNECTION").map(String::as_str).unwrap_or("");
                let db_port = env_meta.get("DB_PORT").map(String::as_str).unwrap_or("");
                let _ = projects::scaffold_runtime_project(
                    ws,
                    fw,
                    name,
                    project_path,
                    &effective_port,
                    db,
                    db_port,
                    true,
                )?;
            }
        }
    }

    let is_rust = project_path.join("Cargo.toml").exists();
    let is_go = project_path.join("go.mod").exists();

    let mut children: Vec<ChildPidRecord> = Vec::new();
    let mut primary_pid: u32 = 0;
    let mut primary_script = String::new();
    let mut launched_ports: Vec<u16> = Vec::new();

    // Multi-upstream stack (e.g. kelas-digital: Rust API 6611 + frontend 6612 + admin 6613 + cbt 6614)
    let multi_sub_apps = if vhost_proxy.all_ports.len() > 1 {
        match_sub_apps_for_vhost_ports(project_path, &vhost_proxy)
    } else {
        Vec::new()
    };

    if !multi_sub_apps.is_empty() {
        // 1. Launch Rust or Go backend if present
        if is_rust || is_go {
            let api_port = vhost_proxy
                .entries
                .iter()
                .find(|(loc, _)| loc.starts_with("/api"))
                .map(|(_, p)| p.to_string())
                .unwrap_or_else(|| effective_port.clone());
            let api_port_num = api_port.parse::<u16>().unwrap_or(0);
            if api_port_num == 0 || !platform::is_local_port_open(api_port_num) {
                let (pid, cmd) = spawn_rust_or_go_backend(
                    ws,
                    name,
                    project_path,
                    is_rust,
                    &api_port,
                    &out_log,
                    &err_log,
                )?;
                children.push(ChildPidRecord {
                    pid,
                    label: if is_rust { "rust-backend" } else { "go-backend" }.to_string(),
                    port: api_port.clone(),
                    script: cmd.clone(),
                });
                if api_port_num > 0 {
                    launched_ports.push(api_port_num);
                }
                if primary_pid == 0 {
                    primary_pid = pid;
                    primary_script = cmd;
                }
            } else {
                launched_ports.push(api_port_num);
            }
        }

        // 2. Launch every matched React / Vite / Node frontend sub-app on its vhost port
        let mut sub_errors = Vec::new();
        for (sub_port, sub_dir) in &multi_sub_apps {
            let sub_port_str = sub_port.to_string();
            let sub_label = sub_dir
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("app")
                .to_string();
            if platform::is_local_port_open(*sub_port) {
                launched_ports.push(*sub_port);
                continue;
            }
            match detect_node_entry(ws, name, sub_dir, project_path, &sub_port_str) {
                Ok(Some(entry)) => {
                    match spawn_node_service(ws, sub_dir, &entry, &sub_port_str, &out_log, &err_log)
                    {
                        Ok(pid) => {
                            let script_str = entry.script_path.to_string_lossy().to_string();
                            children.push(ChildPidRecord {
                                pid,
                                label: sub_label,
                                port: sub_port_str.clone(),
                                script: script_str.clone(),
                            });
                            launched_ports.push(*sub_port);
                            if vhost_proxy.primary_port == Some(*sub_port) || primary_pid == 0 {
                                primary_pid = pid;
                                primary_script = script_str;
                            }
                        }
                        Err(e) => sub_errors.push(format!("{sub_label} (:{sub_port}): {e}")),
                    }
                }
                Ok(None) => sub_errors.push(format!(
                    "{sub_label} (:{sub_port}): entry point tidak ditemukan"
                )),
                Err(e) => sub_errors.push(format!("{sub_label} (:{sub_port}): {e}")),
            }
        }

        if children.is_empty() && !sub_errors.is_empty() {
            return Err(format!(
                "Gagal menjalankan layanan {name}: {}",
                sub_errors.join(" | ")
            ));
        }
    } else if is_rust || is_go {
        // Single-service Rust or Go project
        let (pid, cmd) = spawn_rust_or_go_backend(
            ws,
            name,
            project_path,
            is_rust,
            &effective_port,
            &out_log,
            &err_log,
        )?;
        primary_pid = pid;
        primary_script = cmd;
        if let Ok(p) = effective_port.parse::<u16>() {
            launched_ports.push(p);
        }
    } else {
        // Single-service Node / Next.js / Astro / React (Vite) with monorepo sub-app fallback
        let mut work_dir = project_path.to_path_buf();
        let mut entry = detect_node_entry(ws, name, &work_dir, project_path, &effective_port)?;

        if entry.is_none() {
            if let Some(sub_dir) = find_monorepo_sub_app(name, project_path, &effective_port) {
                work_dir = sub_dir;
                entry = detect_node_entry(ws, name, &work_dir, project_path, &effective_port)?;
            }
        }

        let Some(entry) = entry else {
            return Err(format!(
                "Entry point untuk proyek '{name}' tidak ditemukan (pastikan package.json / server.js tersedia)."
            ));
        };

        let pid = spawn_node_service(ws, &work_dir, &entry, &effective_port, &out_log, &err_log)
            .map_err(|e| format!("Gagal menjalankan {name}: {e}"))?;
        primary_pid = pid;
        primary_script = entry.script_path.to_string_lossy().to_string();
        if let Ok(p) = effective_port.parse::<u16>() {
            launched_ports.push(p);
        }
    }

    if let Some(parent) = pid_file.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let rec = PidRecord {
        pid: primary_pid,
        name: name.to_string(),
        port: effective_port.clone(),
        script: primary_script,
        started_at: Utc::now().to_rfc3339(),
        children: children.clone(),
    };
    if let Ok(json) = serde_json::to_string_pretty(&rec) {
        let _ = fs::write(&pid_file, json);
    }

    // Wait until the primary Nginx upstream port is actually listening so Visit never hits 502!
    let primary_port_num = effective_port.parse::<u16>().unwrap_or(0);
    let mut watched_pids = Vec::new();
    if primary_pid > 0 {
        watched_pids.push(primary_pid);
    }
    for c in &children {
        if c.pid > 0 && !watched_pids.contains(&c.pid) {
            watched_pids.push(c.pid);
        }
    }

    let wait_timeout = if is_rust || is_go {
        Duration::from_secs(18)
    } else {
        Duration::from_secs(12)
    };
    let (port_ready, any_alive) = wait_port_ready(primary_port_num, &watched_pids, wait_timeout);

    if !any_alive && !port_ready {
        let _ = fs::remove_file(&pid_file);
        let tail = read_tail(&err_log, 10);
        if !tail.is_empty() {
            return Err(format!(
                "{name} langsung berhenti saat startup.\n\nError log:\n{tail}"
            ));
        }
        return Err(format!(
            "{name} langsung berhenti saat startup. Buka Logs untuk melihat detailnya."
        ));
    }

    launched_ports.sort();
    launched_ports.dedup();
    let ports_label = launched_ports
        .iter()
        .map(|p| p.to_string())
        .collect::<Vec<_>>()
        .join(", ");

    if port_ready {
        if launched_ports.len() > 1 {
            Ok(format!(
                "{name} siap dibuka (port utama {effective_port}; layanan aktif: {ports_label})."
            ))
        } else {
            Ok(format!(
                "{name} siap dibuka (PID {primary_pid}, port {effective_port})."
            ))
        }
    } else {
        Ok(format!(
            "{name} sedang booting di background (PID {primary_pid}, target port {effective_port}). Tunggu beberapa detik lalu buka kembali."
        ))
    }
}

pub fn toggle_project_runtime(
    ws: &WorkspacePaths,
    name: &str,
    action: &str,
    project_path: &str,
    port: &str,
) -> ActionResult {
    let p = if project_path.trim().is_empty() {
        let settings = ws.load_settings();
        ws.effective_www_dir(&settings).join(name)
    } else {
        PathBuf::from(project_path)
    };

    let res = match action {
        "start" => start_project(ws, name, &p, port),
        "stop" => stop_project(ws, name, &p, port),
        "restart" => {
            let _ = stop_project(ws, name, &p, port);
            thread::sleep(Duration::from_millis(700));
            start_project(ws, name, &p, port)
        }
        other => Err(format!("Aksi runtime tidak dikenali: {other}")),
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
    fn resolves_kelas_digital_multi_service_react_apps() {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .expect("Local-Server root")
            .to_path_buf();
        let ws = WorkspacePaths::from_base_dir(base.clone());
        let kd_dir = ws.www_dir.join("kelas-digital");
        if !kd_dir.is_dir() {
            return;
        }
        let vhost = projects::read_vhost_proxy_info(&ws, "kelas-digital");
        assert_eq!(vhost.primary_port, Some(6612));
        let matched = match_sub_apps_for_vhost_ports(&kd_dir, &vhost);
        let ports: Vec<u16> = matched.iter().map(|(p, _)| *p).collect();
        assert!(
            ports.contains(&6612),
            "Should match frontend on 6612, got: {matched:?}"
        );
        assert!(
            ports.contains(&6613),
            "Should match admin on 6613, got: {matched:?}"
        );
        assert!(
            ports.contains(&6614),
            "Should match cbt on 6614, got: {matched:?}"
        );
    }

    #[test]
    fn detects_rust_backend_bin_in_presensi_workspace() {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .expect("Local-Server root")
            .to_path_buf();
        let ws = WorkspacePaths::from_base_dir(base);
        let presensi_dir = ws.www_dir.join("presensi");
        if !presensi_dir.is_dir() {
            return;
        }
        assert_eq!(
            detect_rust_bin_name("presensi", &presensi_dir).as_deref(),
            Some("presensi")
        );
    }

    #[test]
    #[ignore = "Live integration smoke test spawning real presensi Rust server"]
    fn live_start_and_stop_presensi_rust_server() {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .expect("Local-Server root")
            .to_path_buf();
        let ws = WorkspacePaths::from_base_dir(base);
        let presensi_dir = ws.www_dir.join("presensi");
        if !presensi_dir.is_dir() {
            return;
        }

        let start_res = start_project(&ws, "presensi", &presensi_dir, "");
        println!("PRESENSI_START: {start_res:?}");
        assert!(start_res.is_ok(), "start_project failed: {start_res:?}");
        assert!(
            platform::is_local_port_open(6660),
            "Presensi port 6660 should be listening"
        );

        let stop_res = stop_project(&ws, "presensi", &presensi_dir, "");
        println!("PRESENSI_STOP: {stop_res:?}");
        assert!(stop_res.is_ok(), "stop_project failed: {stop_res:?}");
        assert!(!platform::is_local_port_open(6660));
    }

    #[test]
    #[ignore = "Live integration smoke test spawning real kelas-digital stack"]
    fn live_start_and_stop_kelas_digital_react_stack() {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .expect("Local-Server root")
            .to_path_buf();
        let ws = WorkspacePaths::from_base_dir(base);
        let kd_dir = ws.www_dir.join("kelas-digital");
        if !kd_dir.is_dir() {
            return;
        }

        let start_res = start_project(&ws, "kelas-digital", &kd_dir, "");
        println!("START_RES: {start_res:?}");
        assert!(start_res.is_ok(), "start_project failed: {start_res:?}");
        assert!(
            platform::is_local_port_open(6612),
            "Primary frontend port 6612 should be listening (no 502!)"
        );
        assert!(
            platform::is_local_port_open(6613),
            "Admin port 6613 should be listening"
        );
        assert!(
            platform::is_local_port_open(6614),
            "CBT port 6614 should be listening"
        );

        let stop_res = stop_project(&ws, "kelas-digital", &kd_dir, "");
        println!("STOP_RES: {stop_res:?}");
        assert!(stop_res.is_ok(), "stop_project failed: {stop_res:?}");
        assert!(!platform::is_local_port_open(6612));
        assert!(!platform::is_local_port_open(6613));
        assert!(!platform::is_local_port_open(6614));
    }

    #[test]
    fn auto_scaffolds_empty_node_project_on_start() {
        let root = std::env::temp_dir().join(format!(
            "webdevdock_autoscaffold_node_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        let proj = root.join("www").join("Demo Empty Node");
        fs::create_dir_all(&proj).unwrap();
        fs::write(
            proj.join(".env_origin"),
            "PROJECT_NAME=Demo Empty Node\nSUBDOMAIN=demo-empty-node.test\nFRAMEWORK=Node\nNODE_PORT=17991\nDB_CONNECTION=none\n",
        )
        .unwrap();

        assert!(is_project_dir_empty_for_scaffold(&proj));

        let ws = WorkspacePaths::from_base_dir(root.clone());
        let res = start_project(&ws, "Demo Empty Node", &proj, "17991");
        let _ = stop_project(&ws, "Demo Empty Node", &proj, "17991");

        assert!(res.is_ok(), "start_project should auto-scaffold & start Node project: {res:?}");
        assert!(proj.join("package.json").is_file());
        assert!(proj.join("server.js").is_file());
        assert!(!is_project_dir_empty_for_scaffold(&proj));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    #[ignore = "Live integration smoke test repairing & starting ExamDigital Pro"]
    fn live_repair_and_start_examdigital_pro() {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .expect("Local-Server root")
            .to_path_buf();
        let ws = WorkspacePaths::from_base_dir(base);
        let dir = ws.www_dir.join("ExamDigital Pro");
        if !dir.is_dir() {
            return;
        }

        let fix_res = projects::fix_project(&ws, "ExamDigital Pro", "React", "none", "7711", "pgsql");
        println!("FIX_RES: {fix_res:?}");
        assert!(fix_res.success, "fix_project failed: {}", fix_res.message);

        let start_res = start_project(&ws, "ExamDigital Pro", &dir, "7711");
        println!("START_RES: {start_res:?}");
        assert!(start_res.is_ok(), "start_project failed: {start_res:?}");
        assert!(
            platform::is_local_port_open(7711),
            "ExamDigital Pro Vite port 7711 should be listening"
        );

        let stop_res = stop_project(&ws, "ExamDigital Pro", &dir, "7711");
        println!("STOP_RES: {stop_res:?}");
        assert!(stop_res.is_ok(), "stop_project failed: {stop_res:?}");
        assert!(!platform::is_local_port_open(7711));
    }
}
