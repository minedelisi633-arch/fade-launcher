import type { ReactNode } from "react";

export function PageShell({
  title,
  subtitle,
  actions,
  children,
}: {
  title: string;
  subtitle?: string;
  actions?: ReactNode;
  children: ReactNode;
}) {
  return (
    <div className="page-enter flex h-full flex-col overflow-y-auto px-8 py-7">
      <header className="mb-6 flex flex-wrap items-end justify-between gap-4">
        <div>
          <p className="text-[11px] uppercase tracking-[0.18em] text-fg-25">
            Fade Launcher
          </p>
          <h1 className="mt-1 text-2xl font-semibold text-fg-strong">{title}</h1>
          {subtitle && (
            <p className="mt-1 text-xs text-fg-35">{subtitle}</p>
          )}
        </div>
        {actions}
      </header>
      {children}
    </div>
  );
}
