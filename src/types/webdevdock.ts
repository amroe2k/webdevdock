export type FrameworkKind =
  | "PHP"
  | "Node"
  | "React"
  | "Astro"
  | "Rust"
  | "Go"
  | "Static";

export interface RamInfo {
  total: number;
  used: number;
  percent: number;
}

export interface DiskInfo {
  mount: string;
  total: number;
  used: number;
  percent: number;
}

export interface NetworkInfo {
  sent: string;
  received: string;
}

export interface SystemResources {
  cpu: number;
  ram: RamInfo;
  disk: DiskInfo | null;
  uptime: string;
  network: NetworkInfo;
}

export interface DbServiceInfo {
  active: boolean;
  port: number;
  version: string;
}

export interface PhpVersionInfo {
  version: string;
  port: number;
  active: boolean;
  installed: boolean;
}

export interface ServiceStatus {
  mysql: DbServiceInfo;
  pgsql: DbServiceInfo;
  mongodb: DbServiceInfo;
  phpVersions: PhpVersionInfo[];
}

export interface ToolInfo {
  version: string | null;
  path: string | null;
}

export interface DevToolsStatus {
  php: ToolInfo;
  composer: ToolInfo;
  node: ToolInfo;
  npm: ToolInfo;
}

export interface OsInfo {
  platform: "windows" | "linux" | "macos" | string;
  hostname: string;
  release: string;
  arch: string;
  cpuModel: string;
}

export interface FullSystemStatus {
  nginx: boolean;
  resources: SystemResources;
  services: ServiceStatus;
  devTools: DevToolsStatus;
  baseDir: string;
  os: OsInfo;
}

export interface Project {
  name: string;
  url: string;
  path: string;
  phpVersion: string;
  nodePort: string;
  db: string;
  ssl: boolean;
  framework: FrameworkKind;
  nodeActive: boolean;
  subFramework: string;
  gitBranch: string;
  hasGit: boolean;
  size: string;
  createdAt: string;
  phpConfigMismatch: boolean;
  vhostPhpVersion: string;
  hasCustomVhost: boolean;
}

export interface WorkspaceInfo {
  appName: string;
  appVersion: string;
  osId: "windows" | "linux" | string;
  baseDir: string;
  wwwDir: string;
  nginxDir: string;
  sitesEnabledDir: string;
  phpDir: string;
  binDir: string;
  caDir: string;
  hostsFile: string;
  settingsFile: string;
  portableMode: "runtime-isolated" | "legacy-drop-in";
  projectCount: number;
}

export interface DbCredentials {
  host: string;
  user: string;
  pass: string;
}

export interface OsBinaryPaths {
  navicat: string;
  compass: string;
  dbeaver: string;
  mysqlBin: string;
  pgsqlBin: string;
  mongodbBin: string;
}

export type DesktopTab = "development" | "metrics" | "projects";

export interface UiPreferences {
  theme: "dark" | "light" | string;
  viewMode: "compact" | "full" | string;
  activeTab?: DesktopTab | string;
  settingsTab: "general" | "database" | "sys_security" | string;
  searchQuery: string;
  lastCreateFramework: FrameworkKind | string;
  lastCreatePhp: string;
  lastCreateDb: string;
}

export type AutoStartPhpMode = "smart" | "custom" | "all";

export interface StartupPreferences {
  autoStartNginx: boolean;
  autoStartPhp: boolean;
  autoStartPhpMode: AutoStartPhpMode | string;
  autoStartPhpVersions: string[];
  stopServicesOnQuit: boolean;
}

export interface SettingsV2 {
  schemaVersion: number;
  phpmyadminUrl: string;
  disableMetrics: boolean;
  wwwDir?: string;
  dbSettings: {
    mysqlPort: number;
    pgsqlPort: number;
    mongodbPort: number;
  };
  dbCredentials: {
    mysql: DbCredentials;
    pgsql: DbCredentials;
    mongodb: DbCredentials;
  };
  windows: OsBinaryPaths;
  linux: OsBinaryPaths;
  ui?: UiPreferences;
  startup?: StartupPreferences;
}

export interface ActionResult {
  success: boolean;
  message: string;
  implemented: boolean;
}

export interface DbCreateResult {
  success: boolean;
  dbName: string;
  existed: boolean;
  message: string;
}

export interface TestDbConnectionOptions {
  host?: string;
  port?: number;
  user?: string;
  pass?: string;
  binPath?: string;
}

export interface FileReadResult {
  content: string;
  path: string;
}

export interface ProjectLogs {
  output: string;
  error: string;
}

export interface CreateProjectInput {
  name: string;
  framework: FrameworkKind;
  phpVersion: string;
  nodePort: string;
  db: string;
}

export interface FixProjectInput {
  name: string;
  framework: FrameworkKind;
  phpVersion: string;
  nodePort: string;
  db: string;
}
