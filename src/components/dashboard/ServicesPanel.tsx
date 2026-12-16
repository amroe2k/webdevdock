import { memo } from "react";
import {
  Cpu,
  Database,
  FileCode,
  Globe,
  Layers,
  Play,
  Settings,
  Square,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import type { FullSystemStatus } from "@/types/webdevdock";

interface ServicesPanelProps {
  theme: "dark" | "light";
  status: FullSystemStatus;
  onOpenSettings: () => void;
  onTogglePhp: (version: string, cmd: "start" | "stop") => void;
  onToggleDb: (
    service: "mysql" | "pgsql" | "mongodb",
    cmd: "start" | "stop" | "restart"
  ) => void;
  onEditPhpIni: (version: string) => void;
}

export const ServicesPanel = memo(function ServicesPanel({
  theme,
  status,
  onOpenSettings,
  onTogglePhp,
  onToggleDb,
  onEditPhpIni,
}: ServicesPanelProps) {
  const dbCards: Array<{
    id: "mysql" | "pgsql" | "mongodb";
    title: string;
    active: boolean;
    version: string;
    port: number;
    hoverBorder: string;
    iconBg: string;
    icon: typeof Database;
  }> = [
    {
      id: "mysql",
      title: "MySQL Server",
      active: status.services.mysql.active,
      version: status.services.mysql.version,
      port: status.services.mysql.port,
      hoverBorder:
        theme === "dark"
          ? "hover:border-blue-500/50"
          : "hover:border-blue-300",
      iconBg: theme === "dark" ? "bg-blue-500/10" : "bg-blue-100",
      icon: Database,
    },
    {
      id: "pgsql",
      title: "PostgreSQL",
      active: status.services.pgsql.active,
      version: status.services.pgsql.version,
      port: status.services.pgsql.port,
      hoverBorder:
        theme === "dark"
          ? "hover:border-indigo-500/50"
          : "hover:border-indigo-300",
      iconBg: theme === "dark" ? "bg-indigo-500/10" : "bg-indigo-100",
      icon: Cpu,
    },
    {
      id: "mongodb",
      title: "MongoDB",
      active: status.services.mongodb.active,
      version: status.services.mongodb.version,
      port: status.services.mongodb.port,
      hoverBorder:
        theme === "dark"
          ? "hover:border-emerald-500/50"
          : "hover:border-emerald-300",
      iconBg: theme === "dark" ? "bg-emerald-500/10" : "bg-emerald-100",
      icon: Globe,
    },
  ];

  const iconColor = (id: "mysql" | "pgsql" | "mongodb") =>
    id === "mysql"
      ? "text-blue-500"
      : id === "pgsql"
        ? "text-indigo-500"
        : "text-emerald-500";

  return (
    <Card
      className={`shadow-xl relative overflow-hidden transition-colors duration-150 border ${
        theme === "dark"
          ? "bg-neutral-900 border-neutral-800 text-neutral-100"
          : "bg-white border-neutral-200 text-neutral-900"
      }`}
    >
      <div
        className={`absolute top-0 right-0 p-4 pointer-events-none ${
          theme === "dark" ? "opacity-5" : "opacity-[0.12]"
        }`}
      >
        <Layers className="h-24 w-24 text-emerald-500" />
      </div>
      <CardHeader
        className={`py-3 border-b ${
          theme === "dark" ? "border-neutral-800/50" : "border-neutral-100"
        }`}
      >
        <CardTitle
          className={`text-md font-medium flex items-center justify-between gap-2 ${
            theme === "dark" ? "text-neutral-400" : "text-neutral-500"
          }`}
        >
          <div className="flex items-center gap-2">
            <Layers className="h-4 w-4 text-emerald-500" /> Stack & Database
            Services
          </div>
          <Button
            variant="ghost"
            size="icon"
            className={`h-6 w-6 ${
              theme === "dark"
                ? "hover:bg-neutral-800 text-neutral-500"
                : "hover:bg-neutral-100 text-neutral-400"
            }`}
            onClick={onOpenSettings}
            title="Database Connectivity Settings"
          >
            <Settings className="h-3.5 w-3.5" />
          </Button>
        </CardTitle>
      </CardHeader>
      <CardContent className="pt-4 pb-4">
        <div className="grid grid-cols-1 md:grid-cols-3 gap-3 mb-5">
          {dbCards.map((db) => {
            const Icon = db.icon;
            return (
              <div
                key={db.id}
                className={`flex flex-col p-3.5 rounded-2xl border transition-all duration-300 relative group overflow-hidden ${
                  theme === "dark"
                    ? `bg-neutral-800/40 border-neutral-700/50 ${db.hoverBorder}`
                    : `bg-neutral-50 border-neutral-200 ${db.hoverBorder}`
                }`}
              >
                <div className="flex justify-between items-start mb-3">
                  <div className={`p-2 rounded-lg ${db.iconBg}`}>
                    <Icon className={`h-5 w-5 ${iconColor(db.id)}`} />
                  </div>
                  <div className="flex gap-1">
                    <Button
                      variant="ghost"
                      size="icon"
                      className="h-8 w-8 rounded-full hover:bg-emerald-500/10 hover:text-emerald-500 text-neutral-500"
                      onClick={() => onToggleDb(db.id, "start")}
                    >
                      <Play className="h-4 w-4" />
                    </Button>
                    <Button
                      variant="ghost"
                      size="icon"
                      className="h-8 w-8 rounded-full hover:bg-red-500/10 hover:text-red-500 text-neutral-500"
                      onClick={() => onToggleDb(db.id, "stop")}
                    >
                      <Square className="h-4 w-4 fill-current" />
                    </Button>
                  </div>
                </div>
                <div>
                  <h4
                    className={`text-sm font-bold mb-1 ${
                      theme === "dark" ? "text-neutral-200" : "text-neutral-700"
                    }`}
                  >
                    {db.title}
                  </h4>
                  <div className="flex items-center gap-2">
                    <span
                      className={`flex h-2 w-2 rounded-full ${
                        db.active
                          ? "bg-emerald-500 shadow-[0_0_8px_rgba(16,185,129,0.5)]"
                          : "bg-red-500"
                      }`}
                    />
                    <span
                      className={`text-[11px] font-medium ${
                        db.active ? "text-emerald-500" : "text-red-500"
                      }`}
                    >
                      {db.active ? "Running" : "Stopped"}
                    </span>
                  </div>
                </div>
                <div className="mt-3 flex gap-2">
                  <Badge
                    variant="outline"
                    className="text-[10px] font-mono border-neutral-700/50 text-neutral-500"
                  >
                    v{db.version}
                  </Badge>
                  <Badge
                    variant="outline"
                    className="text-[10px] font-mono border-neutral-700/50 text-neutral-500"
                  >
                    :{db.port}
                  </Badge>
                </div>
              </div>
            );
          })}
        </div>

        {/* PHP Versions (FastCGI) */}
        <div className="space-y-2.5 pt-3 border-t border-neutral-800/30">
          <div
            className={`text-xs font-semibold uppercase tracking-wider ${
              theme === "dark" ? "text-neutral-500" : "text-neutral-400"
            }`}
          >
            PHP Versions (FastCGI)
          </div>
          <div className="grid grid-cols-2 md:grid-cols-3 gap-2">
            {status.services.phpVersions.map((php) => (
              <div
                key={php.version}
                className={`flex items-center justify-between p-2 rounded border transition-colors ${
                  php.active
                    ? theme === "dark"
                      ? "bg-emerald-500/10 border-emerald-500/30"
                      : "bg-emerald-50 border-emerald-200"
                    : theme === "dark"
                      ? "bg-neutral-800 border-neutral-700"
                      : "bg-neutral-50 border-neutral-100"
                }`}
              >
                <div className="flex items-center gap-2">
                  <div className="flex flex-col">
                    <div className="flex items-center gap-1.5">
                      <span
                        className={`text-xs font-bold font-mono ${
                          php.active
                            ? theme === "dark"
                              ? "text-white"
                              : "text-neutral-900"
                            : "text-neutral-500"
                        }`}
                      >
                        {php.version}
                      </span>
                      {php.active && (
                        <span className="w-1.5 h-1.5 rounded-full bg-emerald-500 animate-pulse" />
                      )}
                    </div>
                    <div
                      className={`text-[9px] font-mono opacity-50 ${
                        php.active ? "text-emerald-600" : ""
                      }`}
                    >
                      Port: {php.port}
                    </div>
                  </div>
                </div>
                <div className="flex gap-1">
                  {!php.active ? (
                    <Button
                      variant="ghost"
                      size="icon"
                      className="h-7 w-7 hover:bg-emerald-500/10 hover:text-emerald-600 text-neutral-400 transition-all"
                      title="Start PHP"
                      onClick={() => onTogglePhp(php.version, "start")}
                    >
                      <Play className="h-3.5 w-3.5" />
                    </Button>
                  ) : (
                    <>
                      <Button
                        variant="ghost"
                        size="icon"
                        className="h-7 w-7 hover:bg-blue-500/10 hover:text-blue-600 text-neutral-400 transition-all"
                        title="Configure php.ini"
                        onClick={() => onEditPhpIni(php.version)}
                      >
                        <FileCode className="h-3.5 w-3.5" />
                      </Button>
                      <Button
                        variant="ghost"
                        size="icon"
                        className="h-7 w-7 hover:bg-red-500/10 hover:text-red-600 text-neutral-400 transition-all"
                        title="Stop PHP"
                        onClick={() => onTogglePhp(php.version, "stop")}
                      >
                        <Square className="h-3.5 w-3.5 fill-current" />
                      </Button>
                    </>
                  )}
                </div>
              </div>
            ))}
          </div>
        </div>
      </CardContent>
    </Card>
  );
});
