import { memo, useEffect, useRef, useState } from "react";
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
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import type { CreateProjectInput, FrameworkKind } from "@/types/webdevdock";

const DEFAULT_PORTS: Record<string, string> = {
  Node: "3000",
  React: "5173",
  Astro: "4321",
  Go: "8080",
  Rust: "8000",
};

const isProxyFw = (fw: string) =>
  fw === "Node" ||
  fw === "React" ||
  fw === "Astro" ||
  fw === "Rust" ||
  fw === "Go";

const toPreviewDomain = (raw: string) => {
  const cleaned = raw
    .trim()
    .replace(/\.test$/i, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
  return `${cleaned || "project"}.test`;
};

const toPreviewDbName = (raw: string) => {
  const cleaned = raw.replace(/[^a-zA-Z0-9_]/g, "").toLowerCase();
  if (!cleaned) return "";
  return `db_${cleaned}`.slice(0, 63);
};

interface CreateProjectDialogProps {
  open: boolean;
  theme: "dark" | "light";
  loading: boolean;
  initialDefaults?: {
    framework?: FrameworkKind;
    phpVersion?: string;
    db?: string;
  };
  onSaveDefaults?: (defaults: {
    framework: FrameworkKind;
    phpVersion: string;
    db: string;
  }) => void;
  onOpenChange: (open: boolean) => void;
  onCreate: (input: CreateProjectInput) => Promise<void>;
}

export const CreateProjectDialog = memo(function CreateProjectDialog({
  open,
  theme,
  loading,
  initialDefaults,
  onSaveDefaults,
  onOpenChange,
  onCreate,
}: CreateProjectDialogProps) {
  const [form, setForm] = useState<CreateProjectInput>(() => ({
    name: "",
    framework: initialDefaults?.framework || "PHP",
    phpVersion: initialDefaults?.phpVersion || "83",
    nodePort: DEFAULT_PORTS[initialDefaults?.framework || "PHP"] || "3000",
    db: initialDefaults?.db || "mysql",
  }));

  const wasOpenRef = useRef(false);

  // Initialize form defaults ONLY when transitioning from closed -> open,
  // so background updates never overwrite the user's active dropdown selection.
  useEffect(() => {
    if (open && !wasOpenRef.current && initialDefaults) {
      const fw = initialDefaults.framework || "PHP";
      setForm((prev) => ({
        ...prev,
        framework: fw,
        phpVersion: initialDefaults.phpVersion || prev.phpVersion || "83",
        nodePort: DEFAULT_PORTS[fw] || prev.nodePort || "3000",
        db: initialDefaults.db || prev.db || "mysql",
      }));
    }
    wasOpenRef.current = open;
  }, [open, initialDefaults]);

  const handleOpenChange = (nextOpen: boolean) => {
    if (!nextOpen && onSaveDefaults) {
      onSaveDefaults({
        framework: form.framework,
        phpVersion: form.phpVersion,
        db: form.db,
      });
    }
    onOpenChange(nextOpen);
  };

  const fieldCls =
    theme === "dark"
      ? "bg-neutral-800 border-neutral-700 text-white"
      : "bg-white border-neutral-200 text-neutral-900";

  return (
    <Dialog open={open} onOpenChange={handleOpenChange}>
      <DialogContent
        className={`sm:max-w-[425px] ${
          theme === "dark"
            ? "bg-neutral-900 border-neutral-800 text-white"
            : "bg-white border-neutral-200 text-neutral-900"
        }`}
      >
        <DialogHeader>
          <DialogTitle>Create New Project</DialogTitle>
          <DialogDescription
            className={
              theme === "dark" ? "text-neutral-400" : "text-neutral-500"
            }
          >
            Setup a new local domain with HTTPS, Nginx VHost and PHP.
          </DialogDescription>
        </DialogHeader>
        <div className="grid gap-4 py-4">
          <div className="grid grid-cols-4 items-center gap-4">
            <Label htmlFor="name" className="text-right">
              Name
            </Label>
            <div className="col-span-3 space-y-1">
              <Input
                id="name"
                value={form.name}
                onChange={(e) => setForm({ ...form, name: e.target.value })}
                className={`focus:border-blue-500 ${fieldCls}`}
                placeholder="myproject"
              />
              {form.name.trim() && (
                <p
                  className={`text-[11px] font-mono truncate ${
                    theme === "dark" ? "text-neutral-400" : "text-neutral-500"
                  }`}
                >
                  https://{toPreviewDomain(form.name)}
                </p>
              )}
            </div>
          </div>
          <div className="grid grid-cols-4 items-center gap-4">
            <Label className="text-right">Framework</Label>
            <Select
              value={form.framework}
              onValueChange={(v) =>
                setForm({
                  ...form,
                  framework: v as FrameworkKind,
                  nodePort: DEFAULT_PORTS[v] || form.nodePort,
                })
              }
            >
              <SelectTrigger className={`col-span-3 ${fieldCls}`}>
                <SelectValue placeholder="Framework" />
              </SelectTrigger>
              <SelectContent className={fieldCls}>
                <SelectItem value="PHP">PHP (FastCGI)</SelectItem>
                <SelectItem value="Node">Node.js (Reverse Proxy)</SelectItem>
                <SelectItem value="React">
                  React (Vite, Reverse Proxy)
                </SelectItem>
                <SelectItem value="Astro">Astro (Reverse Proxy)</SelectItem>
                <SelectItem value="Go">Go (Reverse Proxy)</SelectItem>
                <SelectItem value="Rust">Rust (Reverse Proxy)</SelectItem>
                <SelectItem value="Static">Static HTML</SelectItem>
              </SelectContent>
            </Select>
          </div>
          {form.framework === "PHP" && (
            <div className="grid grid-cols-4 items-center gap-4">
              <Label className="text-right">PHP</Label>
              <Select
                value={form.phpVersion}
                onValueChange={(v) => setForm({ ...form, phpVersion: v })}
              >
                <SelectTrigger className={`col-span-3 ${fieldCls}`}>
                  <SelectValue placeholder="Select PHP" />
                </SelectTrigger>
                <SelectContent className={fieldCls}>
                  <SelectItem value="74">PHP 7.4</SelectItem>
                  <SelectItem value="80">PHP 8.0</SelectItem>
                  <SelectItem value="81">PHP 8.1</SelectItem>
                  <SelectItem value="82">PHP 8.2</SelectItem>
                  <SelectItem value="83">PHP 8.3</SelectItem>
                  <SelectItem value="84">PHP 8.4</SelectItem>
                </SelectContent>
              </Select>
            </div>
          )}
          {isProxyFw(form.framework) && (
            <div className="grid grid-cols-4 items-center gap-4">
              <Label htmlFor="port" className="text-right">
                Port
              </Label>
              <Input
                id="port"
                value={form.nodePort}
                onChange={(e) => setForm({ ...form, nodePort: e.target.value })}
                className={`col-span-3 focus:border-blue-500 ${fieldCls}`}
                placeholder="3000"
              />
            </div>
          )}
          <div className="grid grid-cols-4 items-center gap-4">
            <Label className="text-right">DB</Label>
            <div className="col-span-3 space-y-1">
              <Select
                value={form.db}
                onValueChange={(v) => setForm({ ...form, db: v })}
              >
                <SelectTrigger className={fieldCls}>
                  <SelectValue placeholder="Database" />
                </SelectTrigger>
                <SelectContent className={fieldCls}>
                  <SelectItem value="mysql">MySQL</SelectItem>
                  <SelectItem value="pgsql">PostgreSQL</SelectItem>
                  <SelectItem value="mongodb">MongoDB</SelectItem>
                  <SelectItem value="none">None</SelectItem>
                </SelectContent>
              </Select>
              {form.db !== "none" && toPreviewDbName(form.name) && (
                <p
                  className={`text-[11px] font-mono truncate ${
                    theme === "dark" ? "text-neutral-400" : "text-neutral-500"
                  }`}
                >
                  Auto-create DB: {toPreviewDbName(form.name)}
                </p>
              )}
            </div>
          </div>
        </div>
        <DialogFooter className="gap-3 sm:gap-3">
          <Button
            variant="outline"
            onClick={() => onOpenChange(false)}
            className={`flex-1 ${
              theme === "dark"
                ? "bg-transparent border-neutral-700 hover:bg-neutral-800 hover:text-white"
                : ""
            }`}
          >
            Cancel
          </Button>
          <Button
            onClick={() => onCreate(form)}
            disabled={loading}
            className="flex-1 bg-blue-600 hover:bg-blue-500 text-white"
          >
            {loading ? "Creating..." : "Create Project"}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
});
