import { FileCode, FileText, Save } from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";

export interface EditFileState {
  isOpen: boolean;
  type: "vhost" | "hosts" | "php_ini";
  name?: string;
  path: string;
  content: string;
}

interface FileEditorDialogProps {
  state: EditFileState;
  theme: "dark" | "light";
  onChangeContent: (content: string) => void;
  onClose: () => void;
  onSave: () => Promise<void>;
}

export function FileEditorDialog({
  state,
  theme,
  onChangeContent,
  onClose,
  onSave,
}: FileEditorDialogProps) {
  return (
    <Dialog open={state.isOpen} onOpenChange={(open) => !open && onClose()}>
      <DialogContent
        className={`sm:max-w-5xl w-[92vw] h-[80vh] flex flex-col p-0 gap-0 overflow-hidden ${
          theme === "dark"
            ? "bg-neutral-900 border-neutral-800 text-white"
            : "bg-white border-neutral-200 text-neutral-900"
        }`}
      >
        <DialogHeader
          className={`px-6 py-4 border-b z-10 ${
            theme === "dark"
              ? "border-neutral-800 bg-neutral-900"
              : "border-neutral-100 bg-white"
          }`}
        >
          <DialogTitle className="flex items-center gap-2">
            {state.type === "hosts" ? (
              <FileText className="h-5 w-5 text-blue-500" />
            ) : (
              <FileCode className="h-5 w-5 text-purple-500" />
            )}
            Edit{" "}
            {state.type === "hosts"
              ? "Hosts File"
              : state.type === "php_ini"
                ? `PHP ${state.name} Config`
                : `${state.name}.conf`}
          </DialogTitle>
        </DialogHeader>
        <div className="flex-1 p-0 overflow-hidden relative">
          <textarea
            value={state.content}
            onChange={(e) => onChangeContent(e.target.value)}
            className={`w-full h-full font-mono text-sm p-4 resize-none focus:outline-none cursor-text absolute inset-0 transition-colors custom-scrollbar ${
              theme === "dark"
                ? "bg-[#0a0a0a] text-neutral-300"
                : "bg-neutral-50 text-neutral-800"
            }`}
            spellCheck={false}
          />
        </div>
        <DialogFooter
          className={`px-6 py-4 border-t z-10 flex flex-col sm:flex-row justify-between items-center gap-4 ${
            theme === "dark"
              ? "border-neutral-800 bg-neutral-900"
              : "border-neutral-100 bg-white"
          }`}
        >
          <div className="text-xs text-neutral-500 font-mono truncate max-w-xl">
            {state.path}
          </div>
          <div className="flex gap-2">
            <Button
              variant="outline"
              onClick={onClose}
              className={`transition-colors ${
                theme === "dark"
                  ? "bg-transparent border-neutral-700 hover:bg-neutral-800 text-neutral-400 hover:text-white"
                  : "bg-white border-neutral-200 hover:bg-neutral-50 text-neutral-500"
              }`}
            >
              Cancel
            </Button>
            <Button
              onClick={onSave}
              className="bg-blue-600 hover:bg-blue-500 text-white gap-2"
            >
              <Save className="h-4 w-4" /> Save Changes
            </Button>
          </div>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
