use std::path::{Path, PathBuf};
use std::process::Command;

use super::PlatformOps;

pub struct LinuxPlatform;

impl PlatformOps for LinuxPlatform {
    fn os_id(&self) -> &'static str {
        "linux"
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

    fn open_path(&self, path: &Path) -> Result<(), String> {
        Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map_err(|e| format!("Failed to open file manager via xdg-open: {e}"))?;
        Ok(())
    }

    fn open_url(&self, url: &str) -> Result<(), String> {
        Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map_err(|e| format!("Failed to open URL via xdg-open: {e}"))?;
        Ok(())
    }

    fn launch_app(&self, binary: &str) -> Result<(), String> {
        Command::new(binary)
            .spawn()
            .map_err(|e| format!("Failed to launch {binary}: {e}"))?;
        Ok(())
    }

    fn open_system_tool(&self, kind: &str) -> Result<(), String> {
        match kind {
            "win_system" => {
                Command::new("gnome-control-center")
                    .arg("about")
                    .spawn()
                    .or_else(|_| Command::new("xdg-open").arg("/etc/os-release").spawn())
                    .map_err(|e| format!("Failed to open Linux system info: {e}"))?;
                Ok(())
            }
            "win_env" => {
                if let Ok(home) = std::env::var("HOME") {
                    let bashrc = PathBuf::from(home).join(".bashrc");
                    let _ = Command::new("xdg-open").arg(bashrc).spawn();
                    return Ok(());
                }
                Err("HOME environment variable not set".to_string())
            }
            other => Err(format!("Unknown system tool: {other}")),
        }
    }
}
