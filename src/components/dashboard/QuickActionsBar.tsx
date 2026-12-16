import { memo } from "react";
import {
  Database,
  FileText,
  Layers,
  LayoutGrid,
  Loader2,
  Play,
  Square,
} from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import type { FullSystemStatus, OsBinaryPaths, SettingsV2 } from "@/types/webdevdock";

interface QuickActionsBarProps {
  theme: "dark" | "light";
  status: FullSystemStatus;
  settings: SettingsV2 | null;
  osId: string;
  stackBusy: boolean;
  onToggleAll: (command: "start" | "stop") => void;
  onOpenUrl: (url: string) => void;
  onOpenErrorLogs: () => void;
  onOpenApp: (appName: "navicat" | "compass" | "dbeaver") => void;
}

export const QuickActionsBar = memo(function QuickActionsBar({
  theme,
  status,
  settings,
  osId,
  stackBusy,
  onToggleAll,
  onOpenUrl,
  onOpenErrorLogs,
  onOpenApp,
}: QuickActionsBarProps) {
  const anyStackRunning =
    status.nginx || status.services.phpVersions.some((p) => p.active);
  const osProfile: OsBinaryPaths | undefined = settings
    ? osId === "linux"
      ? settings.linux
      : settings.windows
    : undefined;

  const showNavicat = !osProfile || Boolean(osProfile.navicat);
  const showCompass = !osProfile || Boolean(osProfile.compass);
  const showDbeaver = !osProfile || Boolean(osProfile.dbeaver);

  const cardBtnClass = (hoverLight: string) =>
    `h-auto py-3.5 flex flex-col items-center gap-1.5 transition-all hover:-translate-y-0.5 shadow-sm border-dashed hover:border-solid hover:shadow-md ${
      theme === "dark"
        ? "bg-neutral-900 border-neutral-800 text-neutral-400 hover:text-white hover:bg-neutral-800 hover:border-neutral-700"
        : `bg-white border-neutral-200 text-neutral-500 ${hoverLight}`
    }`;

  return (
    <div className="grid grid-cols-1 md:grid-cols-2 gap-5 pt-0">
      {/* Group 1: Apps & Management */}
      <div className="space-y-2.5">
        <h3
          className={`text-[11px] font-bold uppercase tracking-[0.2em] px-1 flex items-center gap-2 ${
            theme === "dark" ? "text-neutral-500" : "text-neutral-400"
          }`}
        >
          <LayoutGrid className="h-3 w-3" /> Apps & Management
        </h3>
        <div className="grid grid-cols-3 gap-3">
          <Button
            variant="outline"
            disabled={stackBusy}
            className={cardBtnClass(
              anyStackRunning
                ? "hover:text-rose-600 hover:bg-rose-50/50 hover:border-rose-200"
                : "hover:text-emerald-600 hover:bg-emerald-50/50 hover:border-emerald-200"
            )}
            onClick={() => onToggleAll(anyStackRunning ? "stop" : "start")}
            title={
              anyStackRunning
                ? "Stop Nginx & all active PHP FastCGI services"
                : "Start Nginx & required PHP FastCGI services"
            }
          >
            {stackBusy ? (
              <Loader2 className="h-5 w-5 animate-spin text-blue-400" />
            ) : anyStackRunning ? (
              <Square
                className={`h-5 w-5 ${
                  theme === "dark" ? "text-rose-400" : "text-rose-500"
                }`}
              />
            ) : (
              <Play
                className={`h-5 w-5 ${
                  theme === "dark" ? "text-emerald-400" : "text-emerald-500"
                }`}
              />
            )}
            <span className="text-[11px] font-bold text-center">
              {stackBusy
                ? anyStackRunning
                  ? "Stopping..."
                  : "Starting..."
                : anyStackRunning
                  ? "Stop All"
                  : "Start All"}
            </span>
          </Button>

          <Button
            variant="outline"
            className={cardBtnClass(
              "hover:text-yellow-600 hover:bg-yellow-50/50 hover:border-yellow-200"
            )}
            onClick={() => {
              if (!status.nginx) {
                toast.error("phpMyAdmin Unavailable", {
                  description:
                    "Nginx is offline. Please start Nginx to access phpMyAdmin.",
                });
                return;
              }
              const isPhp82Active = status.services.phpVersions.find(
                (p) => p.version === "8.2"
              )?.active;
              if (!isPhp82Active) {
                toast.error("PHP 8.2 Required", {
                  description:
                    "phpMyAdmin depends on PHP 8.2. Please start PHP 8.2 before opening phpMyAdmin.",
                });
                return;
              }
              onOpenUrl(settings?.phpmyadminUrl || "https://phpmyadmin.test");
            }}
            title="Open phpMyAdmin"
          >
            <Database
              className={`h-5 w-5 ${
                theme === "dark" ? "text-yellow-400" : "text-yellow-500"
              }`}
            />
            <span className="text-[11px] font-bold text-center">
              phpMyAdmin
            </span>
          </Button>

          <Button
            variant="outline"
            className={cardBtnClass(
              "hover:text-red-600 hover:bg-red-50/50 hover:border-red-200"
            )}
            onClick={onOpenErrorLogs}
            title="View Nginx Error Logs"
          >
            <FileText
              className={`h-5 w-5 ${
                theme === "dark" ? "text-red-400" : "text-red-500"
              }`}
            />
            <span className="text-[11px] font-bold text-center">
              Error Logs
            </span>
          </Button>
        </div>
      </div>

      {/* Group 2: Database Tools */}
      <div className="space-y-2.5">
        <h3
          className={`text-[11px] font-bold uppercase tracking-[0.2em] px-1 flex items-center gap-2 ${
            theme === "dark" ? "text-neutral-500" : "text-neutral-400"
          }`}
        >
          <Layers className="h-3 w-3" /> Database Tools
        </h3>
        <div className="grid grid-cols-3 gap-3">
          {showNavicat && (
            <Button
              variant="outline"
              className={cardBtnClass(
                "hover:text-purple-600 hover:bg-purple-50/50 hover:border-purple-200"
              )}
              onClick={() => onOpenApp("navicat")}
              title="Launch Navicat Premium"
            >
              <Database
                className={`h-5 w-5 ${
                  theme === "dark" ? "text-purple-400" : "text-purple-500"
                }`}
              />
              <span className="text-[11px] font-bold text-center">Navicat</span>
            </Button>
          )}
          {showCompass && (
            <Button
              variant="outline"
              className={cardBtnClass(
                "hover:text-green-600 hover:bg-green-50/50 hover:border-green-200"
              )}
              onClick={() => onOpenApp("compass")}
              title="Launch MongoDB Compass"
            >
              <Database
                className={`h-5 w-5 ${
                  theme === "dark" ? "text-green-400" : "text-green-500"
                }`}
              />
              <span className="text-[11px] font-bold text-center">Compass</span>
            </Button>
          )}
          {showDbeaver && (
            <Button
              variant="outline"
              className={cardBtnClass(
                "hover:text-blue-600 hover:bg-blue-50/50 hover:border-blue-200"
              )}
              onClick={() => onOpenApp("dbeaver")}
              title="Launch DBeaver Community"
            >
              <Database
                className={`h-5 w-5 ${
                  theme === "dark" ? "text-blue-400" : "text-blue-500"
                }`}
              />
              <span className="text-[11px] font-bold text-center">DBeaver</span>
            </Button>
          )}
        </div>
      </div>
    </div>
  );
});
