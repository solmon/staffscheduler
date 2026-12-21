import { useEffect, useRef, type ReactNode } from "react";
import { X } from "lucide-react";

/**
 * Accessible modal on the native <dialog>: focus is trapped and restored by the browser, Esc
 * closes, and the backdrop is inert.
 */
export function Modal({ open, onClose, title, children, footer, size = "md" }: {
  open: boolean;
  onClose: () => void;
  title: string;
  children: ReactNode;
  footer?: ReactNode;
  size?: "md" | "lg" | "xl";
}) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const d = ref.current;
    if (!d) return;
    if (open && !d.open) d.showModal?.();
    if (!open && d.open) d.close?.();
  }, [open]);
  const width = { md: "max-w-lg", lg: "max-w-3xl", xl: "max-w-6xl" }[size];
  return (
    <dialog
      ref={ref}
      onClose={onClose}
      onCancel={(e) => {
        e.preventDefault();
        onClose();
      }}
      aria-label={title}
      className={`m-auto w-[calc(100%-2rem)] ${width} rounded-3xl border border-border bg-surface p-0 text-foreground shadow-2xl backdrop:bg-black/40 backdrop:backdrop-blur-sm`}
    >
      {open && (
        <div className="flex max-h-[85dvh] flex-col">
          <div className="flex items-center gap-3 border-b border-separator px-6 py-4">
            <h2 className="text-lg font-semibold tracking-tight">{title}</h2>
            <button type="button" onClick={onClose} aria-label="Close" className="ml-auto rounded-full p-1.5 text-muted outline-focus hover:bg-surface-hover">
              <X size={18} aria-hidden />
            </button>
          </div>
          <div className="overflow-auto px-6 py-5">{children}</div>
          {footer && <div className="flex justify-end gap-2 border-t border-separator px-6 py-3">{footer}</div>}
        </div>
      )}
    </dialog>
  );
}
