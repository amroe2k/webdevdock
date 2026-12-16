import { memo } from "react";
import { Activity, Cpu, ExternalLink, Server } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Switch } from "@/components/ui/switch";
import type { FullSystemStatus } from "@/types/webdevdock";

interface MetricsPanelProps {
  theme: "dark" | "light";
  status: FullSystemStatus;
  metricsEnabled: boolean;
  onToggleMetrics: (enabled: boolean) => void;
  onOpenSystemAbout: () => void;
}

export const MetricsPanel = memo(function MetricsPanel({
  theme,
  status,
  metricsEnabled,
  onToggleMetrics,
  onOpenSystemAbout,
}: MetricsPanelProps) {
  const { resources, os } = status;
  const diskMount = resources.disk?.mount
    ? resources.disk.mount.replace(/\\+$/, "")
    : "C:";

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
        <Activity className="h-24 w-24 text-blue-500" />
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
            <Activity className="h-4 w-4 text-blue-500" /> System Metrics &
            Performance
          </div>
          <div className="flex items-center gap-2 z-10">
            <span
              className={`text-[10px] font-mono font-bold uppercase ${
                metricsEnabled ? "text-emerald-500" : "text-neutral-500"
              }`}
            >
              {metricsEnabled ? "ON" : "OFF"}
            </span>
            <Switch
              checked={metricsEnabled}
              onCheckedChange={onToggleMetrics}
              aria-label="Toggle System Metrics"
              className="data-[state=checked]:bg-emerald-500"
            />
          </div>
        </CardTitle>
      </CardHeader>
      <CardContent className="space-y-4 pt-4 pb-4">
        {/* Host Environment Card */}
        <div
          className={`relative p-3.5 rounded-2xl border transition-colors overflow-hidden ${
            theme === "dark"
              ? "bg-neutral-900 border-neutral-800 text-neutral-100"
              : "bg-white border-neutral-200 text-neutral-900"
          }`}
        >
          <div className="flex items-center gap-3.5 relative z-10">
            <div
              className={`p-2.5 rounded-xl ${
                theme === "dark"
                  ? "bg-blue-500/10 text-blue-400"
                  : "bg-blue-50 text-blue-600"
              }`}
            >
              <Server className="h-5 w-5" />
            </div>
            <div className="flex-1 flex flex-col min-w-0">
              <span
                className={`text-[10px] font-bold uppercase tracking-widest ${
                  theme === "dark" ? "text-neutral-500" : "text-neutral-400"
                }`}
              >
                Host Environment
              </span>
              <span
                className={`text-base font-bold font-mono tracking-tight truncate ${
                  theme === "dark" ? "text-white" : "text-neutral-900"
                }`}
              >
                {os.hostname}
              </span>
              <div className="flex items-center gap-1.5 mt-0.5">
                <Cpu
                  className={`h-3 w-3 ${
                    theme === "dark" ? "text-neutral-500" : "text-neutral-400"
                  }`}
                />
                <span
                  className={`text-[10px] truncate opacity-70 font-medium ${
                    theme === "dark" ? "text-neutral-400" : "text-neutral-500"
                  }`}
                >
                  {os.cpuModel}
                </span>
              </div>
            </div>
            <div className="flex items-center gap-2">
              <Button
                variant="ghost"
                size="icon"
                className={`h-8 w-8 rounded-lg transition-all ${
                  theme === "dark"
                    ? "text-neutral-500 hover:bg-neutral-800 hover:text-blue-400"
                    : "text-neutral-400 hover:bg-blue-50 hover:text-blue-600"
                }`}
                onClick={onOpenSystemAbout}
                title="Open System About"
              >
                <ExternalLink className="h-4 w-4" />
              </Button>
            </div>
          </div>

          <div
            className={`absolute -right-8 -bottom-8 w-24 h-24 rounded-full blur-3xl opacity-10 pointer-events-none ${
              theme === "dark" ? "bg-blue-500" : "bg-blue-400"
            }`}
          />
        </div>

        {/* CPU Load */}
        <div className="space-y-2">
          <div className="flex justify-between text-sm">
            <span
              className={`font-medium ${
                theme === "dark" ? "text-neutral-300" : "text-neutral-600"
              }`}
            >
              CPU Load
            </span>
            <span
              className={`font-mono ${
                resources.cpu > 80 ? "text-red-400" : "text-emerald-400"
              }`}
            >
              {resources.cpu || 0}%
            </span>
          </div>
          <div
            className={`h-2 rounded-full overflow-hidden ${
              theme === "dark" ? "bg-neutral-800" : "bg-neutral-100"
            }`}
          >
            <div
              className="h-full bg-gradient-to-r from-blue-500 to-indigo-500 transition-all duration-700 ease-in-out"
              style={{ width: `${Math.min(resources.cpu || 0, 100)}%` }}
            />
          </div>
        </div>

        {/* Memory */}
        <div className="space-y-2">
          <div className="flex justify-between text-sm">
            <span
              className={`font-medium ${
                theme === "dark" ? "text-neutral-300" : "text-neutral-600"
              }`}
            >
              Memory ({resources.ram?.used ?? 0}MB /{" "}
              {resources.ram?.total ?? 0}MB)
            </span>
            <span
              className={`font-mono ${
                resources.ram?.percent > 85
                  ? "text-red-400"
                  : "text-emerald-400"
              }`}
            >
              {resources.ram?.percent || 0}%
            </span>
          </div>
          <div
            className={`h-2 rounded-full overflow-hidden ${
              theme === "dark" ? "bg-neutral-800" : "bg-neutral-100"
            }`}
          >
            <div
              className="h-full bg-gradient-to-r from-purple-500 to-pink-500 transition-all duration-700 ease-in-out"
              style={{ width: `${Math.min(resources.ram?.percent || 0, 100)}%` }}
            />
          </div>
        </div>

        {/* Disk */}
        {resources.disk && (
          <div className="space-y-2">
            <div className="flex justify-between text-sm">
              <span
                className={`font-medium ${
                  theme === "dark" ? "text-neutral-300" : "text-neutral-600"
                }`}
              >
                Disk {diskMount} ({resources.disk.used}GB /{" "}
                {resources.disk.total}GB)
              </span>
              <span
                className={`font-mono ${
                  resources.disk.percent > 90
                    ? "text-red-400"
                    : "text-emerald-400"
                }`}
              >
                {resources.disk.percent}%
              </span>
            </div>
            <div
              className={`h-2 rounded-full overflow-hidden ${
                theme === "dark" ? "bg-neutral-800" : "bg-neutral-100"
              }`}
            >
              <div
                className="h-full bg-gradient-to-r from-orange-400 to-red-500 transition-all duration-700 ease-in-out"
                style={{
                  width: `${Math.min(resources.disk.percent || 0, 100)}%`,
                }}
              />
            </div>
          </div>
        )}

        {/* Bottom 2-Col Uptime & Network */}
        <div className="grid grid-cols-2 gap-3 pt-1">
          <div
            className={`p-3 rounded-xl border transition-colors ${
              theme === "dark"
                ? "bg-neutral-800/40 border-neutral-800/60"
                : "bg-neutral-50 border-neutral-100"
            }`}
          >
            <div
              className={`text-[10px] uppercase tracking-wider mb-1 font-bold ${
                theme === "dark" ? "text-neutral-500" : "text-neutral-400"
              }`}
            >
              System Uptime
            </div>
            <div className="text-sm font-mono text-blue-400 font-bold">
              {resources.uptime}
            </div>
          </div>
          <div
            className={`p-3 rounded-xl border transition-colors ${
              theme === "dark"
                ? "bg-neutral-800/40 border-neutral-800/60"
                : "bg-neutral-50 border-neutral-100"
            }`}
          >
            <div
              className={`text-[10px] uppercase tracking-wider mb-1 font-bold ${
                theme === "dark" ? "text-neutral-500" : "text-neutral-400"
              }`}
            >
              Network Speed
            </div>
            <div className="text-sm font-mono text-emerald-400 font-bold">
              {resources.network.received}
            </div>
          </div>
        </div>
      </CardContent>
    </Card>
  );
});
