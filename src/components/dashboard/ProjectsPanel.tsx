import { memo, useEffect, useMemo, useState } from "react";
import {
  Activity,
  AlertTriangle,
  ChevronLeft,
  ChevronRight,
  Clock,
  Database,
  ExternalLink,
  FileCode,
  FileText,
  FolderOpen,
  GitBranch,
  LayoutGrid,
  List,
  Play,
  Plus,
  RotateCcw,
  Search,
  Server,
  Shield,
  Square,
  Trash2,
  Wrench,
  X,
} from "lucide-react";

const PAGE_SIZE = 8;
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import type { FullSystemStatus, Project } from "@/types/webdevdock";

interface ProjectsPanelProps {
  theme: "dark" | "light";
  projects: Project[];
  status: FullSystemStatus;
  activeWwwDir: string;
  searchQuery: string;
  viewMode: "full" | "compact";
  onSearchChange: (val: string) => void;
  onViewModeChange: (mode: "full" | "compact") => void;
  onPickWwwFolder: () => void;
  onOpenCreate: () => void;
  onOpenUrl: (url: string) => void;
  onOpenFolder: (path: string) => void;
  onEditVhost: (name: string) => void;
  onGenerateSsl: (name: string) => void;
  onDelete: (name: string) => void;
  onFixProject: (project: Project) => void;
  onToggleRuntime: (
    project: Project,
    action: "start" | "stop" | "restart"
  ) => void;
  onShowLogs: (project: Project) => void;
  onEnsureDatabase?: (project: Project) => void;
}

const toSanitizedDbName = (raw: string) => {
  const cleaned = raw.replace(/[^a-zA-Z0-9_]/g, "").toLowerCase();
  return cleaned ? `db_${cleaned}`.slice(0, 63) : "";
};

const isProxyFw = (fw?: string) =>
  fw === "Node" ||
  fw === "React" ||
  fw === "Astro" ||
  fw === "Rust" ||
  fw === "Go";

const runtimeLabel = (p: { framework?: string }) =>
  p.framework === "React"
    ? "React"
    : p.framework === "Astro"
      ? "Astro"
      : p.framework === "Go"
        ? "Go"
        : p.framework === "Rust"
          ? "Rust"
          : "NodeJS";

const subFrameworkBadgeClass = (subFramework: string) => {
  if (subFramework === "Next.js") return "border-zinc-500 text-zinc-400";
  if (subFramework === "React") return "border-sky-500 text-sky-500";
  if (subFramework === "Vue.js") return "border-emerald-500 text-emerald-500";
  if (subFramework === "NestJS") return "border-red-500 text-red-500";
  if (subFramework === "Laravel") return "border-red-600 text-red-600";
  if (subFramework.includes("CodeIgniter"))
    return "border-orange-600 text-orange-600";
  if (subFramework === "WordPress") return "border-blue-600 text-blue-600";
  if (subFramework === "Astro") return "border-purple-500 text-purple-400";
  if (subFramework === "Rust") return "border-orange-500 text-orange-500";
  if (subFramework === "Go") return "border-cyan-500 text-cyan-500";
  return "border-neutral-500 text-neutral-500";
};

const subFrameworkDotClass = (subFramework: string) => {
  if (subFramework === "Next.js") return "bg-zinc-400";
  if (subFramework === "React") return "bg-sky-400";
  if (subFramework === "Vue.js") return "bg-emerald-400";
  if (subFramework === "NestJS") return "bg-red-500";
  if (subFramework === "Laravel") return "bg-red-600";
  if (subFramework.includes("CodeIgniter")) return "bg-orange-600";
  if (subFramework === "WordPress") return "bg-blue-600";
  if (subFramework === "Astro") return "bg-purple-500";
  if (subFramework === "Rust") return "bg-orange-500";
  if (subFramework === "Go") return "bg-cyan-500";
  return "bg-neutral-400";
};

export const ProjectsPanel = memo(function ProjectsPanel({
  theme,
  projects,
  status,
  activeWwwDir,
  searchQuery,
  viewMode,
  onSearchChange,
  onViewModeChange,
  onPickWwwFolder,
  onOpenCreate,
  onOpenUrl,
  onOpenFolder,
  onEditVhost,
  onGenerateSsl,
  onDelete,
  onFixProject,
  onToggleRuntime,
  onShowLogs,
  onEnsureDatabase,
}: ProjectsPanelProps) {
  const [currentPage, setCurrentPage] = useState(1);

  const filteredProjects = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    if (!q) return projects;
    return projects.filter(
      (p) =>
        p.name.toLowerCase().includes(q) || p.url.toLowerCase().includes(q)
    );
  }, [projects, searchQuery]);

  // Reset to page 1 whenever search query changes
  useEffect(() => {
    setCurrentPage(1);
  }, [searchQuery]);

  const totalPages = Math.max(1, Math.ceil(filteredProjects.length / PAGE_SIZE));
  const safePage = Math.min(currentPage, totalPages);

  useEffect(() => {
    if (currentPage > totalPages) {
      setCurrentPage(totalPages);
    }
  }, [currentPage, totalPages]);

  const pageStartIndex = (safePage - 1) * PAGE_SIZE;
  const paginatedProjects = useMemo(
    () => filteredProjects.slice(pageStartIndex, pageStartIndex + PAGE_SIZE),
    [filteredProjects, pageStartIndex]
  );

  const pageNumbers = useMemo(() => {
    const pages: (number | "ellipsis")[] = [];
    if (totalPages <= 7) {
      for (let i = 1; i <= totalPages; i++) pages.push(i);
      return pages;
    }
    pages.push(1);
    if (safePage > 3) pages.push("ellipsis");
    const start = Math.max(2, safePage - 1);
    const end = Math.min(totalPages - 1, safePage + 1);
    for (let i = start; i <= end; i++) pages.push(i);
    if (safePage < totalPages - 2) pages.push("ellipsis");
    pages.push(totalPages);
    return pages;
  }, [totalPages, safePage]);

  const activePhpMap = useMemo(() => {
    const map = new Map<string, boolean>();
    for (const v of status?.services?.phpVersions ?? []) {
      map.set(v.version, v.active);
    }
    return map;
  }, [status?.services?.phpVersions]);

  const isPhpActive = (version: string) => {
    if (!version) return false;
    const digits = version.replace(/\./g, "");
    const normalized =
      digits.length >= 2 ? `${digits[0]}.${digits[1]}` : version;
    return activePhpMap.get(normalized) ?? false;
  };

  return (
    <>
      {/* Projects Header & Create */}
      <div className="flex flex-col md:flex-row justify-between items-center gap-3 pt-0 shrink-0">
        <div className="flex items-center gap-3">
          <div className="h-7 w-1.5 bg-gradient-to-b from-blue-500 to-emerald-500 rounded-full" />
          <h2
            className={`text-xl font-bold ${
              theme === "dark" ? "text-white" : "text-neutral-900"
            }`}
          >
            Projects
          </h2>
          <Badge
            className={`${
              theme === "dark"
                ? "bg-blue-500/10 text-blue-400 border-blue-500/20"
                : "bg-blue-100 text-blue-600 border-blue-200"
            } text-xs px-2.5 py-0.5 border`}
          >
            {projects.length} Total
          </Badge>
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={onPickWwwFolder}
            title={`Active WWW Folder: ${activeWwwDir} (Click to change)`}
            className={`h-7 px-2.5 text-[11px] font-mono gap-1.5 max-w-[230px] ${
              theme === "dark"
                ? "bg-neutral-900 border-neutral-800 text-neutral-400 hover:text-white hover:border-neutral-700"
                : "bg-white border-neutral-200 text-neutral-600 hover:text-neutral-900"
            }`}
          >
            <FolderOpen className="h-3.5 w-3.5 text-amber-500 shrink-0" />
            <span className="truncate">{activeWwwDir || "www"}</span>
          </Button>
        </div>

        <div className="flex flex-1 max-w-xl items-center gap-4">
          <div className="relative flex-1">
            <Search className="absolute left-3 top-1/2 -translate-y-1/2 h-4 w-4 text-neutral-500" />
            <Input
              placeholder="Search projects by name or URL..."
              className={`pl-10 pr-9 h-10 transition-all ${
                theme === "dark"
                  ? "bg-neutral-900 border-neutral-800 text-white focus:ring-emerald-500/20"
                  : "bg-white border-neutral-200 text-neutral-900 focus:ring-emerald-500/10"
              }`}
              value={searchQuery}
              onChange={(e) => onSearchChange(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Escape" && searchQuery) {
                  onSearchChange("");
                }
              }}
            />
            {searchQuery && (
              <button
                type="button"
                onClick={() => onSearchChange("")}
                title="Clear search"
                aria-label="Clear search"
                className={`absolute right-2.5 top-1/2 -translate-y-1/2 rounded-full p-1 transition-colors ${
                  theme === "dark"
                    ? "text-neutral-400 hover:text-white hover:bg-neutral-800"
                    : "text-neutral-400 hover:text-neutral-900 hover:bg-neutral-100"
                }`}
              >
                <X className="h-3.5 w-3.5" />
              </button>
            )}
          </div>

          <div
            className={`flex p-1 rounded-lg border shadow-sm ${
              theme === "dark"
                ? "bg-neutral-900 border-neutral-800"
                : "bg-white border-neutral-200"
            }`}
          >
            <Button
              variant="ghost"
              size="sm"
              className={`h-8 w-8 p-0 ${
                viewMode === "full"
                  ? theme === "dark"
                    ? "bg-neutral-800 text-white"
                    : "bg-neutral-100 text-neutral-900"
                  : "text-neutral-500"
              }`}
              onClick={() => onViewModeChange("full")}
              title="Full View"
            >
              <LayoutGrid className="h-4 w-4" />
            </Button>
            <Button
              variant="ghost"
              size="sm"
              className={`h-8 w-8 p-0 ${
                viewMode === "compact"
                  ? theme === "dark"
                    ? "bg-neutral-800 text-white"
                    : "bg-neutral-100 text-neutral-900"
                  : "text-neutral-500"
              }`}
              onClick={() => onViewModeChange("compact")}
              title="Compact View"
            >
              <List className="h-4 w-4" />
            </Button>
          </div>
        </div>

        <Button
          onClick={onOpenCreate}
          className={`group relative h-10 px-4 rounded-xl font-semibold text-sm tracking-tight inline-flex items-center gap-2.5 overflow-hidden transition-all duration-200 active:scale-[0.98] ${
            theme === "dark"
              ? "bg-gradient-to-r from-emerald-600 via-emerald-500 to-teal-500 text-white border border-emerald-400/30 shadow-[0_6px_20px_-6px_rgba(16,185,129,0.55)] hover:shadow-[0_8px_28px_-4px_rgba(16,185,129,0.7)] hover:brightness-110"
              : "bg-gradient-to-r from-emerald-600 to-teal-600 text-white border border-emerald-500/20 shadow-[0_6px_18px_-6px_rgba(16,185,129,0.45)] hover:shadow-[0_8px_24px_-4px_rgba(16,185,129,0.6)] hover:brightness-105"
          }`}
        >
          <span className="flex h-5 w-5 items-center justify-center rounded-md bg-white/15 ring-1 ring-white/25 transition-transform duration-200 group-hover:rotate-90">
            <Plus className="h-3.5 w-3.5 stroke-[2.75]" />
          </span>
          <span>New Project</span>
        </Button>
      </div>

      {/* Projects Grid (max 8 per page: 4 cols x 2 rows) */}
      <div
        className={`grid gap-4 ${
          viewMode === "full"
            ? "grid-cols-1 md:grid-cols-2 lg:grid-cols-4"
            : "grid-cols-1 md:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4"
        }`}
      >
        {paginatedProjects.length > 0 ? (
          paginatedProjects.map((project) => (
            <Card
              key={project.name}
              className={`transition-colors duration-150 group flex flex-col justify-between border shadow-sm ${
                theme === "dark"
                  ? "bg-neutral-900 border-neutral-800 text-neutral-100 hover:border-neutral-700 hover:shadow-xl hover:shadow-black/50"
                  : "bg-white border-neutral-200 text-neutral-900 hover:border-blue-200 hover:shadow-lg"
              }`}
            >
              {viewMode === "full" ? (
                <>
                  <CardHeader className="p-3.5 pb-1.5">
                    <div className="flex justify-between items-start gap-2">
                      <div className="space-y-0.5 min-w-0 flex-1">
                        <CardTitle
                          className={`text-base font-bold truncate transition-colors ${
                            theme === "dark"
                              ? "group-hover:text-blue-400"
                              : "group-hover:text-blue-600"
                          }`}
                        >
                          {project.name}
                        </CardTitle>
                        <CardDescription className="text-[10px] truncate font-mono opacity-60">
                          {project.url
                            .replace("https://", "")
                            .replace(".test", "")}
                          .test
                        </CardDescription>
                      </div>
                      <div className="flex flex-col items-end gap-1 shrink-0">
                        {project.ssl ? (
                          <div className="flex items-center gap-1 text-[9px] font-bold text-emerald-500 bg-emerald-500/10 px-1.5 py-0.5 rounded-md border border-emerald-500/20">
                            <Shield className="h-2.5 w-2.5" /> HTTPS
                          </div>
                        ) : (
                          <div className="flex items-center gap-1 text-[9px] font-bold text-red-400 bg-red-400/10 px-1.5 py-0.5 rounded-md border border-red-400/20">
                            <Shield className="h-2.5 w-2.5" /> NO SSL
                          </div>
                        )}
                        {isProxyFw(project.framework) && (
                          <Badge
                            variant="outline"
                            title={
                              project.nodeActive
                                ? `Aplikasi berjalan pada port ${project.nodePort}`
                                : `Aplikasi TIDAK terdeteksi pada port ${project.nodePort}. Silakan jalankan aplikasi Anda di terminal.`
                            }
                            className={`text-[9px] px-1 py-0 h-4 flex items-center gap-1 ${
                              project.nodeActive
                                ? "border-green-500/30 text-green-500 bg-green-500/5"
                                : "border-neutral-500/30 text-neutral-500 bg-neutral-500/5"
                            }`}
                          >
                            {project.nodeActive && (
                              <div className="w-1.5 h-1.5 rounded-full bg-green-500 animate-pulse" />
                            )}
                            NODE
                          </Badge>
                        )}
                      </div>
                    </div>
                  </CardHeader>
                  <CardContent className="px-3.5 pb-2 pt-0 space-y-1.5">
                    <div
                      className={`grid grid-cols-2 gap-2 p-2 rounded-xl border ${
                        theme === "dark"
                          ? "bg-neutral-800/30 border-neutral-800"
                          : "bg-neutral-50 border-neutral-100"
                      }`}
                    >
                      <div className="flex flex-col gap-0.5">
                        <span className="text-[9px] uppercase tracking-wider opacity-40 font-bold">
                          Protocol
                        </span>
                        <div className="flex items-center gap-1.5 relative">
                          <Server
                            className={`h-3 w-3 ${
                              isProxyFw(project.framework)
                                ? "text-green-400"
                                : "text-blue-400"
                            }`}
                          />
                          <span
                            className="text-[11px] font-mono font-bold flex items-center gap-1.5"
                            title={
                              project.framework === "PHP"
                                ? project.phpConfigMismatch
                                  ? `MISMATCH: .env says ${project.phpVersion}, Vhost uses ${project.vhostPhpVersion}. Fix Config!`
                                  : isPhpActive(project.phpVersion)
                                    ? `PHP ${project.phpVersion} sedang berjalan (Port 90${project.phpVersion.replace(".", "")})`
                                    : `PHP ${project.phpVersion} MATI. Silakan aktifkan di panel System Services.`
                                : undefined
                            }
                          >
                            {isProxyFw(project.framework)
                              ? `${runtimeLabel(project)} : ${project.nodePort || "---"}`
                              : `PHP ${project.phpVersion || "none"}`}
                            {project.phpConfigMismatch && (
                              <div className="flex items-center gap-2 ml-2 group/warn">
                                <AlertTriangle className="h-4 w-4 text-red-500" />
                                <Button
                                  variant="outline"
                                  size="sm"
                                  className="h-6 px-2 text-[9px] font-black border-red-500/50 text-red-500 bg-red-500/5 hover:bg-red-500 hover:text-white transition-all shadow-sm shadow-red-500/10"
                                  onClick={(e) => {
                                    e.stopPropagation();
                                    onFixProject(project);
                                  }}
                                >
                                  FIX CONFIG
                                </Button>
                              </div>
                            )}
                          </span>
                        </div>
                      </div>
                      <div className="flex flex-col gap-0.5">
                        <span className="text-[9px] uppercase tracking-wider opacity-40 font-bold">
                          Database
                        </span>
                        {project.db &&
                        project.db.toLowerCase() !== "none" &&
                        onEnsureDatabase ? (
                          <button
                            type="button"
                            onClick={() => onEnsureDatabase(project)}
                            title={`Pastikan / buat database '${toSanitizedDbName(
                              project.name
                            )}' di ${project.db.toUpperCase()}`}
                            className="flex items-center gap-1.5 text-left hover:text-yellow-400 transition-colors cursor-pointer"
                          >
                            <Database className="h-3 w-3 text-yellow-500 shrink-0" />
                            <span className="text-[11px] font-mono font-bold truncate">
                              {project.db.toUpperCase()}
                            </span>
                          </button>
                        ) : (
                          <div className="flex items-center gap-1.5">
                            <Database className="h-3 w-3 text-yellow-500" />
                            <span className="text-[11px] font-mono font-bold truncate">
                              {project.db || "None"}
                            </span>
                          </div>
                        )}
                      </div>

                      {isProxyFw(project.framework) && (
                        <div className="col-span-2 flex items-center justify-between mt-1 pt-2 border-t border-neutral-800/30">
                          <div className="flex items-center gap-2">
                            {project.nodeActive ? (
                              <div className="flex items-center gap-1.5">
                                <div className="w-1.5 h-1.5 rounded-full bg-green-500 animate-pulse" />
                                <span className="text-[9px] font-bold text-green-500/80 tracking-tight uppercase">
                                  Running
                                </span>
                              </div>
                            ) : (
                              <div className="flex items-center gap-1.5">
                                <div className="w-1.5 h-1.5 rounded-full bg-neutral-500" />
                                <span className="text-[9px] font-bold text-neutral-500 tracking-tight uppercase">
                                  Stopped
                                </span>
                              </div>
                            )}
                          </div>
                          <div className="flex gap-1">
                            {project.nodeActive ? (
                              <>
                                <Button
                                  variant="ghost"
                                  size="icon"
                                  className="h-7 w-7 text-blue-400 hover:bg-blue-500/10 hover:text-blue-300 transition-colors"
                                  title="Restart Process"
                                  onClick={() =>
                                    onToggleRuntime(project, "restart")
                                  }
                                >
                                  <RotateCcw className="h-3.5 w-3.5" />
                                </Button>
                                <Button
                                  variant="ghost"
                                  size="icon"
                                  className="h-7 w-7 text-red-500/80 hover:bg-red-500/10 hover:text-red-400 transition-colors"
                                  title="Stop Process"
                                  onClick={() =>
                                    onToggleRuntime(project, "stop")
                                  }
                                >
                                  <Square className="h-3.5 w-3.5 fill-current" />
                                </Button>
                              </>
                            ) : (
                              <Button
                                variant="ghost"
                                size="icon"
                                className="h-7 w-7 text-emerald-500 hover:bg-emerald-500/10 hover:text-emerald-400 transition-colors"
                                title="Start Process"
                                onClick={() =>
                                  onToggleRuntime(project, "start")
                                }
                              >
                                <Play className="h-3.5 w-3.5 fill-current" />
                              </Button>
                            )}
                            <Button
                              variant="ghost"
                              size="icon"
                              className="h-7 w-7 text-neutral-400 hover:bg-neutral-800 hover:text-neutral-200 transition-colors"
                              title="View Process Logs"
                              onClick={() => onShowLogs(project)}
                            >
                              <FileText className="h-3.5 w-3.5" />
                            </Button>
                          </div>
                        </div>
                      )}
                    </div>

                    <div
                      className={`grid grid-cols-2 gap-2 px-2 py-1.5 rounded-xl border border-dashed ${
                        theme === "dark"
                          ? "border-neutral-800/50"
                          : "border-neutral-200"
                      }`}
                    >
                      <div className="flex items-center gap-2">
                        <Clock className="h-3 w-3 text-neutral-500" />
                        <div className="flex flex-col">
                          <span className="text-[8px] uppercase opacity-40 font-bold">
                            Created
                          </span>
                          <span className="text-[10px] font-mono">
                            {project.createdAt
                              ? new Date(project.createdAt).toLocaleDateString()
                              : "---"}
                          </span>
                        </div>
                      </div>
                      <div className="flex items-center gap-2">
                        <Activity className="h-3 w-3 text-neutral-500" />
                        <div className="flex flex-col">
                          <span className="text-[8px] uppercase opacity-40 font-bold">
                            Disk Size
                          </span>
                          <span className="text-[10px] font-mono">
                            {project.size || "---"}
                          </span>
                        </div>
                      </div>
                    </div>

                    <div className="flex flex-wrap gap-2 pt-1">
                      {project.subFramework && (
                        <Badge
                          variant="outline"
                          className={`text-[9px] px-2 py-0 h-4.5 flex items-center gap-1.5 border-opacity-40 font-bold ${subFrameworkBadgeClass(
                            project.subFramework
                          )}`}
                        >
                          <div
                            className={`w-1 h-1 rounded-full ${subFrameworkDotClass(
                              project.subFramework
                            )}`}
                          />
                          {project.subFramework}
                        </Badge>
                      )}
                      {project.hasGit ? (
                        <Badge
                          variant="outline"
                          className="text-[9px] px-2 py-0 h-4.5 flex items-center gap-1.5 border-blue-500/30 text-blue-400 bg-blue-500/5"
                        >
                          <GitBranch className="h-3 w-3" />
                          {project.gitBranch || "master"}
                        </Badge>
                      ) : (
                        <Badge
                          variant="outline"
                          className="text-[9px] px-2 py-0 h-4.5 flex items-center gap-1.5 border-red-500/20 text-red-500/70 bg-red-500/5"
                        >
                          <GitBranch className="h-3 w-3 opacity-50" />
                          NO GIT
                        </Badge>
                      )}
                    </div>
                  </CardContent>
                  <CardFooter
                    className={`flex justify-between items-center py-1.5 px-3.5 border-t ${
                      theme === "dark"
                        ? "border-neutral-800 bg-neutral-900/50"
                        : "border-neutral-100 bg-neutral-50/50"
                    }`}
                  >
                    <Button
                      variant="ghost"
                      size="sm"
                      className="h-8 px-2 text-[11px] font-bold hover:bg-blue-500/10 text-blue-400 hover:text-blue-300"
                      onClick={() => onOpenUrl(project.url)}
                      title={
                        isProxyFw(project.framework) && !project.nodeActive
                          ? "Peringatan: Aplikasi Node belum dijalankan. Muncul risiko 502 Bad Gateway."
                          : project.framework === "PHP" &&
                              !isPhpActive(project.phpVersion)
                            ? `Peringatan: Engine PHP ${project.phpVersion} belum aktif. Situs tidak dapat memproses file .php.`
                            : ""
                      }
                    >
                      <ExternalLink className="mr-1.5 h-3 w-3" /> Visit
                    </Button>
                    <div className="flex gap-0.5">
                      <Button
                        variant="ghost"
                        size="icon"
                        className="h-7 w-7 text-neutral-500 hover:text-blue-400 hover:bg-blue-500/10"
                        title="Open Folder"
                        onClick={() => onOpenFolder(project.path)}
                      >
                        <FolderOpen className="h-3.5 w-3.5" />
                      </Button>
                      <Button
                        variant="ghost"
                        size="icon"
                        className="h-7 w-7 text-neutral-500 hover:text-blue-400 hover:bg-blue-500/10"
                        title="Config"
                        onClick={() => onEditVhost(project.name)}
                      >
                        <FileCode className="h-3.5 w-3.5" />
                      </Button>
                      <Button
                        variant="ghost"
                        size="icon"
                        className="h-7 w-7 text-neutral-500 hover:text-emerald-400 hover:bg-emerald-500/10"
                        title="SSL"
                        onClick={() => onGenerateSsl(project.name)}
                      >
                        <Shield className="h-3.5 w-3.5" />
                      </Button>
                      <Button
                        variant="ghost"
                        size="icon"
                        className="h-7 w-7 text-neutral-500 hover:text-red-400 hover:bg-red-500/10"
                        title="Delete"
                        onClick={() => onDelete(project.name)}
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </Button>
                    </div>
                  </CardFooter>
                </>
              ) : (
                /* Compact View (Screenshot 3) */
                <div className="p-4 flex flex-col gap-3">
                  <div className="flex justify-between items-center">
                    <div className="flex items-center gap-3 min-w-0">
                      <div
                        className={`w-2 h-2 rounded-full shrink-0 ${
                          project.ssl ? "bg-emerald-500" : "bg-neutral-400"
                        }`}
                      />
                      <span
                        className={`font-bold tracking-tight truncate ${
                          theme === "dark" ? "text-white" : "text-neutral-900"
                        }`}
                      >
                        {project.name}
                      </span>
                    </div>
                    <div className="flex gap-1 opacity-0 group-hover:opacity-100 transition-opacity shrink-0">
                      <Button
                        variant="ghost"
                        size="icon"
                        className={`h-7 w-7 ${
                          theme === "dark"
                            ? "text-neutral-400 hover:text-white hover:bg-neutral-800"
                            : "text-neutral-500 hover:text-blue-600 hover:bg-blue-50"
                        }`}
                        title={
                          isProxyFw(project.framework) && !project.nodeActive
                            ? "Peringatan: Port Node tidak aktif (Bad Gateway 502)"
                            : project.framework === "PHP" &&
                                !isPhpActive(project.phpVersion)
                              ? `Peringatan: Engine PHP ${project.phpVersion} belum aktif.`
                              : "Open Site"
                        }
                        onClick={() => onOpenUrl(project.url)}
                      >
                        <ExternalLink className="h-3.5 w-3.5" />
                      </Button>
                      <Button
                        variant="ghost"
                        size="icon"
                        className={`h-7 w-7 transition-colors ${
                          theme === "dark"
                            ? "text-neutral-400 hover:text-red-400 hover:bg-neutral-800"
                            : "text-neutral-500 hover:text-red-600 hover:bg-red-50"
                        }`}
                        onClick={() => onDelete(project.name)}
                        title="Delete Project"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </Button>
                    </div>
                  </div>
                  <div className="flex items-center justify-between gap-2 mt-1">
                    <div className="flex items-center gap-1.5 min-w-0 flex-wrap">
                      {project.ssl ? (
                        <Badge
                          variant="secondary"
                          title={
                            isProxyFw(project.framework)
                              ? project.nodeActive
                                ? `Aplikasi berjalan pada port ${project.nodePort}`
                                : `Aplikasi TIDAK terdeteksi pada port ${project.nodePort}`
                              : isPhpActive(project.phpVersion)
                                ? `PHP ${project.phpVersion} sedang berjalan (Port 90${project.phpVersion.replace(".", "")})`
                                : `PHP ${project.phpVersion} MATI. Silakan aktifkan di panel System Services.`
                          }
                          className={`text-[11px] px-2 py-0.5 font-bold font-mono ${
                            isProxyFw(project.framework)
                              ? "bg-green-500/10 text-green-500 border-green-500/20"
                              : theme === "dark"
                                ? "bg-blue-500/10 text-blue-400 border-blue-500/20"
                                : "bg-blue-50 text-blue-600 border-blue-100"
                          }`}
                        >
                          {isProxyFw(project.framework) ? (
                            <div className="flex items-center gap-1.5">
                              {project.nodeActive ? (
                                <div className="w-1.5 h-1.5 rounded-full bg-green-500 animate-pulse" />
                              ) : (
                                <div className="w-1.5 h-1.5 rounded-full bg-neutral-400" />
                              )}
                              <span>
                                {runtimeLabel(project).toUpperCase()} :{" "}
                                {project.nodePort || "---"}
                              </span>
                            </div>
                          ) : (
                            `PHP ${project.phpVersion || "none"}`
                          )}
                        </Badge>
                      ) : (
                        <Button
                          variant="outline"
                          size="sm"
                          className={`h-6 text-[10px] border-red-500/30 hover:bg-red-500/20 ${
                            theme === "dark"
                              ? "bg-red-500/20 text-red-400 hover:text-red-300"
                              : "bg-red-500/10 text-red-500 hover:text-red-700"
                          }`}
                          onClick={(e) => {
                            e.stopPropagation();
                            onFixProject(project);
                          }}
                        >
                          <Wrench className="h-3 w-3 mr-1" /> FIX SSL/CONFIG
                        </Button>
                      )}
                      {project.subFramework && (
                        <Badge
                          variant="outline"
                          className={`text-[9px] px-1.5 py-0 border-opacity-40 font-bold ${subFrameworkBadgeClass(
                            project.subFramework
                          )}`}
                        >
                          {project.subFramework.toUpperCase()}
                        </Badge>
                      )}
                    </div>
                    {project.db && project.db.toLowerCase() !== "none" && (
                      <Badge
                        variant="outline"
                        onClick={
                          onEnsureDatabase
                            ? () => onEnsureDatabase(project)
                            : undefined
                        }
                        title={
                          onEnsureDatabase
                            ? `Pastikan / buat database '${toSanitizedDbName(
                                project.name
                              )}' di ${project.db.toUpperCase()}`
                            : undefined
                        }
                        className={`text-[9px] px-1.5 py-0 font-bold flex items-center gap-1 shrink-0 ${
                          onEnsureDatabase
                            ? "cursor-pointer hover:border-yellow-400/60"
                            : ""
                        } ${
                          theme === "dark"
                            ? "bg-yellow-500/10 text-yellow-500 border-yellow-500/20"
                            : "bg-yellow-50 text-yellow-700 border-yellow-100"
                        }`}
                      >
                        <Database className="h-2.5 w-2.5" />
                        {project.db.toUpperCase()}
                      </Badge>
                    )}
                  </div>
                  <div
                    className={`mt-2 pt-2 border-t flex items-center justify-between ${
                      theme === "dark"
                        ? "border-neutral-800/50"
                        : "border-neutral-100"
                    }`}
                  >
                    <div className="flex items-center gap-1.5 min-w-0">
                      {isProxyFw(project.framework) ? (
                        <div className="flex items-center gap-2">
                          {project.hasGit ? (
                            <Badge
                              variant="outline"
                              className="text-[8px] px-1 py-0 h-4 border-blue-500/30 text-blue-400 bg-blue-500/5 font-bold flex items-center gap-0.5"
                            >
                              <GitBranch className="h-2 w-2" />
                              {(project.gitBranch || "master").toUpperCase()}
                            </Badge>
                          ) : (
                            <Badge
                              variant="outline"
                              className="text-[8px] px-1 py-0 h-4 border-red-500/20 text-red-500/60 bg-red-500/5 font-bold flex items-center gap-0.5"
                            >
                              <GitBranch className="h-2 w-2 opacity-40" />
                              NO GIT
                            </Badge>
                          )}
                          {project.nodeActive ? (
                            <>
                              <div className="w-1.5 h-1.5 rounded-full bg-green-500 animate-pulse" />
                              <span className="text-[9px] font-extrabold text-green-500 uppercase tracking-tighter">
                                Running
                              </span>
                            </>
                          ) : (
                            <>
                              <div className="w-1.5 h-1.5 rounded-full bg-neutral-500" />
                              <span className="text-[9px] font-extrabold text-neutral-500 uppercase tracking-tighter">
                                Stopped
                              </span>
                            </>
                          )}
                        </div>
                      ) : project.framework === "PHP" ? (
                        <div className="flex items-center gap-2">
                          {project.hasGit ? (
                            <Badge
                              variant="outline"
                              className="text-[8px] px-1 py-0 h-4 border-blue-500/30 text-blue-400 bg-blue-500/5 font-bold flex items-center gap-0.5"
                            >
                              <GitBranch className="h-2 w-2" />
                              {(project.gitBranch || "master").toUpperCase()}
                            </Badge>
                          ) : (
                            <Badge
                              variant="outline"
                              className="text-[8px] px-1 py-0 h-4 border-red-500/20 text-red-500/60 bg-red-500/5 font-bold flex items-center gap-0.5"
                            >
                              <GitBranch className="h-2 w-2 opacity-40" />
                              NO GIT
                            </Badge>
                          )}
                          {isPhpActive(project.phpVersion) ? (
                            <>
                              <div className="w-1.5 h-1.5 rounded-full bg-blue-500 animate-pulse" />
                              <span
                                className="text-[9px] font-extrabold text-blue-500 uppercase tracking-tighter flex items-center gap-1"
                                title={
                                  project.phpConfigMismatch
                                    ? `MISMATCH: .env says ${project.phpVersion}, Vhost uses ${project.vhostPhpVersion}. Fix Config!`
                                    : undefined
                                }
                              >
                                PHP {project.phpVersion} Active
                                {project.phpConfigMismatch && (
                                  <Button
                                    variant="outline"
                                    className="h-5 px-1.5 text-[8px] border-red-500/40 text-red-500 font-black hover:bg-red-500 hover:text-white bg-red-500/5 ml-1"
                                    onClick={(e) => {
                                      e.stopPropagation();
                                      onFixProject(project);
                                    }}
                                  >
                                    FIX
                                  </Button>
                                )}
                              </span>
                            </>
                          ) : (
                            <>
                              <div className="w-1.5 h-1.5 rounded-full bg-red-400" />
                              <span
                                className="text-[9px] font-extrabold text-red-400 uppercase tracking-tighter flex items-center gap-1"
                                title={
                                  project.phpConfigMismatch
                                    ? `MISMATCH: .env says ${project.phpVersion}, Vhost uses ${project.vhostPhpVersion}. Fix Config!`
                                    : undefined
                                }
                              >
                                PHP {project.phpVersion} Off
                                {project.phpConfigMismatch && (
                                  <Button
                                    variant="outline"
                                    className="h-5 px-1.5 text-[8px] border-red-500/40 text-red-500 font-black hover:bg-red-500 hover:text-white bg-red-500/5 ml-1"
                                    onClick={(e) => {
                                      e.stopPropagation();
                                      onFixProject(project);
                                    }}
                                  >
                                    FIX
                                  </Button>
                                )}
                              </span>
                            </>
                          )}
                        </div>
                      ) : (
                        <div className="flex items-center gap-2">
                          {project.hasGit ? (
                            <Badge
                              variant="outline"
                              className="text-[8px] px-1 py-0 h-4 border-blue-500/30 text-blue-400 bg-blue-500/5 font-bold flex items-center gap-0.5"
                            >
                              <GitBranch className="h-2 w-2" />
                              {(project.gitBranch || "master").toUpperCase()}
                            </Badge>
                          ) : (
                            <Badge
                              variant="outline"
                              className="text-[8px] px-1 py-0 h-4 border-red-500/20 text-red-500/60 bg-red-500/5 font-bold flex items-center gap-0.5"
                            >
                              <GitBranch className="h-2 w-2 opacity-40" />
                              NO GIT
                            </Badge>
                          )}
                          <div className="w-1.5 h-1.5 rounded-full bg-sky-500" />
                          <span className="text-[9px] font-extrabold text-sky-500 uppercase tracking-tighter">
                            Static Direct
                          </span>
                        </div>
                      )}
                    </div>

                    <div className="flex gap-0.5 shrink-0">
                      {isProxyFw(project.framework) && (
                        <>
                          {project.nodeActive ? (
                            <>
                              <Button
                                variant="ghost"
                                size="icon"
                                className="h-6 w-6 text-blue-400 hover:bg-blue-500/10"
                                title="Restart"
                                onClick={() =>
                                  onToggleRuntime(project, "restart")
                                }
                              >
                                <RotateCcw className="h-3 w-3" />
                              </Button>
                              <Button
                                variant="ghost"
                                size="icon"
                                className="h-6 w-6 text-red-500 hover:bg-red-500/10"
                                title="Stop"
                                onClick={() => onToggleRuntime(project, "stop")}
                              >
                                <Square className="h-2.5 w-2.5 fill-current" />
                              </Button>
                            </>
                          ) : (
                            <Button
                              variant="ghost"
                              size="icon"
                              className="h-6 w-6 text-emerald-500 hover:bg-emerald-500/10"
                              title="Start"
                              onClick={() => onToggleRuntime(project, "start")}
                            >
                              <Play className="h-3 w-3 fill-current" />
                            </Button>
                          )}
                          <Button
                            variant="ghost"
                            size="icon"
                            className="h-6 w-6 text-neutral-400 hover:bg-neutral-800"
                            title="Logs"
                            onClick={() => onShowLogs(project)}
                          >
                            <FileText className="h-3 w-3" />
                          </Button>
                        </>
                      )}
                      {project.framework === "PHP" && (
                        <div className="flex items-center gap-1.5 px-1.5">
                          <span className="text-[10px] font-mono opacity-40 font-bold">
                            PORT: 90{project.phpVersion.replace(/\./g, "")}
                          </span>
                        </div>
                      )}
                      {project.framework === "Static" && (
                        <div className="flex items-center gap-1.5 px-1.5">
                          <span className="text-[10px] font-mono opacity-40 font-bold">
                            NGINX
                          </span>
                        </div>
                      )}
                    </div>
                  </div>
                </div>
              )}
            </Card>
          ))
        ) : (
          <div
            className={`col-span-full py-20 text-center rounded-2xl border-2 border-dashed ${
              theme === "dark"
                ? "border-neutral-800 text-neutral-500"
                : "border-neutral-200 text-neutral-400"
            }`}
          >
            <Search className="h-10 w-10 mx-auto mb-4 opacity-20" />
            <p className="text-lg">No projects found matching your search.</p>
            <Button variant="link" onClick={() => onSearchChange("")}>
              Clear search
            </Button>
          </div>
        )}
      </div>

      {/* Pagination Bar (8 projects per page) */}
      {filteredProjects.length > 0 && (
        <div
          className={`flex flex-col sm:flex-row items-center justify-between gap-3 pt-4 border-t ${
            theme === "dark" ? "border-neutral-800/80" : "border-neutral-200"
          }`}
        >
          <div
            className={`text-xs font-mono ${
              theme === "dark" ? "text-neutral-400" : "text-neutral-500"
            }`}
          >
            Showing{" "}
            <span
              className={`font-bold ${
                theme === "dark" ? "text-white" : "text-neutral-900"
              }`}
            >
              {pageStartIndex + 1}–
              {Math.min(pageStartIndex + PAGE_SIZE, filteredProjects.length)}
            </span>{" "}
            of{" "}
            <span
              className={`font-bold ${
                theme === "dark" ? "text-white" : "text-neutral-900"
              }`}
            >
              {filteredProjects.length}
            </span>{" "}
            projects
            {totalPages > 1 && (
              <span className="ml-2 opacity-60">
                (Page {safePage} / {totalPages})
              </span>
            )}
          </div>

          {totalPages > 1 && (
            <div className="flex items-center gap-1.5">
              <Button
                type="button"
                variant="outline"
                size="sm"
                disabled={safePage <= 1}
                onClick={() => setCurrentPage((p) => Math.max(1, p - 1))}
                className={`h-8 px-2.5 text-xs gap-1 ${
                  theme === "dark"
                    ? "bg-neutral-900 border-neutral-800 text-neutral-300 hover:bg-neutral-800 hover:text-white disabled:opacity-40"
                    : "bg-white border-neutral-200 text-neutral-700 hover:bg-neutral-100 disabled:opacity-40"
                }`}
              >
                <ChevronLeft className="h-3.5 w-3.5" />
                Prev
              </Button>

              {pageNumbers.map((item, idx) =>
                item === "ellipsis" ? (
                  <span
                    key={`ellipsis-${idx}`}
                    className="px-2 text-xs text-neutral-500 select-none"
                  >
                    ...
                  </span>
                ) : (
                  <Button
                    key={item}
                    type="button"
                    variant={item === safePage ? "default" : "outline"}
                    size="sm"
                    onClick={() => setCurrentPage(item)}
                    className={`h-8 min-w-8 px-2.5 text-xs font-mono font-bold ${
                      item === safePage
                        ? "bg-blue-600 hover:bg-blue-500 text-white border-blue-500"
                        : theme === "dark"
                          ? "bg-neutral-900 border-neutral-800 text-neutral-400 hover:bg-neutral-800 hover:text-white"
                          : "bg-white border-neutral-200 text-neutral-600 hover:bg-neutral-100"
                    }`}
                  >
                    {item}
                  </Button>
                )
              )}

              <Button
                type="button"
                variant="outline"
                size="sm"
                disabled={safePage >= totalPages}
                onClick={() =>
                  setCurrentPage((p) => Math.min(totalPages, p + 1))
                }
                className={`h-8 px-2.5 text-xs gap-1 ${
                  theme === "dark"
                    ? "bg-neutral-900 border-neutral-800 text-neutral-300 hover:bg-neutral-800 hover:text-white disabled:opacity-40"
                    : "bg-white border-neutral-200 text-neutral-700 hover:bg-neutral-100 disabled:opacity-40"
                }`}
              >
                Next
                <ChevronRight className="h-3.5 w-3.5" />
              </Button>
            </div>
          )}
        </div>
      )}
    </>
  );
});
