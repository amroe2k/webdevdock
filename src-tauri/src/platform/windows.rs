use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::PlatformOps;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct WindowsPlatform;

impl PlatformOps for WindowsPlatform {
    fn os_id(&self) -> &'static str {
        "windows"
    }

    fn hosts_file_path(&self) -> PathBuf {
        PathBuf::from(r"C:\Windows\System32\drivers\etc\hosts")
    }

    fn php_exe_name(&self) -> &'static str {
        "php.exe"
    }

    fn php_cgi_exe_name(&self) -> &'static str {
        "php-cgi.exe"
    }

    fn nginx_exe_name(&self) -> &'static str {
        "nginx.exe"
    }

    fn open_path(&self, path: &Path) -> Result<(), String> {
        Command::new("explorer.exe")
            .arg(path)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Failed to open Explorer: {e}"))?;
        Ok(())
    }

    fn open_url(&self, url: &str) -> Result<(), String> {
        Command::new("cmd.exe")
            .args(["/C", "start", "", url])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Failed to open URL: {e}"))?;
        Ok(())
    }

    fn launch_app(&self, binary: &str) -> Result<(), String> {
        Command::new("cmd.exe")
            .args(["/C", "start", "", binary])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Failed to launch {binary}: {e}"))?;
        Ok(())
    }

    fn open_system_tool(&self, kind: &str) -> Result<(), String> {
        match kind {
            "win_system" => Command::new("cmd.exe")
                .args(["/C", "start", "ms-settings:about"])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .map_err(|e| format!("Failed to open System About: {e}"))?,
            "win_env" => Command::new("powershell.exe")
                .args([
                    "-NoProfile",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-Command",
                    "Start-Process -FilePath 'rundll32.exe' -ArgumentList 'sysdm.cpl,EditEnvironmentVariables' -Verb RunAs",
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .map_err(|e| format!("Failed to open Environment Variables (Admin): {e}"))?,
            other => return Err(format!("Unknown system tool: {other}")),
        };
        Ok(())
    }
}
