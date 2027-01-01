import type { ReactNode } from "react";

interface EmptyStateProps {
  icon: ReactNode;
  title: string;
  description: string;
  action?: ReactNode;
  className?: string;
}

export function EmptyState({
  icon,
  title,
  description,
  action,
  className = "",
}: EmptyStateProps) {
  return (
    <div
      className={`surface-card flex flex-col items-center gap-2 px-5 py-10 text-center ${className}`.trim()}
    >
      <div className="mb-1 flex h-11 w-11 items-center justify-center rounded-full bg-[var(--bg-subtle)] text-[var(--ink-muted)]">
        {icon}
      </div>
      <p className="text-[14px] font-semibold text-[var(--ink)]">{title}</p>
      <p className="max-w-sm text-[13px] leading-relaxed text-[var(--ink-muted)]">
        {description}
      </p>
      {action && <div className="mt-2">{action}</div>}
    </div>
  );
}
