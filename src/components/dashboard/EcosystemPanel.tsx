import { memo } from "react";
import {
  Activity,
  Database,
  FileCode,
  Layers,
  RefreshCw,
  RotateCcw,
  Shield,
  Wrench,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import type { DevToolsStatus } from "@/types/webdevdock";

interface EcosystemPanelProps {
  theme: "dark" | "light";
  devTools: DevToolsStatus;
  ecoLoading: string | null;
  onFixPath: () => void;
  onOpenEnvVars: () => void;
  onSetupComposer: () => void;
  onSetupNvm: () => void;
}

export const EcosystemPanel = memo(function EcosystemPanel({
  theme,
  devTools,
  ecoLoading,
  onFixPath,
  onOpenEnvVars,
  onSetupComposer,
  onSetupNvm,
}: EcosystemPanelProps) {
  const phpLine = devTools.php.version
    ? devTools.php.version.match(/PHP \d+\.\d+\.\d+ \(cli\)/)?.[0] ||
      devTools.php.version.split("\n")[0]
    : "No PHP detected in PATH";

  const composerLine = devTools.composer.version
    ? `Composer ${devTools.composer.version
        .replace(/Composer version /i, "")
        .split(/[+ ]/)[0]}`
    : "Composer not found";

  return (
    <Card
      className={`shadow-xl border relative overflow-hidden transition-colors duration-150 ${
        theme === "dark"
          ? "bg-neutral-900 border-neutral-800"
          : "bg-white border-neutral-200"
      }`}
    >
      <div
        className={`absolute -top-12 -right-12 p-4 transition-transform duration-1000 group-hover:rotate-12 pointer-events-none ${
          theme === "dark" ? "opacity-[0.03]" : "opacity-[0.08]"
        }`}
      >
        <Wrench className="h-64 w-64 text-blue-500" />
      </div>

      <CardHeader
        className={`py-3 border-b ${
          theme === "dark"
            ? "border-neutral-800/50 bg-neutral-800/20"
            : "border-neutral-100 bg-neutral-50/30"
        }`}
      >
        <div className="flex flex-col sm:flex-row items-center justify-between gap-4">
          <CardTitle
            className={`text-md font-medium flex items-center gap-2 ${
              theme === "dark" ? "text-neutral-400" : "text-neutral-500"
            }`}
          >
            <Wrench className="h-4 w-4 text-blue-500" />
            Development Ecosystem & CLI Tools
          </CardTitle>
          <Button
            variant="outline"
            size="sm"
            className={`h-9 px-4 text-xs font-black gap-2 border-dashed transition-all hover:scale-105 active:scale-95 group z-10 ${
              theme === "dark"
                ? "bg-orange-500/10 border-orange-500/40 text-orange-300 hover:bg-orange-500/20 hover:border-orange-300 hover:text-orange-200 hover:shadow-[0_0_15px_rgba(249,115,22,0.1)]"
                : "bg-orange-50 border-orange-200 text-orange-600 hover:bg-orange-100/50 hover:border-orange-500 hover:text-orange-700 hover:shadow-[0_4px_12px_rgba(249,115,22,0.12)]"
            }`}
            onClick={onFixPath}
            disabled={ecoLoading !== null}
          >
            <Shield
              className={`h-3.5 w-3.5 ${
                ecoLoading === "fixpath"
                  ? "animate-spin"
                  : "group-hover:animate-bounce"
              }`}
            />
            {ecoLoading === "fixpath" ? "Fixing Path..." : "Fix Path Conflicts"}
          </Button>
        </div>
      </CardHeader>

      <CardContent className="pt-5 pb-5 grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-5">
        {/* PHP CLI Section */}
        <div className="flex flex-col justify-between space-y-5">
          <div className="space-y-4">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2.5">
                <div
                  className={`p-2.5 rounded-xl ${
                    theme === "dark"
                      ? "bg-blue-500/20 text-blue-300"
                      : "bg-blue-50 text-blue-600"
                  }`}
                >
                  <FileCode className="h-5 w-5" />
                </div>
                <span
                  className={`font-black text-sm tracking-tight ${
                    theme === "dark" ? "text-neutral-100" : "text-neutral-900"
                  }`}
                >
                  PHP CLI
                </span>
              </div>
              <Badge
                variant={devTools.php.version ? "secondary" : "destructive"}
                className={`text-[10px] font-black px-2 py-0.5 ${
                  devTools.php.version
                    ? "bg-emerald-500/20 text-emerald-400 border-none"
                    : ""
                }`}
              >
                {devTools.php.version ? "ACTIVE" : "MISSING"}
              </Badge>
            </div>

            <div
              className={`group relative p-4 rounded-2xl border transition-all duration-300 ${
                theme === "dark"
                  ? "bg-black/20 border-neutral-800 hover:border-blue-500/30"
                  : "bg-neutral-50/50 border-neutral-100 hover:border-blue-200"
              }`}
            >
              <div className="flex flex-col gap-2">
                <div
                  className={`font-mono text-xs font-bold leading-relaxed ${
                    devTools.php.version ? "text-blue-400" : "text-red-400"
                  }`}
                >
                  {phpLine}
                </div>
                {devTools.php.path && (
                  <div className="flex flex-col gap-1 mt-1 border-t border-neutral-800/80 pt-2">
                    <span
                      className={`text-[9px] uppercase font-bold ${
                        theme === "dark" ? "text-neutral-500" : "opacity-30"
                      }`}
                    >
                      Binary Path
                    </span>
                    <div
                      className={`text-[10px] font-mono truncate select-all transition-colors ${
                        theme === "dark"
                          ? "text-neutral-400 hover:text-blue-300"
                          : "opacity-60 hover:text-blue-400"
                      }`}
                      title={devTools.php.path}
                    >
                      {devTools.php.path}
                    </div>
                  </div>
                )}
              </div>
            </div>
          </div>

          <Button
            variant="outline"
            size="sm"
            className={`w-full h-10 text-xs font-black gap-2 transition-all hover:scale-[1.02] active:scale-[0.98] shadow-md group ${
              theme === "dark"
                ? "bg-blue-500/5 border-blue-500/40 text-blue-300 hover:bg-blue-500/10 hover:border-blue-500 hover:text-blue-200 hover:shadow-[0_0_15px_rgba(59,130,246,0.1)]"
                : "bg-neutral-50 border-neutral-200 text-neutral-600 hover:bg-blue-50 hover:border-blue-500 hover:text-blue-700 hover:shadow-[0_4px_12px_rgba(59,130,246,0.12)]"
            }`}
            onClick={onOpenEnvVars}
            title="Open System Environment Variables with Administrator privileges (edit System PATH)"
          >
            <Layers className="h-3.5 w-3.5 text-blue-500" />
            <span>System Environment Variables</span>
            <Badge
              variant="outline"
              className="ml-auto text-[9px] px-1.5 py-0 h-4 border-amber-500/40 text-amber-400 bg-amber-500/10"
            >
              Admin
            </Badge>
          </Button>
        </div>

        {/* Composer Section */}
        <div className="flex flex-col justify-between space-y-5">
          <div className="space-y-4">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2.5">
                <div
                  className={`p-2.5 rounded-xl ${
                    theme === "dark"
                      ? "bg-yellow-500/20 text-yellow-500"
                      : "bg-yellow-50 text-yellow-600"
                  }`}
                >
                  <Database className="h-5 w-5" />
                </div>
                <span
                  className={`font-black text-sm tracking-tight ${
                    theme === "dark" ? "text-neutral-100" : "text-neutral-900"
                  }`}
                >
                  Composer
                </span>
              </div>
              <Badge
                variant={devTools.composer.version ? "secondary" : "destructive"}
                className={`text-[10px] font-black px-2 py-0.5 ${
                  devTools.composer.version
                    ? "bg-emerald-500/20 text-emerald-400 border-none"
                    : ""
                }`}
              >
                {devTools.composer.version ? "INSTALLED" : "MISSING"}
              </Badge>
            </div>

            <div
              className={`p-4 rounded-2xl border transition-all duration-300 ${
                theme === "dark"
                  ? "bg-black/30 border-neutral-800 hover:border-yellow-500/50"
                  : "bg-neutral-50/50 border-neutral-100 hover:border-yellow-200"
              }`}
            >
              <div className="flex flex-col gap-2">
                <div
                  className={`font-mono text-xs font-bold leading-relaxed ${
                    devTools.composer.version
                      ? "text-yellow-500"
                      : "text-red-400"
                  }`}
                >
                  {composerLine}
                </div>
                {devTools.composer.path && (
                  <div className="flex flex-col gap-1 mt-1 border-t border-neutral-800/80 pt-2">
                    <span
                      className={`text-[9px] uppercase font-bold ${
                        theme === "dark" ? "text-neutral-500" : "opacity-30"
                      }`}
                    >
                      Binary Path
                    </span>
                    <div
                      className={`text-[10px] font-mono truncate select-all transition-colors ${
                        theme === "dark"
                          ? "text-neutral-400 hover:text-yellow-400"
                          : "opacity-60 hover:text-yellow-500"
                      }`}
                      title={devTools.composer.path}
                    >
                      {devTools.composer.path}
                    </div>
                  </div>
                )}
              </div>
            </div>
          </div>

          <Button
            size="sm"
            className={`w-full h-10 text-xs font-black gap-2 transition-all hover:scale-[1.02] active:scale-[0.98] shadow-md group ${
              devTools.composer.version
                ? theme === "dark"
                  ? "bg-yellow-500/5 hover:bg-yellow-500/10 text-yellow-200/80 hover:text-yellow-200 border border-yellow-500/20 hover:border-yellow-500/40 shadow-[0_0_15px_rgba(234,179,8,0.02)] hover:shadow-[0_0_20px_rgba(234,179,8,0.1)]"
                  : "bg-neutral-50 hover:bg-yellow-50 text-neutral-600 hover:text-yellow-700 border border-neutral-200 hover:border-yellow-500 hover:shadow-[0_6px_15px_rgba(234,179,8,0.12)]"
                : "bg-yellow-600 hover:bg-yellow-500 text-white shadow-yellow-900/40 hover:shadow-yellow-500/20"
            }`}
            onClick={onSetupComposer}
            disabled={ecoLoading !== null}
          >
            <RefreshCw
              className={`h-3.5 w-3.5 transition-transform duration-500 group-hover:rotate-180 ${
                ecoLoading === "composer"
                  ? "animate-spin"
                  : !devTools.composer.version && "animate-bounce"
              }`}
            />
            {ecoLoading === "composer"
              ? "Installing..."
              : devTools.composer.version
                ? "Redownload / Update"
                : "Install Composer"}
          </Button>
        </div>

        {/* Node.js Section */}
        <div className="flex flex-col justify-between space-y-5">
          <div className="space-y-4">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2.5">
                <div
                  className={`p-2.5 rounded-xl ${
                    theme === "dark"
                      ? "bg-emerald-500/20 text-emerald-400"
                      : "bg-emerald-50 text-emerald-600"
                  }`}
                >
                  <Activity className="h-5 w-5" />
                </div>
                <span
                  className={`font-black text-sm tracking-tight ${
                    theme === "dark" ? "text-neutral-100" : "text-neutral-900"
                  }`}
                >
                  Node.js
                </span>
              </div>
              <Badge
                variant={devTools.node.version ? "secondary" : "destructive"}
                className={`text-[10px] font-black px-2 py-0.5 ${
                  devTools.node.version
                    ? "bg-emerald-500/20 text-emerald-400 border-none"
                    : ""
                }`}
              >
                {devTools.node.version ? "FOUND" : "NOT FOUND"}
              </Badge>
            </div>

            <div
              className={`p-4 rounded-2xl border transition-all duration-300 ${
                theme === "dark"
                  ? "bg-black/30 border-neutral-800 hover:border-emerald-500/50"
                  : "bg-neutral-50/50 border-neutral-100 hover:border-emerald-200"
              }`}
            >
              <div className="flex flex-col gap-2">
                <div className="flex items-center gap-2">
                  <div
                    className={`w-2 h-2 rounded-full ${
                      devTools.node.version
                        ? "bg-emerald-500 shadow-[0_0_8px_rgba(16,185,129,0.5)]"
                        : "bg-red-500"
                    }`}
                  />
                  <div
                    className={`font-mono text-sm font-black leading-relaxed ${
                      devTools.node.version ? "text-emerald-400" : "text-red-400"
                    }`}
                  >
                    {devTools.node.version || "No Node.js detected"}
                  </div>
                </div>
                <div className="flex flex-col gap-1 mt-1 border-t border-neutral-800/80 pt-2">
                  <span
                    className={`text-[9px] uppercase font-bold ${
                      theme === "dark" ? "text-neutral-500" : "opacity-30"
                    }`}
                  >
                    Management Strategy
                  </span>
                  <div
                    className={`text-[10px] font-bold ${
                      theme === "dark" ? "text-neutral-300" : "text-neutral-500"
                    }`}
                  >
                    {devTools.node.version
                      ? "Managed via NVM Portable"
                      : "Isolated Local Binaries"}
                  </div>
                </div>
              </div>
            </div>
          </div>

          <Button
            size="sm"
            variant="outline"
            className={`w-full h-10 text-xs font-black gap-2 transition-all hover:scale-[1.02] active:scale-[0.98] group ${
              theme === "dark"
                ? "text-emerald-400 bg-emerald-500/5 border-emerald-500/40 hover:border-emerald-500 hover:bg-emerald-500/10 hover:text-emerald-300 hover:shadow-[0_0_20px_rgba(16,185,129,0.1)]"
                : "text-emerald-600 bg-emerald-50 border-emerald-200 hover:border-emerald-500 hover:bg-emerald-100/50 hover:text-emerald-700 hover:shadow-[0_4px_12px_rgba(16,185,129,0.12)]"
            }`}
            onClick={onSetupNvm}
            disabled={ecoLoading !== null}
          >
            <RefreshCw
              className={`h-3.5 w-3.5 transition-transform duration-500 group-hover:rotate-180 ${
                ecoLoading === "nvm" ? "animate-spin" : ""
              }`}
            />
            {ecoLoading === "nvm"
              ? "Installing..."
              : devTools.node.version
                ? "Repair NVM Paths"
                : "Install NVM Portable"}
          </Button>
        </div>

        {/* NPM / Vite Section */}
        <div className="flex flex-col justify-between space-y-5">
          <div className="space-y-4">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2.5">
                <div
                  className={`p-2.5 rounded-xl ${
                    theme === "dark"
                      ? "bg-red-500/20 text-red-400"
                      : "bg-red-50 text-red-600"
                  }`}
                >
                  <RotateCcw className="h-5 w-5" />
                </div>
                <span
                  className={`font-black text-sm tracking-tight ${
                    theme === "dark" ? "text-neutral-100" : "text-neutral-900"
                  }`}
                >
                  NPM / Vite
                </span>
              </div>
              <Badge
                variant={devTools.npm.version ? "secondary" : "destructive"}
                className={`text-[10px] font-black px-2 py-0.5 ${
                  devTools.npm.version
                    ? "bg-emerald-500/20 text-emerald-400 border-none"
                    : ""
                }`}
              >
                {devTools.npm.version ? "READY" : "MISSING"}
              </Badge>
            </div>

            <div
              className={`p-4 rounded-2xl border transition-all duration-300 ${
                theme === "dark"
                  ? "bg-black/30 border-neutral-800 hover:border-red-500/50"
                  : "bg-neutral-50/50 border-neutral-100 hover:border-red-200"
              }`}
            >
              <div className="flex flex-col gap-3">
                <div className="flex items-center justify-between">
                  <span
                    className={`text-[10px] uppercase font-bold ${
                      theme === "dark" ? "text-neutral-500" : "opacity-30"
                    }`}
                  >
                    Package Mgr
                  </span>
                  <span className="text-xs font-mono font-bold text-red-400">
                    v{devTools.npm.version || "---"}
                  </span>
                </div>
                <div className="flex flex-col gap-1 border-t border-neutral-800/80 pt-2">
                  <span
                    className={`text-[9px] uppercase font-bold ${
                      theme === "dark" ? "text-neutral-500" : "opacity-30"
                    }`}
                  >
                    Capabilities
                  </span>
                  <div className="flex flex-wrap gap-1 mt-1">
                    {["Vite", "React", "Next.js", "Tailwind"].map((tech) => (
                      <Badge
                        key={tech}
                        variant="outline"
                        className={`text-[8px] px-1 py-0 h-3.5 ${
                          theme === "dark"
                            ? "border-neutral-700 text-neutral-400"
                            : "border-neutral-200 text-neutral-500"
                        }`}
                      >
                        {tech}
                      </Badge>
                    ))}
                  </div>
                </div>
              </div>
            </div>
          </div>

          <div
            className={`p-3 rounded-xl text-center text-[10px] font-bold border border-dashed transition-all ${
              theme === "dark"
                ? "border-neutral-800 text-neutral-500 hover:border-neutral-600 hover:text-neutral-400"
                : "border-neutral-200 text-neutral-400 hover:border-neutral-300 hover:text-neutral-600"
            }`}
          >
            Full support for modern
            <br />
            web development
          </div>
        </div>
      </CardContent>
    </Card>
  );
});
