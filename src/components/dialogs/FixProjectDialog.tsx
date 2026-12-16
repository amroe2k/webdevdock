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
import type { FixProjectInput, FrameworkKind, Project } from "@/types/webdevdock";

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

interface FixProjectDialogProps {
  open: boolean;
  theme: "dark" | "light";
  project: Project | null;
  onOpenChange: (open: boolean) => void;
  onConfirm: (input: FixProjectInput) => Promise<void>;
}

export const FixProjectDialog = memo(function FixProjectDialog({
  open,
  theme,
  project,
  onOpenChange,
  onConfirm,
}: FixProjectDialogProps) {
  const [form, setForm] = useState<FixProjectInput>({
    name: "",
    framework: "PHP",
    phpVersion: "83",
    nodePort: "3000",
    db: "mysql",
  });

  const lastInitRef = useRef<string>("");

  useEffect(() => {
    if (!open) {
      lastInitRef.current = "";
      return;
    }
    const key = project ? project.name : "";
    if (project && key !== lastInitRef.current) {
      lastInitRef.current = key;
      setForm({
        name: project.name,
        framework: project.framework || "PHP",
        phpVersion: project.phpVersion || "83",
        nodePort: project.nodePort || "3000",
        db: project.db || "mysql",
      });
    }
  }, [project, open]);

  const fieldCls =
    theme === "dark"
      ? "bg-neutral-800 border-neutral-700 text-white"
      : "bg-white border-neutral-200 text-neutral-900";

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        className={`sm:max-w-[425px] ${
          theme === "dark"
            ? "bg-neutral-900 border-neutral-800 text-white"
            : "bg-white border-neutral-200 text-neutral-900"
        }`}
      >
        <DialogHeader>
          <DialogTitle>Standardize Project</DialogTitle>
          <DialogDescription
            className={
              theme === "dark" ? "text-neutral-400" : "text-neutral-500"
            }
          >
            Configure SSL and Nginx for{" "}
            <span className="font-bold">{form.name}</span>.
          </DialogDescription>
        </DialogHeader>
        <div className="grid gap-4 py-4">
          <div className="grid grid-cols-4 items-center gap-4">
            <Label className="text-right">Framework</Label>
            <Select
              value={form.framework}
              onValueChange={(v) =>
                setForm({
                  ...form,
                  framework: v as FrameworkKind,
                  nodePort:
                    isProxyFw(v) && !isProxyFw(form.framework)
                      ? DEFAULT_PORTS[v] || form.nodePort
                      : form.nodePort,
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
                  <SelectItem value="none">None (Static/Node)</SelectItem>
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
              <Label htmlFor="port-fix" className="text-right">
                Port
              </Label>
              <Input
                id="port-fix"
                value={form.nodePort}
                onChange={(e) => setForm({ ...form, nodePort: e.target.value })}
                className={`col-span-3 focus:border-blue-500 ${fieldCls}`}
                placeholder="3000"
              />
            </div>
          )}
          <div className="grid grid-cols-4 items-center gap-4">
            <Label className="text-right">DB</Label>
            <Select
              value={form.db}
              onValueChange={(v) => setForm({ ...form, db: v })}
            >
              <SelectTrigger className={`col-span-3 ${fieldCls}`}>
                <SelectValue placeholder="Select DB" />
              </SelectTrigger>
              <SelectContent className={fieldCls}>
                <SelectItem value="none">None</SelectItem>
                <SelectItem value="mysql">MySQL</SelectItem>
                <SelectItem value="pgsql">PostgreSQL</SelectItem>
                <SelectItem value="mongodb">MongoDB</SelectItem>
              </SelectContent>
            </Select>
          </div>
        </div>
        <DialogFooter className="gap-3 sm:gap-3">
          <Button
            variant="outline"
            onClick={() => onOpenChange(false)}
            className={`flex-1 transition-colors ${
              theme === "dark"
                ? "bg-transparent border-neutral-700 hover:bg-neutral-800 text-neutral-400 hover:text-white"
                : "bg-white border-neutral-200 hover:bg-neutral-50 text-neutral-500"
            }`}
          >
            Cancel
          </Button>
          <Button
            onClick={() => onConfirm(form)}
            className="flex-1 bg-blue-600 hover:bg-blue-500 text-white"
          >
            Fix Configuration
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
});
