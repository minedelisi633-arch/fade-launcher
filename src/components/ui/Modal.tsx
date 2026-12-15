import { useEffect, type ReactNode } from "react";
import { IconClose } from "../icons";

export function Modal({
  open,
  title,
  description,
  onClose,
  children,
  footer,
  width = "max-w-lg",
}: {
  open: boolean;
  title: string;
  description?: string;
  onClose: () => void;
  children: ReactNode;
  footer?: ReactNode;
  width?: string;
}) {
  useEffect(() => {
    if (!open) return;

    function onKey(event: KeyboardEvent) {
      if (event.key === "Escape") onClose();
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, onClose]);

  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-scrim p-6 backdrop-blur-sm"
      role="dialog"
      aria-modal="true"
      aria-label={title}
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <div
        className={`modal-enter flex max-h-[88vh] w-full flex-col ${width} rounded-2xl border border-line-8 bg-ink-850 shadow-2xl`}
      >
        <div className="flex shrink-0 items-start justify-between gap-4 border-b border-line-5 px-6 py-4">
          <div>
            <h2 className="text-sm font-semibold text-fg-strong">{title}</h2>
            {description && (
              <p className="mt-1 text-xs text-fg-35">{description}</p>
            )}
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded-md p-1 text-fg-40 transition hover:bg-bg-5 hover:text-fg-strong"
            aria-label="Kapat"
          >
            <IconClose />
          </button>
        </div>

        {/* Uzun formlar kaydirilabilir; alt butonlar her zaman gorunur. */}
        <div className="min-h-0 flex-1 overflow-y-auto px-6 py-5">{children}</div>

        {footer && (
          <div className="flex shrink-0 justify-end gap-2 border-t border-line-5 px-6 py-4">
            {footer}
          </div>
        )}
      </div>
    </div>
  );
}
