import { motion } from "framer-motion";
import { Moon, Play, RotateCcw, Settings, Square, Sun } from "lucide-react";
import { Button } from "@/components/ui/button";

interface HeaderBarProps {
  nginxRunning: boolean;
  nginxBusy?: boolean;
  theme: "dark" | "light";
  onSetTheme: (theme: "dark" | "light") => void;
  onOpenSettings: () => void;
  onToggleNginx: (cmd: "start" | "restart" | "stop") => void;
}

export function HeaderBar({
  nginxRunning,
  nginxBusy = false,
  theme,
  onSetTheme,
  onOpenSettings,
  onToggleNginx,
}: HeaderBarProps) {
  return (
    <div className="flex flex-col md:flex-row justify-between items-start md:items-center gap-4">
      <div className="space-y-0.5">
        <h1 className="text-3xl font-extrabold tracking-tight bg-gradient-to-r from-blue-400 to-emerald-400 bg-clip-text text-transparent">
          Web Server Manager
        </h1>
        <p className={`text-xs ${theme === "dark" ? "text-neutral-400" : "text-neutral-500"}`}>
          Manage local Nginx projects and environment
        </p>
      </div>

      <div className="flex flex-wrap gap-3 items-center">
        {/* Theme Toggle Pill */}
        <div
          className={`relative flex p-1 rounded-lg border shadow-sm ${
            theme === "dark"
              ? "bg-neutral-900 border-neutral-800"
              : "bg-white border-neutral-200"
          }`}
        >
          <motion.div
            layout
            transition={{ type: "spring", stiffness: 400, damping: 30 }}
            className={`absolute inset-y-1 w-8 rounded-md shadow-sm ${
              theme === "dark"
                ? "bg-neutral-800 left-1"
                : "bg-neutral-100 left-[calc(100%-2.25rem)]"
            }`}
          />

          <Button
            variant="ghost"
            size="sm"
            className={`relative z-10 h-8 w-8 p-0 hover:bg-transparent ${
              theme === "dark"
                ? "text-white"
                : "text-neutral-400 hover:text-neutral-500"
            }`}
            onClick={() => onSetTheme("dark")}
            title="Dark Mode"
          >
            <motion.div
              animate={{
                rotate: theme === "dark" ? 0 : -90,
                scale: theme === "dark" ? 1 : 0.8,
              }}
              transition={{ type: "spring", stiffness: 300, damping: 20 }}
            >
              <Moon className="h-4 w-4" />
            </motion.div>
          </Button>

          <Button
            variant="ghost"
            size="sm"
            className={`relative z-10 h-8 w-8 p-0 hover:bg-transparent ${
              theme === "light"
                ? "text-neutral-900"
                : "text-neutral-500 hover:text-neutral-400"
            }`}
            onClick={() => onSetTheme("light")}
            title="Light Mode"
          >
            <motion.div
              animate={{
                rotate: theme === "light" ? 0 : 90,
                scale: theme === "light" ? 1 : 0.8,
              }}
              transition={{ type: "spring", stiffness: 300, damping: 20 }}
            >
              <Sun className="h-4 w-4" />
            </motion.div>
          </Button>
        </div>

        {/* Settings Gear */}
        <Button
          variant="outline"
          size="sm"
          className={`h-10 w-10 p-0 border shadow-sm ${
            theme === "dark"
              ? "bg-neutral-900 border-neutral-800 text-white"
              : "bg-white border-neutral-200 text-neutral-900"
          }`}
          onClick={onOpenSettings}
          title="System Settings"
        >
          <motion.div whileHover={{ rotate: 180 }} transition={{ duration: 0.5 }}>
            <Settings className="h-5 w-5" />
          </motion.div>
        </Button>

        {/* Nginx Status & Control Pill */}
        <div
          className={`flex gap-4 items-center p-2 rounded-lg border shadow-sm ${
            theme === "dark"
              ? "bg-neutral-900 border-neutral-800"
              : "bg-white border-neutral-200"
          }`}
        >
          <div
            className={`flex items-center gap-2 px-3 border-r ${
              theme === "dark" ? "border-neutral-800" : "border-neutral-200"
            }`}
          >
            <div
              className={`w-3 h-3 rounded-full ${
                nginxRunning
                  ? "bg-emerald-500 shadow-[0_0_8px_rgba(16,185,129,0.5)]"
                  : "bg-red-500"
              }`}
            />
            <span
              className={`font-medium text-sm ${
                theme === "dark" ? "text-white" : "text-neutral-900"
              }`}
            >
              Nginx {nginxRunning ? "Running" : "Stopped"}
            </span>
          </div>
          <div className="flex gap-1">
            <Button
              size="sm"
              variant="ghost"
              disabled={nginxBusy}
              className="h-8 w-8 p-0 hover:bg-emerald-900/30 hover:text-emerald-400 text-neutral-400 disabled:opacity-40"
              title="Start"
              onClick={() => onToggleNginx("start")}
            >
              <Play className="h-4 w-4" />
            </Button>
            <Button
              size="sm"
              variant="ghost"
              disabled={nginxBusy}
              className="h-8 w-8 p-0 hover:bg-blue-900/30 hover:text-blue-400 text-neutral-400 disabled:opacity-40"
              title="Reload / Force Restart"
              onClick={() => onToggleNginx("restart")}
            >
              <RotateCcw className={`h-4 w-4 ${nginxBusy ? "animate-spin" : ""}`} />
            </Button>
            <Button
              size="sm"
              variant="ghost"
              disabled={nginxBusy}
              className="h-8 w-8 p-0 hover:bg-red-900/30 hover:text-red-400 text-neutral-400 disabled:opacity-40"
              title="Stop"
              onClick={() => onToggleNginx("stop")}
            >
              <Square className="h-4 w-4 fill-current" />
            </Button>
          </div>
        </div>
      </div>
    </div>
  );
}
