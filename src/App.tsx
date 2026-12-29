import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Activity, Copy, FolderKanban, Server, Wrench } from "lucide-react";
import { toast } from "sonner";
import { EcosystemPanel } from "@/components/dashboard/EcosystemPanel";
import { MetricsPanel } from "@/components/dashboard/MetricsPanel";
import { ProjectsPanel } from "@/components/dashboard/ProjectsPanel";
import { QuickActionsBar } from "@/components/dashboard/QuickActionsBar";
import { ServicesPanel } from "@/components/dashboard/ServicesPanel";
import { CreateProjectDialog } from "@/components/dialogs/CreateProjectDialog";
import { DeleteConfirmDialog } from "@/components/dialogs/DeleteConfirmDialog";
import {
  FileEditorDialog,
  type EditFileState,
} from "@/components/dialogs/FileEditorDialog";
import { FixProjectDialog } from "@/components/dialogs/FixProjectDialog";
import {
  LogViewerDialog,
  type LogViewerState,
} from "@/components/dialogs/LogViewerDialog";
import { SettingsDialog } from "@/components/dialogs/SettingsDialog";
import { HeaderBar } from "@/components/layout/HeaderBar";
import { Button } from "@/components/ui/button";
import { bridge } from "@/lib/bridge";
import type {
  ActionResult,
  DesktopTab,
  FrameworkKind,
  FullSystemStatus,
  Project,
  SettingsV2,
  WorkspaceInfo,
} from "@/types/webdevdock";

export default function App() {
  const [workspace, setWorkspace] = useState<WorkspaceInfo | null>(null);
  const [status, setStatus] = useState<FullSystemStatus | null>(null);
  const [projects, setProjects] = useState<Project[]>([]);
  const [settings, setSettings] = useState<SettingsV2 | null>(null);

  const [theme, setTheme] = useState<"dark" | "light">(() => {
    try {
      const saved = localStorage.getItem("webdevdock_theme");
      return saved === "light" ? "light" : "dark";
    } catch {
      return "dark";
    }
  });
  const [viewMode, setViewMode] = useState<"full" | "compact">(() => {
    try {
      const saved = localStorage.getItem("webdevdock_view_mode");
      return saved === "full" ? "full" : "compact";
    } catch {
      return "compact";
    }
  });
  const [activeTab, setActiveTab] = useState<DesktopTab>(() => {
    try {
      const saved = localStorage.getItem("webdevdock_active_tab");
      if (saved === "development" || saved === "metrics" || saved === "projects") {
        return saved;
      }
      return "development";
    } catch {
      return "development";
    }
  });
  const [searchQuery, setSearchQuery] = useState(() => {
    try {
      return localStorage.getItem("webdevwin_search_query") || "";
    } catch {
      return "";
    }
  });
  const settingsRef = useRef<SettingsV2 | null>(null);
  settingsRef.current = settings;

  const [ecoLoading, setEcoLoading] = useState<string | null>(null);
  const [nginxBusy, setNginxBusy] = useState(false);
  const [stackBusy, setStackBusy] = useState(false);
  const startupToastShownRef = useRef(false);
  const [createLoading, setCreateLoading] = useState(false);
  const [isCreateOpen, setIsCreateOpen] = useState(false);
  const [isSettingsOpen, setIsSettingsOpen] = useState(false);
  const [deleteTarget, setDeleteTarget] = useState<string | null>(null);
  const [deleteLoading, setDeleteLoading] = useState(false);
  const [fixTarget, setFixTarget] = useState<Project | null>(null);

  const [editFile, setEditFile] = useState<EditFileState>({
    isOpen: false,
    type: "hosts",
    path: "",
    content: "",
  });

  const [logViewer, setLogViewer] = useState<LogViewerState>({
    isOpen: false,
    type: null,
    content: "",
  });

  const lastProjectsHashRef = useRef<string>("");
  const lastWorkspaceHashRef = useRef<string>("");
  const lastStatusHashRef = useRef<string>("");
  const pollTickRef = useRef<number>(0);
  const tabPersistTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  const isAnyDialogOpen =
    isCreateOpen ||
    isSettingsOpen ||
    deleteTarget !== null ||
    fixTarget !== null ||
    editFile.isOpen ||
    logViewer.isOpen;

  const isAnyDialogOpenRef = useRef(isAnyDialogOpen);
  isAnyDialogOpenRef.current = isAnyDialogOpen;

  const activeTabRef = useRef<DesktopTab>(activeTab);
  activeTabRef.current = activeTab;

  const initialCreateDefaults = useMemo(
    () => ({
      framework:
        (settings?.ui?.lastCreateFramework as FrameworkKind) || "PHP",
      phpVersion: settings?.ui?.lastCreatePhp || "83",
      db: settings?.ui?.lastCreateDb || "mysql",
    }),
    [
      settings?.ui?.lastCreateFramework,
      settings?.ui?.lastCreatePhp,
      settings?.ui?.lastCreateDb,
    ]
  );

  useEffect(() => {
    const root = document.documentElement;
    if (theme === "dark") {
      root.classList.add("dark");
    } else {
      root.classList.remove("dark");
    }
    try {
      localStorage.setItem("webdevdock_theme", theme);
    } catch {
      /* ignore storage errors */
    }
  }, [theme]);

  const persistUiPrefs = useCallback(
    (patch: Partial<NonNullable<SettingsV2["ui"]>>) => {
      const cur = settingsRef.current;
      if (!cur) return;
      const next: SettingsV2 = {
        ...cur,
        ui: {
          theme: cur.ui?.theme || theme,
          viewMode: cur.ui?.viewMode || viewMode,
          activeTab: cur.ui?.activeTab || activeTab,
          settingsTab: cur.ui?.settingsTab || "general",
          searchQuery: cur.ui?.searchQuery || "",
          lastCreateFramework: cur.ui?.lastCreateFramework || "PHP",
          lastCreatePhp: cur.ui?.lastCreatePhp || "83",
          lastCreateDb: cur.ui?.lastCreateDb || "mysql",
          ...patch,
        },
      };
      setSettings(next);
      bridge.saveSettings(next).catch(() => {});
    },
    [theme, viewMode, activeTab]
  );

  const updateTheme = (nextTheme: "dark" | "light") => {
    setTheme(nextTheme);
    persistUiPrefs({ theme: nextTheme });
  };

  const updateViewMode = (nextMode: "full" | "compact") => {
    setViewMode(nextMode);
    try {
      localStorage.setItem("webdevdock_view_mode", nextMode);
    } catch {
      /* ignore */
    }
    persistUiPrefs({ viewMode: nextMode });
  };

  const updateActiveTab = useCallback((nextTab: DesktopTab) => {
    setActiveTab(nextTab);
    try {
      localStorage.setItem("webdevdock_active_tab", nextTab);
    } catch {
      /* ignore */
    }
    // Debounce persisting activeTab to disk in background without triggering an extra setSettings re-render
    if (tabPersistTimerRef.current) {
      clearTimeout(tabPersistTimerRef.current);
    }
    tabPersistTimerRef.current = setTimeout(() => {
      const cur = settingsRef.current;
      if (!cur) return;
      const next: SettingsV2 = {
        ...cur,
        ui: {
          theme: cur.ui?.theme || "dark",
          viewMode: cur.ui?.viewMode || "compact",
          activeTab: nextTab,
          settingsTab: cur.ui?.settingsTab || "general",
          searchQuery: cur.ui?.searchQuery || "",
          lastCreateFramework: cur.ui?.lastCreateFramework || "PHP",
          lastCreatePhp: cur.ui?.lastCreatePhp || "83",
          lastCreateDb: cur.ui?.lastCreateDb || "mysql",
        },
      };
      settingsRef.current = next;
      bridge.saveSettings(next).catch(() => {});
    }, 500);
  }, []);

  const updateSearchQuery = (val: string) => {
    setSearchQuery(val);
    try {
      if (val) {
        localStorage.setItem("webdevwin_search_query", val);
      } else {
        localStorage.removeItem("webdevwin_search_query");
      }
    } catch {
      /* ignore storage errors */
    }
  };

  const showErrorToast = (title: string, message: string) => {
    toast.error(title, {
      duration: 10000,
      description: (
        <div className="flex flex-col gap-2 mt-1">
          <span className="font-mono text-[10px] p-1 rounded break-all">
            {message.substring(0, 150)}
            {message.length > 150 ? "..." : ""}
          </span>
          <Button
            size="sm"
            variant="ghost"
            className="h-6 text-[10px] w-full gap-2 bg-red-500/10 hover:bg-red-500/20 text-red-600 dark:text-red-400 border border-red-500/20 shadow-sm"
            onClick={(e) => {
              e.stopPropagation();
              navigator.clipboard.writeText(message);
              toast.success("Copied to clipboard!");
            }}
          >
            <Copy className="h-3 w-3" /> Copy Full Error
          </Button>
        </div>
      ),
    });
  };

  const handleActionResult = (label: string, res: ActionResult) => {
    if (res.success) {
      toast.success(label, { description: res.message });
      loadAll();
    } else if (!res.implemented) {
      toast.info(label, { description: res.message });
    } else {
      showErrorToast(label, res.message);
    }
  };

  const refreshProjectsOnly = useCallback(async () => {
    try {
      const prj = await bridge.listProjects();
      const prjHash = JSON.stringify(prj);
      if (prjHash !== lastProjectsHashRef.current) {
        lastProjectsHashRef.current = prjHash;
        setProjects(prj);
      }
    } catch (e) {
      console.error(e);
    }
  }, []);

  const loadAll = useCallback(async (forceProjects = true) => {
    try {
      const [ws, st] = await Promise.all([
        bridge.getWorkspaceInfo(),
        bridge.getSystemStatus(),
      ]);
      const wsHash = JSON.stringify(ws);
      if (wsHash !== lastWorkspaceHashRef.current) {
        lastWorkspaceHashRef.current = wsHash;
        setWorkspace(ws);
      }
      const stHash = JSON.stringify(st);
      if (stHash !== lastStatusHashRef.current) {
        lastStatusHashRef.current = stHash;
        setStatus(st);
      }

      if (forceProjects) {
        await refreshProjectsOnly();
      }
    } catch (e) {
      console.error(e);
    }
  }, [refreshProjectsOnly]);

  useEffect(() => {
    loadAll(true);
    bridge
      .getSettings()
      .then((loaded) => {
        setSettings(loaded);
        if (loaded.ui?.theme === "light" || loaded.ui?.theme === "dark") {
          setTheme(loaded.ui.theme);
        }
        if (loaded.ui?.viewMode === "full" || loaded.ui?.viewMode === "compact") {
          setViewMode(loaded.ui.viewMode);
        }
        if (
          loaded.ui?.activeTab === "development" ||
          loaded.ui?.activeTab === "metrics" ||
          loaded.ui?.activeTab === "projects"
        ) {
          setActiveTab(loaded.ui.activeTab);
        }
      })
      .catch(console.error);

    const presentStartupNotice = (res: ActionResult) => {
      if (startupToastShownRef.current) return;
      startupToastShownRef.current = true;
      if (res.success) {
        toast.success("Auto-Start Selesai", { description: res.message });
      } else {
        toast.warning("Auto-Start Sebagian Gagal", {
          description: res.message,
          duration: 8000,
        });
      }
      loadAll(true);
    };

    bridge
      .consumeStartupNotice()
      .then((pending) => {
        if (pending) presentStartupNotice(pending);
      })
      .catch(() => {});

    let unlisten: (() => void) | null = null;
    bridge
      .onStartupAutostartDone((res) => presentStartupNotice(res))
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});

    const interval = setInterval(() => {
      // Pause background polling while any modal dialog/dropdown is open
      // to guarantee zero UI/dropdown stutter in WebView2.
      if (isAnyDialogOpenRef.current) return;
      pollTickRef.current += 1;
      const shouldFetchProjects =
        activeTabRef.current === "projects" && pollTickRef.current % 3 === 0;
      loadAll(shouldFetchProjects);
    }, 3000);
    return () => {
      clearInterval(interval);
      if (unlisten) unlisten();
    };
  }, [loadAll]);

  // Refresh only projects list lazily in background after switching to Projects tab
  useEffect(() => {
    if (activeTab !== "projects") return;
    const t = setTimeout(() => {
      refreshProjectsOnly();
    }, 120);
    return () => clearTimeout(t);
  }, [activeTab, refreshProjectsOnly]);

  // Refresh immediately when all modal dialogs close
  const prevDialogOpenRef = useRef(false);
  useEffect(() => {
    if (prevDialogOpenRef.current && !isAnyDialogOpen) {
      loadAll(activeTabRef.current === "projects");
    }
    prevDialogOpenRef.current = isAnyDialogOpen;
  }, [isAnyDialogOpen, loadAll]);

  const handleOpenFileEditor = async (
    type: "vhost" | "hosts" | "php_ini",
    name?: string
  ) => {
    try {
      const file = await bridge.readConfigFile(type, name);
      setEditFile({
        isOpen: true,
        type,
        name,
        path: file.path,
        content: file.content,
      });
    } catch (e: unknown) {
      showErrorToast("Error Reading File", String(e));
    }
  };

  const handleOpenNginxLogs = async (
    logType: "nginx_access" | "nginx_error"
  ) => {
    try {
      const logs = await bridge.getNginxLogs(logType);
      setLogViewer({
        isOpen: true,
        type: logType,
        content: logs || "No logs found.",
      });
    } catch (e: unknown) {
      toast.error("Failed to load logs", { description: String(e) });
    }
  };

  const handleOpenProjectLogs = async (project: Project) => {
    try {
      const logs = await bridge.getProjectLogs(project.name);
      setLogViewer({
        isOpen: true,
        type: "node_logs",
        projectName: project.name,
        content: logs,
      });
    } catch (e: unknown) {
      toast.error("Failed to load project logs", { description: String(e) });
    }
  };

  if (!status) {
    return (
      <div className="min-h-screen bg-neutral-950 text-white flex items-center justify-center">
        <div className="flex flex-col items-center gap-4">
          <div className="relative h-16 w-16">
            <div className="absolute inset-0 rounded-full border-t-2 border-r-2 border-emerald-500 animate-spin" />
            <div className="absolute inset-2 rounded-full border-b-2 border-l-2 border-blue-500 animate-[spin_1.5s_linear_infinite_reverse]" />
            <div className="absolute inset-5 rounded-full bg-neutral-800 flex items-center justify-center animate-pulse">
              <Server className="h-4 w-4 text-white opacity-50" />
            </div>
          </div>
          <div className="text-neutral-400 font-mono text-sm tracking-wider animate-pulse flex items-center gap-1">
            <span className="inline-block w-1 h-1 bg-emerald-500 rounded-full animate-bounce delay-100" />
            <span className="inline-block w-1 h-1 bg-blue-500 rounded-full animate-bounce delay-200" />
            <span className="inline-block w-1 h-1 bg-purple-500 rounded-full animate-bounce delay-300" />
            <span className="ml-2">SYSTEM INITIALIZING</span>
          </div>
        </div>
      </div>
    );
  }

  const allowDesktopScroll = activeTab === "projects" && viewMode === "full";

  return (
    <div
      className={`h-screen ${
        allowDesktopScroll
          ? "overflow-y-auto custom-scrollbar"
          : "lg:overflow-hidden overflow-y-auto custom-scrollbar"
      } pt-4 pb-6 lg:pt-14 lg:pb-10 px-6 font-sans transition-colors duration-300 flex flex-col ${
        theme === "dark"
          ? "bg-neutral-950 text-white"
          : "bg-neutral-50 text-neutral-900"
      }`}
    >
      <div className="max-w-7xl w-full mx-auto flex flex-col gap-5">
        <HeaderBar
          nginxRunning={status.nginx}
          nginxBusy={nginxBusy}
          theme={theme}
          onSetTheme={updateTheme}
          onOpenSettings={() => setIsSettingsOpen(true)}
          onToggleNginx={async (cmd) => {
            if (nginxBusy) return;
            setNginxBusy(true);
            const verb =
              cmd === "start"
                ? "Starting"
                : cmd === "restart"
                  ? "Restarting"
                  : "Stopping";
            toast.info(`${verb} Nginx...`, { description: "Please wait..." });
            try {
              const res = await bridge.toggleNginx(cmd);
              handleActionResult(`Nginx ${cmd}`, res);
            } catch (err) {
              showErrorToast(`Nginx ${cmd}`, String(err));
            } finally {
              setNginxBusy(false);
            }
          }}
        />

        {/* Desktop 3-Tab Navigation Bar */}
        <div
          role="tablist"
          aria-label="Workspace Views"
          className={`p-1 rounded-2xl border grid grid-cols-3 gap-1.5 shadow-sm shrink-0 ${
            theme === "dark"
              ? "bg-neutral-900/90 border-neutral-800"
              : "bg-white border-neutral-200"
          }`}
        >
          {(
            [
              {
                id: "development" as DesktopTab,
                label: "Development",
                icon: Wrench,
                badge: status.nginx ? "Online" : "Offline",
                badgeCls: status.nginx
                  ? "bg-emerald-500/15 text-emerald-400 border-emerald-500/30"
                  : "bg-neutral-500/15 text-neutral-400 border-neutral-500/30",
              },
              {
                id: "metrics" as DesktopTab,
                label: "System Metrics",
                icon: Activity,
                badge:
                  settings?.disableMetrics
                    ? "OFF"
                    : `${Math.round(status.resources.cpu)}% CPU`,
                badgeCls: settings?.disableMetrics
                  ? "bg-neutral-500/15 text-neutral-400 border-neutral-500/30"
                  : "bg-blue-500/15 text-blue-400 border-blue-500/30",
              },
              {
                id: "projects" as DesktopTab,
                label: "Projects",
                icon: FolderKanban,
                badge: String(projects.length || workspace?.projectCount || 0),
                badgeCls:
                  theme === "dark"
                    ? "bg-emerald-500/15 text-emerald-400 border-emerald-500/30"
                    : "bg-emerald-50 text-emerald-700 border-emerald-200",
              },
            ] as const
          ).map((item) => {
            const Icon = item.icon;
            const isActive = activeTab === item.id;
            return (
              <button
                key={item.id}
                type="button"
                role="tab"
                aria-selected={isActive}
                onClick={() => updateActiveTab(item.id)}
                className={`flex items-center justify-center gap-2 py-2 px-4 rounded-xl text-sm font-bold transition-colors duration-150 cursor-pointer ${
                  isActive
                    ? theme === "dark"
                      ? "bg-gradient-to-r from-blue-600/20 to-emerald-500/20 text-white border border-blue-500/30 shadow-sm"
                      : "bg-gradient-to-r from-blue-50 to-emerald-50 text-neutral-900 border border-blue-200 shadow-sm"
                    : theme === "dark"
                      ? "text-neutral-400 hover:text-white hover:bg-neutral-800/60 border border-transparent"
                      : "text-neutral-500 hover:text-neutral-900 hover:bg-neutral-100/70 border border-transparent"
                }`}
              >
                <Icon
                  className={`h-4 w-4 ${
                    isActive
                      ? "text-emerald-400"
                      : theme === "dark"
                        ? "text-neutral-500"
                        : "text-neutral-400"
                  }`}
                />
                <span>{item.label}</span>
                <span
                  className={`text-[10px] font-mono px-1.5 py-0.5 rounded-md border ${item.badgeCls}`}
                >
                  {item.badge}
                </span>
              </button>
            );
          })}
        </div>

        {/* Tab 1: Development (kept mounted for instant tab switch) */}
        <div
          className={activeTab === "development" ? "space-y-5" : "hidden"}
          aria-hidden={activeTab !== "development"}
        >
          <QuickActionsBar
              theme={theme}
              status={status}
              settings={settings}
              osId={workspace?.osId || status.os.platform || "windows"}
              stackBusy={stackBusy}
              onToggleAll={async (cmd) => {
                if (stackBusy) return;
                setStackBusy(true);
                toast.info(
                  cmd === "start"
                    ? "Starting Nginx & PHP..."
                    : "Stopping Nginx & PHP...",
                  {
                    description:
                      cmd === "start"
                        ? "Menyalakan Nginx dan PHP FastCGI sesuai konfigurasi..."
                        : "Menghentikan Nginx dan seluruh PHP FastCGI yang aktif...",
                  }
                );
                try {
                  const res = await bridge.toggleAllServices(cmd);
                  handleActionResult(
                    cmd === "start" ? "Start All Services" : "Stop All Services",
                    res
                  );
                } catch (err) {
                  showErrorToast(
                    cmd === "start" ? "Start All Services" : "Stop All Services",
                    String(err)
                  );
                } finally {
                  setStackBusy(false);
                }
              }}
              onOpenUrl={(url) => bridge.openUrl(url)}
              onOpenErrorLogs={() => handleOpenNginxLogs("nginx_error")}
              onOpenApp={async (appName) => {
                toast.info(`Opening ${appName}...`, {
                  description: "Attempting to launch application...",
                });
                const res = await bridge.openApp(appName);
                if (res.success) {
                  toast.success(
                    `${appName.charAt(0).toUpperCase() + appName.slice(1)} Opened`,
                    { description: res.message }
                  );
                } else {
                  toast.error("Launch Failed", { description: res.message });
                }
              }}
            />

            {status.devTools && (
              <EcosystemPanel
                theme={theme}
                devTools={status.devTools}
                ecoLoading={ecoLoading}
                onFixPath={async () => {
                  setEcoLoading("fixpath");
                  try {
                    const res = await bridge.fixPath();
                    handleActionResult("Fix Path Conflicts", res);
                  } finally {
                    setEcoLoading(null);
                  }
                }}
                onOpenEnvVars={async () => {
                  const res = await bridge.openSystemTool("win_env");
                  if (!res.success)
                    toast.error("Failed to open Environment Variables", {
                      description: res.message,
                    });
                }}
                onSetupComposer={async () => {
                  setEcoLoading("composer");
                  try {
                    const res = await bridge.setupComposer();
                    handleActionResult("Composer Setup", res);
                  } finally {
                    setEcoLoading(null);
                  }
                }}
                onSetupNvm={async () => {
                  setEcoLoading("nvm");
                  try {
                    const res = await bridge.setupNvm();
                    handleActionResult("NVM Setup", res);
                  } finally {
                    setEcoLoading(null);
                  }
                }}
              />
            )}
        </div>

        {/* Tab 2: System Metrics & Stack Services (kept mounted for instant tab switch) */}
        <div
          className={
            activeTab === "metrics"
              ? "grid grid-cols-1 md:grid-cols-2 gap-5"
              : "hidden"
          }
          aria-hidden={activeTab !== "metrics"}
        >
          <MetricsPanel
              theme={theme}
              status={status}
              metricsEnabled={!(settings?.disableMetrics ?? false)}
              onToggleMetrics={async (enabled) => {
                const base = settings ?? (await bridge.getSettings());
                const next: SettingsV2 = {
                  ...base,
                  disableMetrics: !enabled,
                };
                const res = await bridge.saveSettings(next);
                if (res.success) {
                  setSettings(next);
                  toast.success(
                    enabled
                      ? "System Metrics Enabled"
                      : "System Metrics Disabled",
                    {
                      description: enabled
                        ? "CPU, RAM, Disk, and Network monitoring is active."
                        : "Telemetry paused to save system resources.",
                    }
                  );
                  loadAll(false);
                } else {
                  showErrorToast("Toggle Metrics Failed", res.message);
                }
              }}
              onOpenSystemAbout={async () => {
                const res = await bridge.openSystemTool("win_system");
                if (!res.success)
                  toast.error("System Info", { description: res.message });
              }}
            />

            <ServicesPanel
              theme={theme}
              status={status}
              onOpenSettings={() => setIsSettingsOpen(true)}
              onTogglePhp={async (version, cmd) => {
                const verb = cmd === "start" ? "Starting" : "Stopping";
                toast.info(`${verb} PHP ${version}...`, {
                  description: "Please wait...",
                });
                try {
                  const res = await bridge.togglePhp(version, cmd);
                  handleActionResult(`PHP ${version} ${cmd}`, res);
                } catch (err) {
                  showErrorToast(`PHP ${version} ${cmd}`, String(err));
                }
              }}
              onToggleDb={async (service, cmd) => {
                const verb =
                  cmd === "start"
                    ? "Starting"
                    : cmd === "restart"
                      ? "Restarting"
                      : "Stopping";
                toast.info(`${verb} ${service.toUpperCase()}...`, {
                  description: "Please wait while we process your request.",
                });
                try {
                  const res = await bridge.toggleDbService(service, cmd);
                  handleActionResult(`${service.toUpperCase()} ${cmd}`, res);
                } catch (err) {
                  showErrorToast(`${service.toUpperCase()} ${cmd}`, String(err));
                }
              }}
              onEditPhpIni={(version) =>
                handleOpenFileEditor("php_ini", version.replace(/\./g, ""))
              }
            />
        </div>

        {/* Tab 3: Projects (8 items per page, kept mounted for instant tab switch) */}
        <div
          className={activeTab === "projects" ? "flex flex-col gap-5" : "hidden"}
          aria-hidden={activeTab !== "projects"}
        >
          <ProjectsPanel
            theme={theme}
            projects={projects}
            status={status}
            activeWwwDir={workspace?.wwwDir || `${status.baseDir}\\www`}
            searchQuery={searchQuery}
            viewMode={viewMode}
            onSearchChange={updateSearchQuery}
            onViewModeChange={updateViewMode}
            onPickWwwFolder={async () => {
              const picked = await bridge.pickFolder(
                settings?.wwwDir || workspace?.wwwDir
              );
              if (!picked) return;
              const base = settings ?? (await bridge.getSettings());
              const next: SettingsV2 = { ...base, wwwDir: picked };
              const res = await bridge.saveSettings(next);
              if (res.success) {
                setSettings(next);
                toast.success("WWW Folder Updated", { description: picked });
                loadAll(true);
              } else {
                showErrorToast("Failed Updating WWW Folder", res.message);
              }
            }}
            onOpenCreate={() => setIsCreateOpen(true)}
            onOpenUrl={(url) => bridge.openUrl(url)}
            onOpenFolder={async (path) => {
              const res = await bridge.openFolder(path);
              if (!res.success)
                toast.error("Open Folder", { description: res.message });
            }}
            onEditVhost={(name) => handleOpenFileEditor("vhost", name)}
            onGenerateSsl={async (name) => {
              const res = await bridge.generateProjectSsl(name);
              handleActionResult(`Generate SSL (${name}.test)`, res);
            }}
            onDelete={(name) => setDeleteTarget(name)}
            onFixProject={(project) => setFixTarget(project)}
            onToggleRuntime={async (project, action) => {
              const verb =
                action === "start"
                  ? "Starting"
                  : action === "restart"
                    ? "Restarting"
                    : "Stopping";
              toast.info(`${verb} ${project.name}...`, {
                description: `Managing ${project.framework} process...`,
              });
              try {
                const res = await bridge.toggleProjectRuntime(
                  project.name,
                  action,
                  project.path,
                  project.nodePort
                );
                handleActionResult(`${project.name} ${action}`, res);
              } catch (err) {
                showErrorToast(`${project.name} ${action}`, String(err));
              }
            }}
              onShowLogs={handleOpenProjectLogs}
              onEnsureDatabase={async (project) => {
                if (!project.db || project.db.toLowerCase() === "none") return;
                const label = project.db.toUpperCase();
                toast.info(`Checking ${label} Database...`, {
                  description: `Memastikan database untuk '${project.name}' tersedia...`,
                });
                try {
                  const res = await bridge.createDatabase(
                    project.db,
                    project.name
                  );
                  if (res.success) {
                    if (res.existed) {
                      toast.info(`${label} Database Ready`, {
                        description: res.message,
                      });
                    } else {
                      toast.success(`${label} Database Created`, {
                        description: res.message,
                      });
                    }
                  } else {
                    showErrorToast(`${label} Database Failed`, res.message);
                  }
                } catch (err) {
                  showErrorToast(`${label} Database Failed`, String(err));
                }
              }}
            />
        </div>

        {/* Dialogs */}
        <CreateProjectDialog
          open={isCreateOpen}
          theme={theme}
          loading={createLoading}
          initialDefaults={initialCreateDefaults}
          onSaveDefaults={(d) =>
            persistUiPrefs({
              lastCreateFramework: d.framework,
              lastCreatePhp: d.phpVersion,
              lastCreateDb: d.db,
            })
          }
          onOpenChange={setIsCreateOpen}
          onCreate={async (input) => {
            if (!input.name.trim()) {
              toast.error("Validation Error", {
                description: "Project name cannot be empty.",
              });
              return;
            }
            persistUiPrefs({
              lastCreateFramework: input.framework,
              lastCreatePhp: input.phpVersion,
              lastCreateDb: input.db,
            });
            setCreateLoading(true);
            try {
              const res = await bridge.createProject(input);
              handleActionResult(`Create Project (${input.name})`, res);
              if (res.success) setIsCreateOpen(false);
            } finally {
              setCreateLoading(false);
            }
          }}
        />

        <FixProjectDialog
          open={fixTarget !== null}
          theme={theme}
          project={fixTarget}
          onOpenChange={(open) => !open && setFixTarget(null)}
          onConfirm={async (input) => {
            setFixTarget(null);
            const res = await bridge.fixProject(input);
            handleActionResult(`Standardize Project (${input.name})`, res);
          }}
        />

        <DeleteConfirmDialog
          open={deleteTarget !== null}
          name={deleteTarget || ""}
          theme={theme}
          loading={deleteLoading}
          onClose={() => !deleteLoading && setDeleteTarget(null)}
          onConfirm={async () => {
            const name = deleteTarget || "";
            if (!name || deleteLoading) return;
            setDeleteLoading(true);
            toast.info(`Menghapus ${name}...`, {
              description: "Menghentikan proses, menghapus vhost, dan membersihkan folder...",
            });
            try {
              const res = await bridge.deleteProject(name);
              handleActionResult(`Delete Project (${name})`, res);
              if (res.success) {
                setDeleteTarget(null);
              }
            } catch (err) {
              showErrorToast(`Delete Project (${name})`, String(err));
            } finally {
              setDeleteLoading(false);
            }
          }}
        />

        <FileEditorDialog
          state={editFile}
          theme={theme}
          onChangeContent={(content) =>
            setEditFile((prev) => ({ ...prev, content }))
          }
          onClose={() => setEditFile((prev) => ({ ...prev, isOpen: false }))}
          onSave={async () => {
            const res = await bridge.writeConfigFile(
              editFile.type,
              editFile.content,
              editFile.name
            );
            handleActionResult("Save File", res);
            if (res.success) {
              setEditFile((prev) => ({ ...prev, isOpen: false }));
            }
          }}
        />

        <LogViewerDialog
          state={logViewer}
          theme={theme}
          onClose={() => setLogViewer((prev) => ({ ...prev, isOpen: false }))}
          onSwitchNginxLog={(type) => handleOpenNginxLogs(type)}
          onRefresh={() => {
            if (logViewer.type === "node_logs" && logViewer.projectName) {
              bridge
                .getProjectLogs(logViewer.projectName)
                .then((logs) =>
                  setLogViewer((prev) => ({ ...prev, content: logs }))
                );
            } else if (
              logViewer.type === "nginx_access" ||
              logViewer.type === "nginx_error"
            ) {
              handleOpenNginxLogs(logViewer.type);
            }
          }}
        />

        <SettingsDialog
          open={isSettingsOpen}
          theme={theme}
          osId={workspace?.osId || status.os.platform || "windows"}
          defaultWwwDir={`${status.baseDir}${workspace?.osId === "linux" ? "/www" : "\\www"}`}
          settings={settings}
          onOpenChange={setIsSettingsOpen}
          onSave={async (next, silent) => {
            const res = await bridge.saveSettings(next);
            if (res.success) {
              setSettings(next);
              toast.success("Settings Saved", {
                description: silent
                  ? "Perubahan terakhir otomatis disimpan saat dialog ditutup."
                  : "Your application paths and preferences have been updated.",
              });
              loadAll();
            } else {
              showErrorToast("Error Saving Settings", res.message);
            }
          }}
          onTestConnection={async (dbType, opts) => {
            const res = await bridge.testDbConnection(dbType, opts);
            handleActionResult(`Test ${dbType.toUpperCase()}`, res);
          }}
          onEditHosts={() => handleOpenFileEditor("hosts")}
          onGenerateSsl={async () => {
            const res = await bridge.generateRootCa();
            handleActionResult("Generate & Trust Root CA", res);
          }}
          onRunMaintenance={async (script) => {
            const res = await bridge.runMaintenance(script);
            handleActionResult(`Maintenance (${script})`, res);
          }}
        />
      </div>
    </div>
  );
}
