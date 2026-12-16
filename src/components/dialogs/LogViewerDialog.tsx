import { Activity, FileText, RefreshCw, Shield } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import type { ProjectLogs } from "@/types/webdevdock";

export interface LogViewerState {
  isOpen: boolean;
  type: "nginx_access" | "nginx_error" | "node_logs" | null;
  projectName?: string;
  content: ProjectLogs | string;
}

interface LogViewerDialogProps {
  state: LogViewerState;
  theme: "dark" | "light";
  onClose: () => void;
  onSwitchNginxLog: (type: "nginx_access" | "nginx_error") => void;
  onRefresh: () => void;
}

export function LogViewerDialog({
  state,
  theme,
  onClose,
  onSwitchNginxLog,
  onRefresh,
}: LogViewerDialogProps) {
  return (
    <Dialog open={state.isOpen} onOpenChange={(open) => !open && onClose()}>
      <DialogContent
        className={`sm:max-w-[90vw] w-[90vw] h-[85vh] flex flex-col p-0 gap-0 overflow-hidden ${
          theme === "dark"
            ? "bg-[#0a0a0a] border-neutral-800 text-white"
            : "bg-white border-neutral-200 text-neutral-900"
        }`}
      >
        <DialogHeader
          className={`px-6 py-4 border-b ${
            theme === "dark"
              ? "border-neutral-800/80 bg-neutral-900/50"
              : "border-neutral-200 bg-neutral-50"
          }`}
        >
          <DialogTitle className="flex items-center justify-between w-full font-mono text-sm pr-8">
            <div className="flex items-center gap-2">
              <FileText
                className={`h-4 w-4 ${
                  state.type === "nginx_access"
                    ? "text-blue-500"
                    : "text-red-500"
                }`}
              />
              <span
                className={
                  theme === "dark" ? "text-neutral-200" : "text-neutral-700"
                }
              >
                {state.type === "nginx_access"
                  ? "access.log"
                  : state.type === "nginx_error"
                    ? "error.log"
                    : `${state.projectName || "Process"} Logs`}
              </span>
              <Badge
                variant="outline"
                className={`ml-2 text-[10px] ${
                  theme === "dark"
                    ? "bg-neutral-800 text-neutral-400 border-neutral-700"
                    : "bg-neutral-200 text-neutral-600 border-neutral-300"
                }`}
              >
                Last 100 lines
              </Badge>
            </div>
            <div className="flex gap-1">
              {state.type === "node_logs" ? (
                <div className="flex gap-1 bg-neutral-950 p-1 rounded-md">
                  <span className="text-[10px] text-neutral-500 px-2 flex items-center">
                    Runtime Mode
                  </span>
                </div>
              ) : (
                <>
                  <Button
                    variant="ghost"
                    size="sm"
                    className={`h-7 px-3 text-[10px] font-bold ${
                      state.type === "nginx_error"
                        ? theme === "dark"
                          ? "bg-red-500/20 text-red-400"
                          : "bg-red-100 text-red-600"
                        : theme === "dark"
                          ? "text-neutral-500"
                          : "text-neutral-400"
                    }`}
                    onClick={() => onSwitchNginxLog("nginx_error")}
                  >
                    Error Log
                  </Button>
                  <Button
                    variant="ghost"
                    size="sm"
                    className={`h-7 px-3 text-[10px] font-bold ${
                      state.type === "nginx_access"
                        ? theme === "dark"
                          ? "bg-blue-500/20 text-blue-400"
                          : "bg-blue-100 text-blue-600"
                        : theme === "dark"
                          ? "text-neutral-500"
                          : "text-neutral-400"
                    }`}
                    onClick={() => onSwitchNginxLog("nginx_access")}
                  >
                    Access Log
                  </Button>
                </>
              )}
            </div>
          </DialogTitle>
        </DialogHeader>
        <div
          className={`flex-1 overflow-auto p-6 font-mono text-[11px] leading-relaxed whitespace-pre custom-scrollbar ${
            theme === "dark"
              ? "bg-[#050505] text-emerald-500/90"
              : "bg-neutral-50 text-neutral-800"
          }`}
        >
          {state.type === "node_logs" ? (
            <div className="space-y-6">
              <div>
                <div className="text-blue-400 border-b border-blue-500/20 mb-2 pb-1 flex items-center gap-2">
                  <Activity className="h-3 w-3" /> OUTPUT LOG
                </div>
                {typeof state.content === "object"
                  ? state.content.output || "No output logs."
                  : "No output logs."}
              </div>
              <div>
                <div className="text-red-400 border-b border-red-500/20 mb-2 pb-1 flex items-center gap-2">
                  <Shield className="h-3 w-3" /> ERROR LOG
                </div>
                {typeof state.content === "object"
                  ? state.content.error || "No error logs."
                  : "No error logs."}
              </div>
            </div>
          ) : typeof state.content === "string" ? (
            state.content || "No log data available..."
          ) : (
            "Invalid log format"
          )}
        </div>
        <DialogFooter
          className={`px-6 py-3 border-t flex items-center justify-between ${
            theme === "dark"
              ? "border-neutral-800/80 bg-neutral-900/50"
              : "border-neutral-200 bg-neutral-100"
          }`}
        >
          <Button
            size="sm"
            variant="ghost"
            onClick={onRefresh}
            className={`gap-2 font-bold ${
              theme === "dark"
                ? "text-neutral-400 hover:text-white"
                : "text-neutral-500 hover:text-neutral-900"
            }`}
          >
            <RefreshCw className="h-3 w-3" /> Refresh Logs
          </Button>
          <Button
            size="sm"
            onClick={onClose}
            className="bg-blue-600 hover:bg-blue-500 text-white font-bold"
          >
            Close Viewer
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
