import type { ReactNode } from "react";

export function EmptyState({
  icon,
  title,
  description,
  action,
}: {
  icon?: ReactNode;
  title: string;
  description?: string;
  action?: ReactNode;
}) {
  return (
    <div className="flex flex-col items-center justify-center rounded-xl border border-dashed border-line-8 px-6 py-10 text-center">
      {icon && <div className="mb-3 text-fg-25">{icon}</div>}
      <p className="text-sm font-medium text-fg-70">{title}</p>
      {description && (
        <p className="mt-1 max-w-sm text-xs leading-relaxed text-fg-35">
          {description}
        </p>
      )}
      {action && <div className="mt-4">{action}</div>}
    </div>
  );
}
