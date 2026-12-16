use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use sysinfo::{Disks, Networks, System};

use crate::config::WorkspacePaths;
use crate::models::{
    DbServiceInfo, DevToolsStatus, DiskInfo, FullSystemStatus, NetworkInfo, OsInfo,
    PhpVersionInfo, RamInfo, ServiceStatus, SystemResources, ToolInfo,
};
use crate::platform;

pub struct MetricsCollector {
    sys: System,
    disks: Disks,
    networks: Networks,
    last_net_sample: Option<Instant>,
    cached_tools: Option<(Instant, DevToolsStatus)>,
}

impl MetricsCollector {
    pub fn new() -> Self {
        let mut sys = System::new_all();
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        // Brief one-time warmup so the very first CPU sample is already accurate
        std::thread::sleep(Duration::from_millis(160));
        sys.refresh_cpu_usage();
        let disks = Disks::new_with_refreshed_list();
        let networks = Networks::new_with_refreshed_list();
        Self {
            sys,
            disks,
            networks,
            last_net_sample: Some(Instant::now()),
            cached_tools: None,
        }
    }

    pub fn collect(&mut self, ws: &WorkspacePaths, disable_metrics: bool) -> FullSystemStatus {
        let settings = ws.load_settings();
        let mysql_port = settings.db_settings.mysql_port;
        let pgsql_port = settings.db_settings.pgsql_port;
        let mongo_port = settings.db_settings.mongodb_port;

        // Probe all service ports concurrently (~20ms total instead of 11x sequential timeouts)
        let probe_ports = [
            80u16, 443, mysql_port, pgsql_port, mongo_port, 9074, 9080, 9081, 9082, 9083, 9084,
        ];
        let open_ports = platform::check_local_ports_open(&probe_ports);

        let nginx_active = open_ports.contains(&80)
            || open_ports.contains(&443)
            || crate::core::nginx::is_nginx_process_running();

        let active_www = ws.effective_www_dir(&settings);
        let disk_target = if active_www.exists() {
            active_www.as_path()
        } else {
            ws.base_dir.as_path()
        };

        let resources = if disable_metrics {
            let mount = self
                .sample_workspace_disk(disk_target)
                .map(|d| d.mount)
                .unwrap_or_default();
            SystemResources {
                cpu: 0.0,
                ram: RamInfo {
                    total: 0.0,
                    used: 0.0,
                    percent: 0.0,
                },
                disk: Some(DiskInfo {
                    mount,
                    total: 0.0,
                    used: 0.0,
                    percent: 0.0,
                }),
                uptime: format_uptime(System::uptime()),
                network: NetworkInfo {
                    sent: "0 B/s".to_string(),
                    received: "0 B/s".to_string(),
                },
            }
        } else {
            self.sys.refresh_cpu_usage();
            self.sys.refresh_memory();
            self.disks.refresh(true);
            self.networks.refresh(true);

            let cpu = round1(self.sys.global_cpu_usage() as f64);
            let total_ram_mb = (self.sys.total_memory() as f64 / 1024.0 / 1024.0).round();
            let used_ram_mb = (self.sys.used_memory() as f64 / 1024.0 / 1024.0).round();
            let ram_pct = if total_ram_mb > 0.0 {
                round1((used_ram_mb / total_ram_mb) * 100.0)
            } else {
                0.0
            };

            let disk = self.sample_workspace_disk(disk_target);
            let network = self.sample_network();

            SystemResources {
                cpu,
                ram: RamInfo {
                    total: total_ram_mb,
                    used: used_ram_mb,
                    percent: ram_pct,
                },
                disk,
                uptime: format_uptime(System::uptime()),
                network,
            }
        };

        let php_versions = ["7.4", "8.0", "8.1", "8.2", "8.3", "8.4"]
            .into_iter()
            .map(|ver| {
                let compact = ver.replace('.', "");
                let port: u16 = format!("90{compact}").parse().unwrap_or(9080);
                let php_folder = ws.php_dir.join(format!("php{compact}"));
                let installed = php_folder.join(platform::current().php_cgi_exe_name()).exists()
                    || php_folder.join(platform::current().php_exe_name()).exists();
                PhpVersionInfo {
                    version: ver.to_string(),
                    port,
                    active: open_ports.contains(&port),
                    installed,
                }
            })
            .collect();

        let services = ServiceStatus {
            mysql: DbServiceInfo {
                active: open_ports.contains(&mysql_port),
                port: mysql_port,
                version: "8.0".to_string(),
            },
            pgsql: DbServiceInfo {
                active: open_ports.contains(&pgsql_port),
                port: pgsql_port,
                version: "16".to_string(),
            },
            mongodb: DbServiceInfo {
                active: open_ports.contains(&mongo_port),
                port: mongo_port,
                version: "7.0".to_string(),
            },
            php_versions,
        };

        let dev_tools = self.get_dev_tools(ws);
        let cpu_model = self
            .sys
            .cpus()
            .first()
            .map(|c| c.brand().trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Unknown CPU".to_string());

        let os = OsInfo {
            platform: platform::current().os_id().to_string(),
            hostname: System::host_name().unwrap_or_else(|| "localhost".to_string()),
            release: System::os_version().unwrap_or_default(),
            arch: match std::env::consts::ARCH {
                "x86_64" => "x64".to_string(),
                other => other.to_string(),
            },
            cpu_model,
        };

        FullSystemStatus {
            nginx: nginx_active,
            resources,
            services,
            dev_tools,
            base_dir: ws.base_dir.to_string_lossy().to_string(),
            os,
        }
    }

    fn sample_workspace_disk(&self, base_dir: &Path) -> Option<DiskInfo> {
        let raw_base = base_dir.to_string_lossy().to_lowercase();
        let base_norm = raw_base.strip_prefix(r"\\?\").unwrap_or(&raw_base);
        let mut best: Option<&sysinfo::Disk> = None;
        let mut best_len = 0usize;

        for d in self.disks.list() {
            let mount = d.mount_point().to_string_lossy().to_lowercase();
            if base_norm.starts_with(&mount) && mount.len() >= best_len {
                best = Some(d);
                best_len = mount.len();
            }
        }
        let disk = best.or_else(|| self.disks.list().first())?;
        let total_b = disk.total_space();
        if total_b == 0 {
            return None;
        }
        let used_b = total_b.saturating_sub(disk.available_space());
        let total_gb = round2(total_b as f64 / 1024.0 / 1024.0 / 1024.0);
        let used_gb = round2(used_b as f64 / 1024.0 / 1024.0 / 1024.0);
        let pct = round1((used_b as f64 / total_b as f64) * 100.0);

        Some(DiskInfo {
            mount: disk.mount_point().to_string_lossy().to_string(),
            total: total_gb,
            used: used_gb,
            percent: pct,
        })
    }

    fn sample_network(&mut self) -> NetworkInfo {
        let mut delta_rx = 0u64;
        let mut delta_tx = 0u64;
        for (name, data) in self.networks.list() {
            let lower = name.to_lowercase();
            if lower.contains("loopback") || lower == "lo" {
                continue;
            }
            delta_rx = delta_rx.saturating_add(data.received());
            delta_tx = delta_tx.saturating_add(data.transmitted());
        }

        let now = Instant::now();
        let (rx_rate, tx_rate) = if let Some(prev_t) = self.last_net_sample {
            let secs = now.duration_since(prev_t).as_secs_f64();
            if secs > 0.05 {
                (delta_rx as f64 / secs, delta_tx as f64 / secs)
            } else {
                (0.0, 0.0)
            }
        } else {
            (0.0, 0.0)
        };
        self.last_net_sample = Some(now);

        NetworkInfo {
            sent: format_speed(tx_rate),
            received: format_speed(rx_rate),
        }
    }

    fn get_dev_tools(&mut self, ws: &WorkspacePaths) -> DevToolsStatus {
        if let Some((at, cached)) = &self.cached_tools {
            if at.elapsed() < Duration::from_secs(30) {
                return cached.clone();
            }
        }

        let php = detect_tool_php(ws);
        let composer = detect_tool_composer(ws, php.path.as_deref());
        let node = detect_tool_binary("node", &["-v"], Some(&ws.bin_dir.join("nodejs").join(if cfg!(windows) { "node.exe" } else { "node" })));
        let npm = detect_tool_binary(if cfg!(windows) { "npm.cmd" } else { "npm" }, &["-v"], Some(&ws.bin_dir.join("nodejs").join(if cfg!(windows) { "npm.cmd" } else { "npm" })));

        let result = DevToolsStatus {
            php,
            composer,
            node,
            npm,
        };
        self.cached_tools = Some((Instant::now(), result.clone()));
        result
    }
}

fn run_first_line(exe: &Path, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new(exe);
    cmd.args(args);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(str::to_string)
}

fn detect_tool_php(ws: &WorkspacePaths) -> ToolInfo {
    let exe_name = platform::current().php_exe_name();
    if let Ok(found) = which::which("php") {
        if let Some(v) = run_first_line(&found, &["-v"]) {
            return ToolInfo {
                version: Some(v),
                path: Some(found.to_string_lossy().to_string()),
            };
        }
    }
    for ver in ["php84", "php83", "php82", "php81", "php80", "php74"] {
        let cand = ws.php_dir.join(ver).join(exe_name);
        if cand.exists() {
            if let Some(v) = run_first_line(&cand, &["-v"]) {
                return ToolInfo {
                    version: Some(v),
                    path: Some(cand.to_string_lossy().to_string()),
                };
            }
        }
    }
    ToolInfo {
        version: None,
        path: None,
    }
}

fn detect_tool_composer(ws: &WorkspacePaths, php_path: Option<&str>) -> ToolInfo {
    let phar = ws.bin_dir.join("composer.phar");
    if phar.exists() {
        if let Some(php) = php_path {
            let phar_str = phar.to_string_lossy().to_string();
            if let Some(v) = run_first_line(Path::new(php), &[&phar_str, "--version"]) {
                return ToolInfo {
                    version: Some(v),
                    path: Some(phar_str),
                };
            }
        }
    }
    if let Ok(found) = which::which("composer") {
        if let Some(v) = run_first_line(&found, &["--version"]) {
            return ToolInfo {
                version: Some(v),
                path: Some(found.to_string_lossy().to_string()),
            };
        }
    }
    ToolInfo {
        version: None,
        path: None,
    }
}

fn detect_tool_binary(bin: &str, args: &[&str], fallback: Option<&Path>) -> ToolInfo {
    if let Ok(found) = which::which(bin) {
        if let Some(v) = run_first_line(&found, args) {
            return ToolInfo {
                version: Some(v),
                path: Some(found.to_string_lossy().to_string()),
            };
        }
    }
    if let Some(fb) = fallback {
        if fb.exists() {
            if let Some(v) = run_first_line(fb, args) {
                return ToolInfo {
                    version: Some(v),
                    path: Some(fb.to_string_lossy().to_string()),
                };
            }
        }
    }
    ToolInfo {
        version: None,
        path: None,
    }
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn format_uptime(secs: u64) -> String {
    let days = secs / 86_400;
    let hours = (secs % 86_400) / 3_600;
    let mins = (secs % 3_600) / 60;
    if days > 0 {
        format!("{days}d {hours}h {mins}m")
    } else {
        format!("{hours}h {mins}m")
    }
}

fn format_speed(bytes_per_sec: f64) -> String {
    if bytes_per_sec > 1024.0 * 1024.0 {
        format!("{:.1} MB/s", bytes_per_sec / (1024.0 * 1024.0))
    } else if bytes_per_sec > 1024.0 {
        format!("{:.1} KB/s", bytes_per_sec / 1024.0)
    } else {
        format!("{:.0} B/s", bytes_per_sec)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn collects_live_metrics_when_enabled() {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .expect("Local-Server root")
            .to_path_buf();
        let ws = WorkspacePaths::from_base_dir(base);
        let mut collector = MetricsCollector::new();
        let status = collector.collect(&ws, false);
        assert!(status.resources.ram.total > 0.0, "RAM total must be > 0");
        assert!(status.resources.ram.used > 0.0, "RAM used must be > 0");
        let disk = status.resources.disk.expect("Disk info must be present");
        assert!(disk.total > 0.0, "Disk total must be > 0");
        assert!(!status.resources.uptime.is_empty());
    }
}
