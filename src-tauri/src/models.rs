use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RamInfo {
    pub total: f64,
    pub used: f64,
    pub percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskInfo {
    pub mount: String,
    pub total: f64,
    pub used: f64,
    pub percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkInfo {
    pub sent: String,
    pub received: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemResources {
    pub cpu: f64,
    pub ram: RamInfo,
    pub disk: Option<DiskInfo>,
    pub uptime: String,
    pub network: NetworkInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DbServiceInfo {
    pub active: bool,
    pub port: u16,
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhpVersionInfo {
    pub version: String,
    pub port: u16,
    pub active: bool,
    pub installed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceStatus {
    pub mysql: DbServiceInfo,
    pub pgsql: DbServiceInfo,
    pub mongodb: DbServiceInfo,
    pub php_versions: Vec<PhpVersionInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolInfo {
    pub version: Option<String>,
    pub path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DevToolsStatus {
    pub php: ToolInfo,
    pub composer: ToolInfo,
    pub node: ToolInfo,
    pub npm: ToolInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OsInfo {
    pub platform: String,
    pub hostname: String,
    pub release: String,
    pub arch: String,
    pub cpu_model: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FullSystemStatus {
    pub nginx: bool,
    pub resources: SystemResources,
    pub services: ServiceStatus,
    pub dev_tools: DevToolsStatus,
    pub base_dir: String,
    pub os: OsInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub name: String,
    pub url: String,
    pub path: String,
    pub php_version: String,
    pub node_port: String,
    pub db: String,
    pub ssl: bool,
    pub framework: String,
    pub node_active: bool,
    pub sub_framework: String,
    pub git_branch: String,
    pub has_git: bool,
    pub size: String,
    pub created_at: String,
    pub php_config_mismatch: bool,
    pub vhost_php_version: String,
    pub has_custom_vhost: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceInfo {
    pub app_name: String,
    pub app_version: String,
    pub os_id: String,
    pub base_dir: String,
    pub www_dir: String,
    pub nginx_dir: String,
    pub sites_enabled_dir: String,
    pub php_dir: String,
    pub bin_dir: String,
    pub ca_dir: String,
    pub hosts_file: String,
    pub settings_file: String,
    pub portable_mode: String,
    pub project_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DbCredentials {
    pub host: String,
    pub user: String,
    pub pass: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DbPortSettings {
    pub mysql_port: u16,
    pub pgsql_port: u16,
    pub mongodb_port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AllDbCredentials {
    pub mysql: DbCredentials,
    pub pgsql: DbCredentials,
    pub mongodb: DbCredentials,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OsBinaryPaths {
    pub navicat: String,
    pub compass: String,
    pub dbeaver: String,
    pub mysql_bin: String,
    pub pgsql_bin: String,
    pub mongodb_bin: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiPreferences {
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_view_mode")]
    pub view_mode: String,
    #[serde(default = "default_active_tab")]
    pub active_tab: String,
    #[serde(default = "default_settings_tab")]
    pub settings_tab: String,
    #[serde(default)]
    pub search_query: String,
    #[serde(default = "default_create_fw")]
    pub last_create_framework: String,
    #[serde(default = "default_create_php")]
    pub last_create_php: String,
    #[serde(default = "default_create_db")]
    pub last_create_db: String,
}

fn default_theme() -> String {
    "dark".to_string()
}
fn default_view_mode() -> String {
    "compact".to_string()
}
fn default_active_tab() -> String {
    "development".to_string()
}
fn default_settings_tab() -> String {
    "general".to_string()
}
fn default_create_fw() -> String {
    "PHP".to_string()
}
fn default_create_php() -> String {
    "83".to_string()
}
fn default_create_db() -> String {
    "mysql".to_string()
}

impl Default for UiPreferences {
    fn default() -> Self {
        Self {
            theme: default_theme(),
            view_mode: default_view_mode(),
            active_tab: default_active_tab(),
            settings_tab: default_settings_tab(),
            search_query: String::new(),
            last_create_framework: default_create_fw(),
            last_create_php: default_create_php(),
            last_create_db: default_create_db(),
        }
    }
}

fn default_true() -> bool {
    true
}
fn default_php_autostart_mode() -> String {
    "smart".to_string()
}
fn default_php_autostart_versions() -> Vec<String> {
    vec!["8.2".to_string(), "8.3".to_string()]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupPreferences {
    #[serde(default = "default_true")]
    pub auto_start_nginx: bool,
    #[serde(default = "default_true")]
    pub auto_start_php: bool,
    /// "smart" (projects in www/ + 8.2 for phpmyadmin), "custom", or "all"
    #[serde(default = "default_php_autostart_mode")]
    pub auto_start_php_mode: String,
    #[serde(default = "default_php_autostart_versions")]
    pub auto_start_php_versions: Vec<String>,
    /// Keep Nginx & PHP running in background on Quit when false (default)
    #[serde(default)]
    pub stop_services_on_quit: bool,
}

impl Default for StartupPreferences {
    fn default() -> Self {
        Self {
            auto_start_nginx: true,
            auto_start_php: true,
            auto_start_php_mode: default_php_autostart_mode(),
            auto_start_php_versions: default_php_autostart_versions(),
            stop_services_on_quit: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsV2 {
    pub schema_version: u32,
    pub phpmyadmin_url: String,
    pub disable_metrics: bool,
    #[serde(default)]
    pub www_dir: String,
    pub db_settings: DbPortSettings,
    pub db_credentials: AllDbCredentials,
    pub windows: OsBinaryPaths,
    pub linux: OsBinaryPaths,
    #[serde(default)]
    pub ui: UiPreferences,
    #[serde(default)]
    pub startup: StartupPreferences,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionResult {
    pub success: bool,
    pub message: String,
    pub implemented: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DbCreateResult {
    pub success: bool,
    pub db_name: String,
    pub existed: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileReadResult {
    pub content: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectLogs {
    pub output: String,
    pub error: String,
}
