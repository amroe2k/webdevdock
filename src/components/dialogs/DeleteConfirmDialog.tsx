import { Loader2, Trash2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";

interface DeleteConfirmDialogProps {
  open: boolean;
  name: string;
  theme: "dark" | "light";
  loading?: boolean;
  onClose: () => void;
  onConfirm: () => Promise<void>;
}

export function DeleteConfirmDialog({
  open,
  name,
  theme,
  loading = false,
  onClose,
  onConfirm,
}: DeleteConfirmDialogProps) {
  return (
    <Dialog open={open} onOpenChange={(v) => !v && !loading && onClose()}>
      <DialogContent
        className={`sm:max-w-[425px] ${
          theme === "dark"
            ? "bg-neutral-900 border-neutral-800 text-white"
            : "bg-white border-neutral-200 text-neutral-900"
        }`}
      >
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2 text-red-500">
            <Trash2 className="h-5 w-5" /> Delete Project
          </DialogTitle>
          <DialogDescription
            className={
              theme === "dark" ? "text-neutral-400" : "text-neutral-500"
            }
          >
            Are you sure you want to delete{" "}
            <span
              className={`font-bold ${
                theme === "dark" ? "text-white" : "text-neutral-900"
              }`}
            >
              {name}
            </span>
            ? This will stop running processes, remove its Nginx vhost, hosts
            entry, and permanently delete the project folder.
          </DialogDescription>
        </DialogHeader>
        <DialogFooter className="gap-3 sm:gap-3">
          <Button
            variant="outline"
            disabled={loading}
            onClick={onClose}
            className={`flex-1 transition-colors ${
              theme === "dark"
                ? "bg-transparent border-neutral-700 hover:bg-neutral-800 text-neutral-400 hover:text-white"
                : "bg-white border-neutral-200 hover:bg-neutral-50 text-neutral-500"
            }`}
          >
            Cancel
          </Button>
          <Button
            variant="destructive"
            disabled={loading}
            onClick={onConfirm}
            className="flex-1 bg-red-600 hover:bg-red-700 text-white gap-2"
          >
            {loading ? (
              <>
                <Loader2 className="h-4 w-4 animate-spin" />
                Deleting...
              </>
            ) : (
              "Delete Project"
            )}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
