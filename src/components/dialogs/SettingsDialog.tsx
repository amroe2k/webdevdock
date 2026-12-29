import { useEffect, useState } from "react";
import {
  Eye,
  EyeOff,
  FileText,
  FolderOpen,
  RefreshCw,
  RotateCcw,
  Settings,
  Shield,
  Wrench,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { bridge } from "@/lib/bridge";
import type {
  AutoStartPhpMode,
  SettingsV2,
  StartupPreferences,
  TestDbConnectionOptions,
} from "@/types/webdevdock";

const PHP_VERSION_OPTIONS = ["7.4", "8.0", "8.1", "8.2", "8.3", "8.4"] as const;

const DEFAULT_STARTUP: StartupPreferences = {
  autoStartNginx: true,
  autoStartPhp: true,
  autoStartPhpMode: "smart",
  autoStartPhpVersions: ["8.2", "8.3"],
  stopServicesOnQuit: false,
};

interface SettingsDialogProps {
  open: boolean;
  theme: "dark" | "light";
  osId: string;
  defaultWwwDir: string;
  settings: SettingsV2 | null;
  onOpenChange: (open: boolean) => void;
  onSave: (next: SettingsV2, silent?: boolean) => Promise<void>;
  onTestConnection: (
    dbType: "mysql" | "pgsql" | "mongodb",
    opts?: TestDbConnectionOptions
  ) => Promise<void>;
  onEditHosts: () => void;
  onGenerateSsl: () => Promise<void>;
  onRunMaintenance: (script: "register-path" | "fix-php-ssl") => Promise<void>;
}

export function SettingsDialog({
  open,
  theme,
  osId,
  defaultWwwDir,
  settings,
  onOpenChange,
  onSave,
  onTestConnection,
  onEditHosts,
  onGenerateSsl,
  onRunMaintenance,
}: SettingsDialogProps) {
  const [draft, setDraft] = useState<SettingsV2 | null>(settings);
  const [tab, setTab] = useState<"general" | "database" | "sys_security">(
    () => {
      const saved = settings?.ui?.settingsTab;
      if (saved === "database" || saved === "sys_security") return saved;
      return "general";
    }
  );
  const [showPasswords, setShowPasswords] = useState({
    mysql: false,
    pgsql: false,
    mongodb: false,
  });
  const [saving, setSaving] = useState(false);
  const [testingDb, setTestingDb] = useState<
    "mysql" | "pgsql" | "mongodb" | null
  >(null);

  useEffect(() => {
    if (open && settings) {
      setDraft(settings);
      const savedTab = settings.ui?.settingsTab;
      if (
        savedTab === "general" ||
        savedTab === "database" ||
        savedTab === "sys_security"
      ) {
        setTab(savedTab);
      }
    }
  }, [settings, open]);

  if (!draft) return null;

  const profileKey: "windows" | "linux" =
    osId === "linux" ? "linux" : "windows";
  const osProfile = draft[profileKey];
  const startup: StartupPreferences = {
    ...DEFAULT_STARTUP,
    ...(draft.startup ?? {}),
  };

  const updateStartup = (patch: Partial<StartupPreferences>) => {
    setDraft({
      ...draft,
      startup: {
        ...startup,
        ...patch,
      },
    });
  };

  const toggleCustomPhpVersion = (ver: string) => {
    const exists = startup.autoStartPhpVersions.includes(ver);
    const nextVersions = exists
      ? startup.autoStartPhpVersions.filter((v) => v !== ver)
      : [...startup.autoStartPhpVersions, ver].sort();
    updateStartup({ autoStartPhpVersions: nextVersions });
  };

  const withCurrentTab = (next: SettingsV2): SettingsV2 => ({
    ...next,
    ui: {
      theme: next.ui?.theme || theme,
      viewMode: next.ui?.viewMode || "compact",
      activeTab: next.ui?.activeTab || "development",
      settingsTab: tab,
      searchQuery: next.ui?.searchQuery || "",
      lastCreateFramework: next.ui?.lastCreateFramework || "PHP",
      lastCreatePhp: next.ui?.lastCreatePhp || "83",
      lastCreateDb: next.ui?.lastCreateDb || "mysql",
    },
  });

  const hasChanges = (candidate: SettingsV2) =>
    JSON.stringify(candidate) !== JSON.stringify(settings);

  const handleSave = async () => {
    setSaving(true);
    try {
      await onSave(withCurrentTab(draft), false);
      onOpenChange(false);
    } finally {
      setSaving(false);
    }
  };

  // Auto-save any unsaved edits whenever the Settings dialog is closed
  // (via Close button, X, Escape, or clicking outside)
  const handleDialogOpenChange = async (nextOpen: boolean) => {
    if (!nextOpen && draft && !saving) {
      const finalDraft = withCurrentTab(draft);
      if (hasChanges(finalDraft)) {
        setSaving(true);
        try {
          await onSave(finalDraft, true);
        } finally {
          setSaving(false);
        }
      }
    }
    onOpenChange(nextOpen);
  };

  const inputCls = `col-span-3 h-9 text-xs font-mono ${
    theme === "dark"
      ? "bg-neutral-800 border-neutral-700 text-white"
      : "bg-white border-neutral-200 text-neutral-900"
  }`;

  return (
    <Dialog open={open} onOpenChange={handleDialogOpenChange}>
      <DialogContent
        className={`sm:max-w-[680px] w-[92vw] max-h-[95vh] flex flex-col p-0 gap-0 overflow-hidden ${
          theme === "dark"
            ? "bg-neutral-900 border-neutral-800 text-white"
            : "bg-white border-neutral-200 text-neutral-900"
        }`}
      >
        <DialogHeader
          className={`px-8 py-4 border-b z-10 ${
            theme === "dark"
              ? "border-neutral-800 bg-neutral-900"
              : "border-neutral-100 bg-white"
          }`}
        >
          <DialogTitle className="flex items-center gap-2">
            <Settings className="h-5 w-5 text-neutral-500" />
            System Settings
          </DialogTitle>
          <DialogDescription
            className={
              theme === "dark" ? "text-neutral-400" : "text-neutral-500"
            }
          >
            Configure application paths and system-wide tools.
          </DialogDescription>
        </DialogHeader>

        {/* Tabs Bar */}
        <div
          className={`flex border-b px-8 mb-2 ${
            theme === "dark" ? "border-neutral-800" : "border-neutral-100"
          }`}
        >
          <button
            type="button"
            onClick={() => setTab("general")}
            className={`px-6 py-3 text-sm font-bold transition-all border-b-2 ${
              tab === "general"
                ? "border-blue-500 text-blue-500"
                : "border-transparent text-neutral-500 hover:text-neutral-300"
            }`}
          >
            General Settings
          </button>
          <button
            type="button"
            onClick={() => setTab("database")}
            className={`px-6 py-3 text-sm font-bold transition-all border-b-2 ${
              tab === "database"
                ? "border-blue-500 text-blue-500"
                : "border-transparent text-neutral-500 hover:text-neutral-300"
            }`}
          >
            Database Accounts
          </button>
          <button
            type="button"
            onClick={() => setTab("sys_security")}
            className={`px-6 py-3 text-sm font-bold transition-all border-b-2 ${
              tab === "sys_security"
                ? "border-blue-500 text-blue-500"
                : "border-transparent text-neutral-500 hover:text-neutral-300"
            }`}
          >
            System & Security
          </button>
        </div>

        {/* Scrollable Body */}
        <div className="py-6 max-h-[65vh] overflow-y-auto px-8 custom-scrollbar">
          {tab === "general" ? (
            <div className="grid gap-6">
              <div className="space-y-4">
                <h3 className="text-xs font-bold uppercase tracking-widest opacity-50 px-1">
                  Performance
                </h3>
                <div
                  className={`flex items-center justify-between p-3 rounded-xl border ${
                    theme === "dark"
                      ? "border-neutral-800 bg-neutral-800/20"
                      : "border-neutral-200 bg-neutral-50"
                  }`}
                >
                  <div className="flex flex-col gap-1">
                    <span
                      className={`text-sm font-bold ${
                        theme === "dark" ? "text-white" : "text-neutral-900"
                      }`}
                    >
                      Disable Performance Metrics
                    </span>
                    <span className="text-[10px] opacity-60">
                      Turn off CPU, RAM, Disk, and Network monitoring to save
                      system resources.
                    </span>
                  </div>
                  <div className="flex items-center gap-2">
                    <input
                      type="checkbox"
                      checked={draft.disableMetrics}
                      onChange={(e) =>
                        setDraft({ ...draft, disableMetrics: e.target.checked })
                      }
                      className="w-5 h-5 rounded border-neutral-700 bg-neutral-800 text-blue-600 focus:ring-blue-500 accent-blue-600 cursor-pointer"
                    />
                  </div>
                </div>

                <h3 className="text-xs font-bold uppercase tracking-widest opacity-50 px-1 mt-4">
                  Startup & Automation
                </h3>
                <div
                  className={`p-3 rounded-xl border space-y-3 ${
                    theme === "dark"
                      ? "border-neutral-800 bg-neutral-800/20"
                      : "border-neutral-200 bg-neutral-50"
                  }`}
                >
                  <div className="flex items-center justify-between gap-3">
                    <div className="flex flex-col gap-0.5">
                      <span
                        className={`text-sm font-bold ${
                          theme === "dark" ? "text-white" : "text-neutral-900"
                        }`}
                      >
                        Auto-Start Nginx on Launch
                      </span>
                      <span className="text-[10px] opacity-60">
                        Otomatis menjalankan Nginx saat aplikasi WebDevDock dibuka.
                      </span>
                    </div>
                    <input
                      type="checkbox"
                      checked={startup.autoStartNginx}
                      onChange={(e) =>
                        updateStartup({ autoStartNginx: e.target.checked })
                      }
                      className="w-5 h-5 rounded border-neutral-700 bg-neutral-800 text-blue-600 focus:ring-blue-500 accent-blue-600 cursor-pointer"
                    />
                  </div>

                  <div
                    className={`border-t pt-3 flex items-center justify-between gap-3 ${
                      theme === "dark"
                        ? "border-neutral-800"
                        : "border-neutral-200"
                    }`}
                  >
                    <div className="flex flex-col gap-0.5">
                      <span
                        className={`text-sm font-bold ${
                          theme === "dark" ? "text-white" : "text-neutral-900"
                        }`}
                      >
                        Auto-Start PHP FastCGI on Launch
                      </span>
                      <span className="text-[10px] opacity-60">
                        Otomatis menjalankan PHP FastCGI saat WebDevDock dibuka.
                      </span>
                    </div>
                    <input
                      type="checkbox"
                      checked={startup.autoStartPhp}
                      onChange={(e) =>
                        updateStartup({ autoStartPhp: e.target.checked })
                      }
                      className="w-5 h-5 rounded border-neutral-700 bg-neutral-800 text-blue-600 focus:ring-blue-500 accent-blue-600 cursor-pointer"
                    />
                  </div>

                  {startup.autoStartPhp && (
                    <div
                      className={`rounded-lg p-2.5 space-y-2.5 border ${
                        theme === "dark"
                          ? "bg-neutral-900/60 border-neutral-800"
                          : "bg-white border-neutral-200"
                      }`}
                    >
                      <div className="grid grid-cols-3 gap-1.5">
                        {(
                          [
                            { id: "smart", label: "Smart Auto-Detect" },
                            { id: "custom", label: "Custom Versions" },
                            { id: "all", label: "All Installed" },
                          ] as { id: AutoStartPhpMode; label: string }[]
                        ).map((opt) => {
                          const active = startup.autoStartPhpMode === opt.id;
                          return (
                            <button
                              key={opt.id}
                              type="button"
                              onClick={() =>
                                updateStartup({ autoStartPhpMode: opt.id })
                              }
                              className={`px-2 py-1.5 rounded-md text-[11px] font-semibold transition-all border ${
                                active
                                  ? "bg-blue-600 text-white border-blue-500 shadow-sm"
                                  : theme === "dark"
                                    ? "bg-neutral-800/70 text-neutral-400 border-neutral-700 hover:text-white"
                                    : "bg-neutral-100 text-neutral-600 border-neutral-200 hover:text-neutral-900"
                              }`}
                            >
                              {opt.label}
                            </button>
                          );
                        })}
                      </div>

                      {startup.autoStartPhpMode === "smart" && (
                        <p className="text-[10px] opacity-65">
                          Hanya menyalakan versi PHP yang dipakai proyek di folder
                          WWW + PHP 8.2 untuk phpMyAdmin agar hemat RAM.
                        </p>
                      )}

                      {startup.autoStartPhpMode === "all" && (
                        <p className="text-[10px] opacity-65">
                          Menyalakan semua versi PHP FastCGI yang terpasang
                          (7.4–8.4) saat WebDevDock dibuka.
                        </p>
                      )}

                      {startup.autoStartPhpMode === "custom" && (
                        <div className="space-y-1.5">
                          <span className="text-[10px] opacity-65 block">
                            Pilih versi PHP yang selalu dinyalakan saat startup &
                            Start All:
                          </span>
                          <div className="flex flex-wrap gap-1.5">
                            {PHP_VERSION_OPTIONS.map((ver) => {
                              const picked =
                                startup.autoStartPhpVersions.includes(ver);
                              return (
                                <button
                                  key={ver}
                                  type="button"
                                  onClick={() => toggleCustomPhpVersion(ver)}
                                  className={`px-2.5 py-1 rounded-md text-[11px] font-mono font-bold border transition-all ${
                                    picked
                                      ? "bg-emerald-500/20 text-emerald-400 border-emerald-500/50"
                                      : theme === "dark"
                                        ? "bg-neutral-800 text-neutral-400 border-neutral-700 hover:text-white"
                                        : "bg-neutral-100 text-neutral-600 border-neutral-200 hover:text-neutral-900"
                                  }`}
                                >
                                  PHP {ver}
                                </button>
                              );
                            })}
                          </div>
                        </div>
                      )}
                    </div>
                  )}

                  <div
                    className={`border-t pt-3 flex items-center justify-between gap-3 ${
                      theme === "dark"
                        ? "border-neutral-800"
                        : "border-neutral-200"
                    }`}
                  >
                    <div className="flex flex-col gap-0.5">
                      <span
                        className={`text-sm font-bold ${
                          theme === "dark" ? "text-white" : "text-neutral-900"
                        }`}
                      >
                        Stop Nginx & PHP on Quit
                      </span>
                      <span className="text-[10px] opacity-60">
                        Biarkan nonaktif agar Nginx & PHP tetap berjalan di
                        background saat aplikasi ditutup (seperti Laragon/XAMPP).
                      </span>
                    </div>
                    <input
                      type="checkbox"
                      checked={startup.stopServicesOnQuit}
                      onChange={(e) =>
                        updateStartup({ stopServicesOnQuit: e.target.checked })
                      }
                      className="w-5 h-5 rounded border-neutral-700 bg-neutral-800 text-blue-600 focus:ring-blue-500 accent-blue-600 cursor-pointer"
                    />
                  </div>
                </div>

                <h3 className="text-xs font-bold uppercase tracking-widest opacity-50 px-1 mt-4">
                  Workspace Directory
                </h3>
                <div
                  className={`p-3 rounded-xl border space-y-2 ${
                    theme === "dark"
                      ? "border-neutral-800 bg-neutral-800/20"
                      : "border-neutral-200 bg-neutral-50"
                  }`}
                >
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex flex-col">
                      <span
                        className={`text-sm font-bold ${
                          theme === "dark" ? "text-white" : "text-neutral-900"
                        }`}
                      >
                        WWW Projects Folder
                      </span>
                      <span className="text-[10px] opacity-60">
                        Kosongkan untuk memakai folder bawaan ({defaultWwwDir}).
                      </span>
                    </div>
                  </div>
                  <div className="flex items-center gap-2">
                    <Input
                      value={draft.wwwDir || ""}
                      onChange={(e) =>
                        setDraft({ ...draft, wwwDir: e.target.value })
                      }
                      placeholder={defaultWwwDir}
                      className={`flex-1 h-9 text-xs font-mono ${
                        theme === "dark"
                          ? "bg-neutral-800 border-neutral-700 text-white"
                          : "bg-white border-neutral-200 text-neutral-900"
                      }`}
                    />
                    <Button
                      type="button"
                      variant="outline"
                      size="sm"
                      className="h-9 px-3 gap-1.5 text-xs"
                      onClick={async () => {
                        const picked = await bridge.pickFolder(
                          draft.wwwDir || defaultWwwDir
                        );
                        if (picked) {
                          setDraft({ ...draft, wwwDir: picked });
                        }
                      }}
                    >
                      <FolderOpen className="h-3.5 w-3.5 text-blue-500" />
                      Browse
                    </Button>
                    {draft.wwwDir && (
                      <Button
                        type="button"
                        variant="ghost"
                        size="icon"
                        className="h-9 w-9 text-neutral-400 hover:text-white"
                        title="Reset to default www folder"
                        onClick={() => setDraft({ ...draft, wwwDir: "" })}
                      >
                        <RotateCcw className="h-3.5 w-3.5" />
                      </Button>
                    )}
                  </div>
                </div>

                <h3 className="text-xs font-bold uppercase tracking-widest opacity-50 px-1 mt-6">
                  Application Paths ({profileKey})
                </h3>
                <div className="grid gap-3">
                  <div className="grid grid-cols-4 items-center gap-4">
                    <Label className="text-right text-xs">Navicat</Label>
                    <Input
                      value={osProfile.navicat}
                      onChange={(e) =>
                        setDraft({
                          ...draft,
                          [profileKey]: { ...osProfile, navicat: e.target.value },
                        })
                      }
                      className={inputCls}
                    />
                  </div>
                  <div className="grid grid-cols-4 items-center gap-4">
                    <Label className="text-right text-xs">Compass</Label>
                    <Input
                      value={osProfile.compass}
                      onChange={(e) =>
                        setDraft({
                          ...draft,
                          [profileKey]: { ...osProfile, compass: e.target.value },
                        })
                      }
                      className={inputCls}
                    />
                  </div>
                  <div className="grid grid-cols-4 items-center gap-4">
                    <Label className="text-right text-xs">DBeaver</Label>
                    <Input
                      value={osProfile.dbeaver}
                      onChange={(e) =>
                        setDraft({
                          ...draft,
                          [profileKey]: { ...osProfile, dbeaver: e.target.value },
                        })
                      }
                      className={inputCls}
                    />
                  </div>
                  <div className="grid grid-cols-4 items-center gap-4">
                    <Label className="text-right text-xs">phpMyAdmin</Label>
                    <Input
                      value={draft.phpmyadminUrl}
                      onChange={(e) =>
                        setDraft({ ...draft, phpmyadminUrl: e.target.value })
                      }
                      className={inputCls}
                      placeholder="e.g. https://phpmyadmin.test"
                    />
                  </div>
                  <div className="grid grid-cols-4 items-center gap-4">
                    <Label className="text-right text-xs">MySQL Bin</Label>
                    <Input
                      value={osProfile.mysqlBin}
                      onChange={(e) =>
                        setDraft({
                          ...draft,
                          [profileKey]: {
                            ...osProfile,
                            mysqlBin: e.target.value,
                          },
                        })
                      }
                      className={inputCls}
                    />
                  </div>
                  <div className="grid grid-cols-4 items-center gap-4">
                    <Label className="text-right text-xs">PgSQL Bin</Label>
                    <Input
                      value={osProfile.pgsqlBin}
                      onChange={(e) =>
                        setDraft({
                          ...draft,
                          [profileKey]: {
                            ...osProfile,
                            pgsqlBin: e.target.value,
                          },
                        })
                      }
                      className={inputCls}
                    />
                  </div>
                  <div className="grid grid-cols-4 items-center gap-4">
                    <Label className="text-right text-xs">MongoDB Bin</Label>
                    <Input
                      value={osProfile.mongodbBin}
                      onChange={(e) =>
                        setDraft({
                          ...draft,
                          [profileKey]: {
                            ...osProfile,
                            mongodbBin: e.target.value,
                          },
                        })
                      }
                      className={inputCls}
                    />
                  </div>
                </div>
              </div>
            </div>
          ) : tab === "sys_security" ? (
            <div className="grid gap-6">
              <div className="border border-blue-500/20 bg-blue-500/5 p-4 rounded-xl mb-4">
                <div className="flex items-start gap-3">
                  <Shield className="h-5 w-5 text-blue-500 mt-0.5 shrink-0" />
                  <div>
                    <h4
                      className={`text-sm font-bold ${
                        theme === "dark" ? "text-blue-400" : "text-blue-600"
                      }`}
                    >
                      Advanced System Controls
                    </h4>
                    <p
                      className={`text-xs ${
                        theme === "dark" ? "text-neutral-400" : "text-neutral-600"
                      }`}
                    >
                      Use these tools to manage system-level configurations. Some
                      actions may require Administrator privileges.
                    </p>
                  </div>
                </div>
              </div>

              <div className="grid grid-cols-1 gap-2">
                <div className="grid grid-cols-2 gap-2">
                  <Button
                    variant="outline"
                    className={`justify-start gap-4 h-16 transition-all duration-300 border-neutral-700/50 ${
                      theme === "dark"
                        ? "bg-neutral-800/40 text-neutral-300 hover:text-blue-400 hover:bg-blue-500/10 hover:border-blue-500/50 shadow-sm hover:shadow-blue-500/10"
                        : "bg-white text-neutral-600 hover:text-blue-600 hover:bg-neutral-50 hover:border-blue-200"
                    }`}
                    onClick={() => {
                      onEditHosts();
                      handleDialogOpenChange(false);
                    }}
                  >
                    <div
                      className={`p-3 rounded-xl ${
                        theme === "dark"
                          ? "bg-blue-500/20 shadow-[0_0_15px_rgba(59,130,246,0.1)]"
                          : "bg-blue-50"
                      }`}
                    >
                      <FileText className="h-6 w-6 text-blue-500" />
                    </div>
                    <div className="text-left flex-1">
                      <div className="text-sm font-black leading-tight">
                        Edit Hosts File
                      </div>
                      <div className="text-[10px] font-bold opacity-60">
                        OS DNS Mapping
                      </div>
                    </div>
                  </Button>

                  <Button
                    variant="outline"
                    className={`justify-start gap-4 h-16 transition-all duration-300 border-neutral-700/50 ${
                      theme === "dark"
                        ? "bg-neutral-800/40 text-neutral-300 hover:text-white hover:bg-neutral-800 hover:border-emerald-500/50 shadow-sm hover:shadow-emerald-500/10"
                        : "bg-white text-neutral-600 hover:text-emerald-600 hover:bg-neutral-50 hover:border-emerald-200"
                    }`}
                    onClick={onGenerateSsl}
                  >
                    <div
                      className={`p-3 rounded-xl ${
                        theme === "dark"
                          ? "bg-emerald-500/20 shadow-[0_0_15px_rgba(16,185,129,0.1)]"
                          : "bg-emerald-50"
                      }`}
                    >
                      <Shield className="h-6 w-6 text-emerald-500" />
                    </div>
                    <div className="text-left flex-1">
                      <div className="text-sm font-black leading-tight">
                        Generate & Trust
                      </div>
                      <div className="text-[10px] font-bold opacity-60">
                        Root CA Setup
                      </div>
                    </div>
                  </Button>
                </div>

                <div className="pt-4 mt-2 border-t border-neutral-800/50">
                  <h4 className="text-[10px] font-bold uppercase tracking-widest opacity-40 px-1 mb-3">
                    Maintenance Tools
                  </h4>
                  <div className="grid grid-cols-2 gap-2">
                    <Button
                      variant="outline"
                      className={`justify-start gap-3 h-12 transition-all duration-300 border-neutral-700/50 ${
                        theme === "dark"
                          ? "bg-neutral-800/40 text-neutral-300 hover:text-orange-400 hover:bg-orange-500/10 hover:border-orange-500/50 shadow-sm"
                          : "bg-white text-neutral-600 hover:text-orange-600 hover:bg-orange-50"
                      }`}
                      onClick={() => onRunMaintenance("register-path")}
                    >
                      <Wrench className="h-4 w-4 text-orange-500" />
                      <div className="text-left">
                        <div className="text-sm font-medium">
                          Clear & Fix PATH
                        </div>
                        <div className="text-[10px] opacity-60">
                          Reset priorities
                        </div>
                      </div>
                    </Button>
                    <Button
                      variant="outline"
                      className={`justify-start gap-3 h-12 transition-all duration-300 border-neutral-700/50 ${
                        theme === "dark"
                          ? "bg-neutral-800/40 text-neutral-300 hover:text-emerald-400 hover:bg-emerald-500/10 hover:border-emerald-500/50 shadow-sm"
                          : "bg-white text-neutral-600 hover:text-emerald-600 hover:bg-emerald-50"
                      }`}
                      onClick={() => onRunMaintenance("fix-php-ssl")}
                    >
                      <Shield className="h-4 w-4 text-emerald-500" />
                      <div className="text-left">
                        <div className="text-sm font-medium">Fix PHP SSL</div>
                        <div className="text-[10px] opacity-60">
                          Update CA Certs
                        </div>
                      </div>
                    </Button>
                  </div>
                </div>
              </div>
            </div>
          ) : (
            /* Database Accounts Tab */
            <div className="grid gap-8">
              {(
                [
                  {
                    key: "mysql",
                    title: "MySQL Database Account",
                    titleColor: "text-blue-500",
                    boxBorder: "border-blue-500/20 bg-blue-500/5",
                    portKey: "mysqlPort",
                    placeholder: "127.0.0.1",
                  },
                  {
                    key: "pgsql",
                    title: "PostgreSQL Account",
                    titleColor: "text-indigo-500",
                    boxBorder: "border-indigo-500/20 bg-indigo-500/5",
                    portKey: "pgsqlPort",
                    placeholder: "127.0.0.1",
                  },
                  {
                    key: "mongodb",
                    title: "MongoDB Account",
                    titleColor: "text-emerald-500",
                    boxBorder: "border-emerald-500/20 bg-emerald-500/5",
                    portKey: "mongodbPort",
                    placeholder: "Optional",
                  },
                ] as const
              ).map((acc) => {
                const creds = draft.dbCredentials[acc.key];
                const portVal = draft.dbSettings[acc.portKey];
                const isVisible = showPasswords[acc.key];
                return (
                  <div key={acc.key} className="space-y-4">
                    <div className="flex items-center justify-between px-1">
                      <h3
                        className={`text-xs font-bold uppercase tracking-widest ${acc.titleColor}`}
                      >
                        {acc.title}
                      </h3>
                      <Button
                        variant="ghost"
                        size="sm"
                        disabled={testingDb !== null}
                        className="h-7 text-[10px] gap-1 hover:bg-emerald-500/10 text-emerald-500"
                        onClick={async () => {
                          const binMap = {
                            mysql: osProfile.mysqlBin,
                            pgsql: osProfile.pgsqlBin,
                            mongodb: osProfile.mongodbBin,
                          } as const;
                          setTestingDb(acc.key);
                          try {
                            await onTestConnection(acc.key, {
                              host: creds.host,
                              port: portVal,
                              user: creds.user,
                              pass: creds.pass,
                              binPath: binMap[acc.key],
                            });
                          } finally {
                            setTestingDb(null);
                          }
                        }}
                      >
                        <RefreshCw
                          className={`h-3 w-3 ${
                            testingDb === acc.key ? "animate-spin" : ""
                          }`}
                        />{" "}
                        {testingDb === acc.key
                          ? "Testing..."
                          : "Test Connection"}
                      </Button>
                    </div>
                    <div
                      className={`grid gap-3 p-4 rounded-xl border ${acc.boxBorder}`}
                    >
                      <div className="grid grid-cols-4 items-center gap-4">
                        <Label className="text-right text-xs">
                          Host & Port
                        </Label>
                        <div className="col-span-3 flex gap-2">
                          <Input
                            value={creds.host}
                            onChange={(e) =>
                              setDraft({
                                ...draft,
                                dbCredentials: {
                                  ...draft.dbCredentials,
                                  [acc.key]: { ...creds, host: e.target.value },
                                },
                              })
                            }
                            className={`flex-1 h-9 text-xs font-mono ${
                              theme === "dark"
                                ? "bg-neutral-800 border-neutral-700"
                                : "bg-white border-neutral-200"
                            }`}
                            placeholder="127.0.0.1"
                          />
                          <Input
                            type="number"
                            value={portVal}
                            onChange={(e) =>
                              setDraft({
                                ...draft,
                                dbSettings: {
                                  ...draft.dbSettings,
                                  [acc.portKey]: Number(e.target.value) || 0,
                                },
                              })
                            }
                            className={`w-24 h-9 text-xs font-mono ${
                              theme === "dark"
                                ? "bg-neutral-800 border-neutral-700"
                                : "bg-white border-neutral-200"
                            }`}
                          />
                        </div>
                      </div>
                      <div className="grid grid-cols-4 items-center gap-4">
                        <Label className="text-right text-xs">Username</Label>
                        <Input
                          value={creds.user}
                          onChange={(e) =>
                            setDraft({
                              ...draft,
                              dbCredentials: {
                                ...draft.dbCredentials,
                                [acc.key]: { ...creds, user: e.target.value },
                              },
                            })
                          }
                          className={`col-span-3 h-9 text-xs font-mono ${
                            theme === "dark"
                              ? "bg-neutral-800 border-neutral-700"
                              : "bg-white border-neutral-200"
                          }`}
                          placeholder={
                            acc.key === "mongodb" ? "Optional" : undefined
                          }
                        />
                      </div>
                      <div className="grid grid-cols-4 items-center gap-4">
                        <Label className="text-right text-xs">Password</Label>
                        <div className="col-span-3 relative">
                          <Input
                            type={isVisible ? "text" : "password"}
                            value={creds.pass}
                            onChange={(e) =>
                              setDraft({
                                ...draft,
                                dbCredentials: {
                                  ...draft.dbCredentials,
                                  [acc.key]: { ...creds, pass: e.target.value },
                                },
                              })
                            }
                            className={`h-9 text-xs font-mono pr-10 ${
                              theme === "dark"
                                ? "bg-neutral-800 border-neutral-700"
                                : "bg-white border-neutral-200"
                            }`}
                            placeholder={
                              acc.key === "mongodb" ? "Optional" : undefined
                            }
                          />
                          <button
                            type="button"
                            onClick={() =>
                              setShowPasswords((prev) => ({
                                ...prev,
                                [acc.key]: !prev[acc.key],
                              }))
                            }
                            className="absolute right-3 top-1/2 -translate-y-1/2 text-neutral-500 hover:text-neutral-300"
                          >
                            {isVisible ? (
                              <EyeOff className="h-3.5 w-3.5" />
                            ) : (
                              <Eye className="h-3.5 w-3.5" />
                            )}
                          </button>
                        </div>
                      </div>
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>

        <DialogFooter className="flex gap-3 mt-4 px-8 pb-8">
          <Button
            variant="outline"
            onClick={() => handleDialogOpenChange(false)}
            className={`flex-1 font-bold transition-all ${
              theme === "dark"
                ? "border-red-500/30 text-red-400 hover:bg-red-500/10 hover:text-red-300"
                : "border-red-200 text-red-500 hover:bg-red-50"
            }`}
          >
            Close Settings
          </Button>
          <Button
            onClick={handleSave}
            disabled={saving}
            className={`flex-[2] font-bold shadow-lg transition-all ${
              theme === "dark"
                ? "bg-blue-600 hover:bg-blue-500 text-white shadow-blue-950/50"
                : "bg-blue-500 hover:bg-blue-600 text-white shadow-blue-100"
            }`}
          >
            {saving ? "Saving..." : "Save Changes"}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
