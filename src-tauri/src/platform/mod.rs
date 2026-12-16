use std::collections::HashSet;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "linux")]
mod linux;

#[allow(dead_code)]
pub trait PlatformOps: Send + Sync {
    fn os_id(&self) -> &'static str;
    fn hosts_file_path(&self) -> PathBuf;
    fn php_exe_name(&self) -> &'static str;
    fn php_cgi_exe_name(&self) -> &'static str;
    fn nginx_exe_name(&self) -> &'static str;
    fn open_path(&self, path: &Path) -> Result<(), String>;
    fn open_url(&self, url: &str) -> Result<(), String>;
    fn launch_app(&self, binary: &str) -> Result<(), String>;
    fn open_system_tool(&self, kind: &str) -> Result<(), String>;
}

pub fn current() -> &'static dyn PlatformOps {
    #[cfg(target_os = "windows")]
    {
        &windows::WindowsPlatform
    }
    #[cfg(target_os = "linux")]
    {
        &linux::LinuxPlatform
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        &FallbackPlatform
    }
}

/// Cross-platform non-privileged check for whether a local TCP port is listening.
pub fn is_local_port_open(port: u16) -> bool {
    if port == 0 {
        return false;
    }
    let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port);
    TcpStream::connect_timeout(&addr, Duration::from_millis(20)).is_ok()
}

/// Checks multiple local TCP ports concurrently so closed ports never stall sequentially.
pub fn check_local_ports_open(ports: &[u16]) -> HashSet<u16> {
    let unique: Vec<u16> = ports
        .iter()
        .copied()
        .filter(|&p| p > 0)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    if unique.is_empty() {
        return HashSet::new();
    }
    std::thread::scope(|s| {
        let handles: Vec<_> = unique
            .into_iter()
            .map(|port| s.spawn(move || (port, is_local_port_open(port))))
            .collect();
        let mut open = HashSet::new();
        for h in handles {
            if let Ok((port, true)) = h.join() {
                open.insert(port);
            }
        }
        open
    })
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
struct FallbackPlatform;

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
impl PlatformOps for FallbackPlatform {
    fn os_id(&self) -> &'static str {
        std::env::consts::OS
    }
    fn hosts_file_path(&self) -> PathBuf {
        PathBuf::from("/etc/hosts")
    }
    fn php_exe_name(&self) -> &'static str {
        "php"
    }
    fn php_cgi_exe_name(&self) -> &'static str {
        "php-cgi"
    }
    fn nginx_exe_name(&self) -> &'static str {
        "nginx"
    }
    fn open_path(&self, _path: &Path) -> Result<(), String> {
        Err("Unsupported OS".to_string())
    }
    fn open_url(&self, _url: &str) -> Result<(), String> {
        Err("Unsupported OS".to_string())
    }
    fn launch_app(&self, _binary: &str) -> Result<(), String> {
        Err("Unsupported OS".to_string())
    }
    fn open_system_tool(&self, _kind: &str) -> Result<(), String> {
        Err("Unsupported OS".to_string())
    }
}
