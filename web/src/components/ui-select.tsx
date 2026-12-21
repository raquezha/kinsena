import { ChevronDown } from "lucide-react";
import type { SelectHTMLAttributes } from "react";
import { cn } from "@/lib/utils";

export function Select({
  className,
  wrapperClassName,
  children,
  ...props
}: SelectHTMLAttributes<HTMLSelectElement> & { wrapperClassName?: string }) {
  return (
    <div className={cn("relative", wrapperClassName)}>
      <select
        {...props}
        className={cn(
          "h-11 w-full appearance-none rounded-[12px] bg-[var(--bg-subtle)] pr-10 pl-3.5 text-[14px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none",
          className,
        )}
      >
        {children}
      </select>
      <ChevronDown
        className="pointer-events-none absolute top-1/2 right-3.5 h-4 w-4 -translate-y-1/2 text-[var(--ink-muted)]"
        strokeWidth={2}
        aria-hidden="true"
      />
    </div>
  );
}
