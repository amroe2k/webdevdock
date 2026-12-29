import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import type {
  ActionResult,
  CreateProjectInput,
  DbCreateResult,
  FileReadResult,
  FixProjectInput,
  FullSystemStatus,
  Project,
  ProjectLogs,
  SettingsV2,
  TestDbConnectionOptions,
  WorkspaceInfo,
} from "@/types/webdevdock";

export function isTauriRuntime(): boolean {
  return (
    typeof window !== "undefined" &&
    ("__TAURI_INTERNALS__" in window || "__TAURI__" in window)
  );
}

const notDesktopResult = (label: string): ActionResult => ({
  success: false,
  implemented: false,
  message: `${label} membutuhkan runtime desktop Tauri (npm run tauri dev).`,
});

const PREVIEW_WORKSPACE: WorkspaceInfo = {
  appName: "WebDevDock",
  appVersion: "0.1.0",
  osId: "windows",
  baseDir: "D:\\Local-Server",
  wwwDir: "D:\\Local-Server\\www",
  nginxDir: "D:\\Local-Server\\nginx",
  sitesEnabledDir: "D:\\Local-Server\\nginx\\conf\\sites-enabled",
  phpDir: "D:\\Local-Server\\php",
  binDir: "D:\\Local-Server\\bin",
  caDir: "D:\\Local-Server\\ssl-ca",
  hostsFile: "C:\\Windows\\System32\\drivers\\etc\\hosts",
  settingsFile: "D:\\Local-Server\\config\\webdevdock-settings.json",
  portableMode: "legacy-drop-in",
  projectCount: 0,
};

const PREVIEW_STATUS: FullSystemStatus = {
  nginx: false,
  baseDir: "D:\\Local-Server",
  resources: {
    cpu: 0,
    ram: { total: 0, used: 0, percent: 0 },
    disk: { mount: "C:", total: 0, used: 0, percent: 0 },
    uptime: "0h 0m",
    network: { sent: "0 B/s", received: "0 B/s" },
  },
  services: {
    mysql: { active: false, port: 3306, version: "8.0" },
    pgsql: { active: false, port: 5432, version: "16" },
    mongodb: { active: false, port: 27017, version: "7.0" },
    phpVersions: [
      { version: "7.4", port: 9074, active: false, installed: true },
      { version: "8.0", port: 9080, active: false, installed: true },
      { version: "8.1", port: 9081, active: false, installed: true },
      { version: "8.2", port: 9082, active: false, installed: true },
      { version: "8.3", port: 9083, active: false, installed: true },
      { version: "8.4", port: 9084, active: false, installed: true },
    ],
  },
  devTools: {
    php: { version: null, path: null },
    composer: { version: null, path: null },
    node: { version: null, path: null },
    npm: { version: null, path: null },
  },
  os: {
    platform: "windows",
    hostname: "localhost",
    release: "preview",
    arch: "x64",
    cpuModel: "Run via `npm run tauri dev` for live Rust metrics",
  },
};

export const bridge = {
  async getWorkspaceInfo(): Promise<WorkspaceInfo> {
    if (!isTauriRuntime()) return PREVIEW_WORKSPACE;
    return invoke<WorkspaceInfo>("get_workspace_info");
  },

  async getSystemStatus(): Promise<FullSystemStatus> {
    if (!isTauriRuntime()) return PREVIEW_STATUS;
    return invoke<FullSystemStatus>("get_system_status");
  },

  async listProjects(): Promise<Project[]> {
    if (!isTauriRuntime()) return [];
    return invoke<Project[]>("list_projects");
  },

  async getSettings(): Promise<SettingsV2> {
    if (!isTauriRuntime()) {
      return {
        schemaVersion: 2,
        phpmyadminUrl: "https://phpmyadmin.test",
        disableMetrics: false,
        wwwDir: "",
        dbSettings: { mysqlPort: 3306, pgsqlPort: 5432, mongodbPort: 27017 },
        dbCredentials: {
          mysql: { host: "localhost", user: "root", pass: "" },
          pgsql: { host: "localhost", user: "postgres", pass: "" },
          mongodb: { host: "localhost", user: "", pass: "" },
        },
        windows: {
          navicat: "",
          compass: "",
          dbeaver: "",
          mysqlBin: "",
          pgsqlBin: "",
          mongodbBin: "",
        },
        linux: {
          navicat: "",
          compass: "mongodb-compass",
          dbeaver: "dbeaver",
          mysqlBin: "mysql",
          pgsqlBin: "psql",
          mongodbBin: "mongosh",
        },
        ui: {
          theme: "dark",
          viewMode: "compact",
          settingsTab: "general",
          searchQuery: "",
          lastCreateFramework: "PHP",
          lastCreatePhp: "83",
          lastCreateDb: "mysql",
        },
        startup: {
          autoStartNginx: true,
          autoStartPhp: true,
          autoStartPhpMode: "smart",
          autoStartPhpVersions: ["8.2", "8.3"],
          stopServicesOnQuit: false,
        },
      };
    }
    return invoke<SettingsV2>("get_settings");
  },

  async saveSettings(settings: SettingsV2): Promise<ActionResult> {
    if (!isTauriRuntime()) return notDesktopResult("Save Settings");
    return invoke<ActionResult>("save_settings", { settings });
  },

  async readConfigFile(
    fileType: "vhost" | "hosts" | "php_ini",
    name?: string
  ): Promise<FileReadResult> {
    if (!isTauriRuntime()) {
      throw new Error("Config file reader requires Tauri desktop runtime.");
    }
    return invoke<FileReadResult>("read_config_file", {
      fileType,
      name: name ?? null,
    });
  },

  async writeConfigFile(
    fileType: "vhost" | "hosts" | "php_ini",
    content: string,
    name?: string
  ): Promise<ActionResult> {
    if (!isTauriRuntime()) return notDesktopResult("Write Config");
    return invoke<ActionResult>("write_config_file", {
      fileType,
      name: name ?? null,
      content,
    });
  },

  async getNginxLogs(
    logType: "nginx_access" | "nginx_error"
  ): Promise<string> {
    if (!isTauriRuntime()) return "Run inside Tauri desktop app to view logs.";
    return invoke<string>("get_nginx_logs", { logType });
  },

  async getProjectLogs(name: string): Promise<ProjectLogs> {
    if (!isTauriRuntime()) return { output: "", error: "" };
    return invoke<ProjectLogs>("get_project_logs", { name });
  },

  async openFolder(target: string): Promise<ActionResult> {
    if (!isTauriRuntime()) return notDesktopResult("Open Folder");
    return invoke<ActionResult>("open_folder", { target });
  },

  async openUrl(url: string): Promise<ActionResult> {
    if (!isTauriRuntime()) {
      window.open(url, "_blank", "noopener,noreferrer");
      return { success: true, implemented: true, message: "Opened in tab" };
    }
    return invoke<ActionResult>("open_url", { url });
  },

  async openApp(
    appName: "navicat" | "compass" | "dbeaver"
  ): Promise<ActionResult> {
    if (!isTauriRuntime()) return notDesktopResult(`Open ${appName}`);
    return invoke<ActionResult>("open_app", { appName });
  },

  async openSystemTool(
    kind: "win_system" | "win_env"
  ): Promise<ActionResult> {
    if (!isTauriRuntime()) return notDesktopResult("Open System Tool");
    return invoke<ActionResult>("open_system_tool", { kind });
  },

  async pickFolder(defaultPath?: string): Promise<string | null> {
    if (!isTauriRuntime()) return null;
    const selected = await openDialog({
      directory: true,
      multiple: false,
      defaultPath: defaultPath || undefined,
      title: "Pilih Folder WWW Proyek",
    });
    return typeof selected === "string" ? selected : null;
  },

  async consumeStartupNotice(): Promise<ActionResult | null> {
    if (!isTauriRuntime()) return null;
    return invoke<ActionResult | null>("consume_startup_notice");
  },

  async onStartupAutostartDone(
    handler: (result: ActionResult) => void
  ): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen<ActionResult>("startup-autostart-done", (event) => {
      handler(event.payload);
    });
  },

  async toggleAllServices(command: "start" | "stop"): Promise<ActionResult> {
    if (!isTauriRuntime()) return notDesktopResult("Toggle All Services");
    return invoke<ActionResult>("toggle_all_services", { command });
  },

  async toggleNginx(
    command: "start" | "stop" | "reload" | "restart"
  ): Promise<ActionResult> {
    if (!isTauriRuntime()) return notDesktopResult("Toggle Nginx");
    return invoke<ActionResult>("toggle_nginx", { command });
  },

  async togglePhp(
    version: string,
    command: "start" | "stop"
  ): Promise<ActionResult> {
    if (!isTauriRuntime()) return notDesktopResult("Toggle PHP");
    return invoke<ActionResult>("toggle_php", { version, command });
  },

  async toggleDbService(
    service: "mysql" | "pgsql" | "mongodb",
    command: "start" | "stop" | "restart"
  ): Promise<ActionResult> {
    if (!isTauriRuntime()) return notDesktopResult("Toggle Database");
    return invoke<ActionResult>("toggle_db_service", { service, command });
  },

  async toggleProjectRuntime(
    name: string,
    action: "start" | "stop" | "restart",
    path: string,
    port: string
  ): Promise<ActionResult> {
    if (!isTauriRuntime()) return notDesktopResult("Toggle Project Runtime");
    return invoke<ActionResult>("toggle_project_runtime", {
      name,
      action,
      path,
      port,
    });
  },

  async createProject(input: CreateProjectInput): Promise<ActionResult> {
    if (!isTauriRuntime()) return notDesktopResult("Create Project");
    return invoke<ActionResult>("create_project", {
      name: input.name,
      framework: input.framework,
      phpVersion: input.phpVersion,
      nodePort: input.nodePort,
      db: input.db,
    });
  },

  async deleteProject(name: string): Promise<ActionResult> {
    if (!isTauriRuntime()) return notDesktopResult("Delete Project");
    return invoke<ActionResult>("delete_project", { name });
  },

  async fixProject(input: FixProjectInput): Promise<ActionResult> {
    if (!isTauriRuntime()) return notDesktopResult("Fix Project");
    return invoke<ActionResult>("fix_project", {
      name: input.name,
      framework: input.framework,
      phpVersion: input.phpVersion,
      nodePort: input.nodePort,
      db: input.db,
    });
  },

  async generateRootCa(): Promise<ActionResult> {
    if (!isTauriRuntime()) return notDesktopResult("Generate Root CA");
    return invoke<ActionResult>("generate_root_ca");
  },

  async generateProjectSsl(name: string): Promise<ActionResult> {
    if (!isTauriRuntime()) return notDesktopResult("Generate Project SSL");
    return invoke<ActionResult>("generate_project_ssl", { name });
  },

  async createDatabase(
    dbType: string,
    dbName: string
  ): Promise<DbCreateResult> {
    if (!isTauriRuntime()) {
      return {
        success: false,
        dbName: "",
        existed: false,
        message: notDesktopResult("Create Database").message,
      };
    }
    return invoke<DbCreateResult>("create_database", { dbType, dbName });
  },

  async testDbConnection(
    dbType: "mysql" | "pgsql" | "mongodb",
    opts?: TestDbConnectionOptions
  ): Promise<ActionResult> {
    if (!isTauriRuntime()) return notDesktopResult("Test DB Connection");
    return invoke<ActionResult>("test_db_connection", {
      dbType,
      host: opts?.host ?? null,
      port: opts?.port ?? null,
      user: opts?.user ?? null,
      pass: opts?.pass ?? null,
      binPath: opts?.binPath ?? null,
    });
  },

  async setupComposer(): Promise<ActionResult> {
    if (!isTauriRuntime()) return notDesktopResult("Setup Composer");
    return invoke<ActionResult>("setup_composer");
  },

  async setupNvm(): Promise<ActionResult> {
    if (!isTauriRuntime()) return notDesktopResult("Setup NVM");
    return invoke<ActionResult>("setup_nvm");
  },

  async fixPath(): Promise<ActionResult> {
    if (!isTauriRuntime()) return notDesktopResult("Fix Path");
    return invoke<ActionResult>("fix_path");
  },

  async runMaintenance(
    scriptName: "register-path" | "fix-php-ssl"
  ): Promise<ActionResult> {
    if (!isTauriRuntime()) return notDesktopResult("Run Maintenance");
    return invoke<ActionResult>("run_maintenance", { scriptName });
  },
};
