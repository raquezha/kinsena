"use client";

import { ArrowUpRight, Download, RefreshCw } from "lucide-react";
import { useState } from "react";
import { cn } from "@/lib/utils";
import type { UpdateRelease } from "@/lib/use-updates";

interface UpdateIndicatorProps {
  checking: boolean;
  webChanged: boolean | null | undefined;
  release: UpdateRelease | null | undefined;
  releaseUrl: string | null;
  checkedAt: string;
  onCheck: (force?: boolean) => Promise<void>;
  className?: string;
}

export function UpdateIndicator({
  checking,
  webChanged,
  release,
  releaseUrl,
  checkedAt,
  onCheck,
  className,
}: UpdateIndicatorProps) {
  const [open, setOpen] = useState(false);
  const hasServerUpdate = Boolean(release && release.order > 0);
  const hasWebUpdate = webChanged === true;

  if (!hasServerUpdate && !hasWebUpdate) {
    return null;
  }

  return (
    <div className={cn("relative", className)}>
      <button
        type="button"
        aria-label="Update available"
        title="Update available"
        aria-expanded={open}
        aria-haspopup="dialog"
        onClick={() => setOpen((v) => !v)}
        className="relative grid h-9 w-9 place-items-center rounded-full border border-[var(--line-strong)] bg-[var(--bg-surface)] text-[var(--ink)] transition-colors hover:bg-[var(--bg-subtle)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)]"
      >
        <svg
          viewBox="0 0 36 36"
          aria-hidden="true"
          className="pointer-events-none absolute inset-0 h-full w-full -rotate-90"
        >
          <circle
            cx="18"
            cy="18"
            r="16.5"
            fill="none"
            stroke="var(--accent)"
            strokeWidth="2"
            strokeLinecap="round"
            strokeDasharray="104"
            strokeDashoffset="26"
          />
        </svg>
        <Download className="h-4 w-4 text-[var(--accent)]" strokeWidth={2} />
      </button>

      {open && (
        <>
          <div
            aria-hidden="true"
            className="fixed inset-0 z-20"
            onClick={() => setOpen(false)}
          />
          <div
            role="dialog"
            aria-label="Update details"
            className="surface-popover fixed inset-x-4 top-[calc(4rem+var(--safe-top))] z-30 overflow-hidden rounded-[12px] p-3.5 sm:absolute sm:inset-x-auto sm:top-full sm:right-0 sm:mt-2 sm:w-72"
          >
            <div className="flex items-start justify-between gap-3">
              <div>
                <p className="text-[13.5px] font-semibold text-[var(--ink)]">
                  Update available
                </p>
                <p className="mt-0.5 text-[12px] text-[var(--ink-muted)]">
                  {hasWebUpdate && hasServerUpdate && release
                    ? `Web update ready. Server ${release.tag} released.`
                    : hasWebUpdate
                      ? "A new web build is ready to reload."
                      : release
                        ? `Server ${release.tag} is available (running v${release.installed}).`
                        : "A newer version is available."}
                </p>
              </div>
              <button
                type="button"
                disabled={checking}
                aria-label="Check again"
                title="Check again"
                onClick={() => void onCheck(true)}
                className="grid h-7 w-7 shrink-0 place-items-center rounded-[8px] text-[var(--ink-muted)] transition-colors hover:bg-[var(--bg-subtle)] hover:text-[var(--ink)] disabled:opacity-50"
              >
                <RefreshCw
                  className={cn("h-3.5 w-3.5", checking && "animate-spin")}
                  strokeWidth={2}
                />
              </button>
            </div>

            <div className="mt-3 flex flex-col gap-2">
              {hasWebUpdate && (
                <button
                  type="button"
                  onClick={() => {
                    if (window.confirm("Reload Kinsena? Unsaved edits will be lost.")) {
                      window.location.reload();
                    }
                  }}
                  className="inline-flex h-9 w-full items-center justify-center rounded-[8px] bg-[var(--accent)] px-3 text-[13px] font-semibold text-[var(--accent-ink)] transition-opacity hover:opacity-90"
                >
                  Reload updated app
                </button>
              )}
              {releaseUrl && (
                <a
                  href={releaseUrl}
                  target="_blank"
                  rel="noreferrer"
                  onClick={() => setOpen(false)}
                  className={cn(
                    "inline-flex h-9 w-full items-center justify-center gap-1.5 rounded-[8px] px-3 text-[13px] font-semibold transition-colors",
                    hasWebUpdate
                      ? "border border-[var(--line)] text-[var(--ink-secondary)] hover:bg-[var(--bg-subtle)]"
                      : "bg-[var(--accent)] text-[var(--accent-ink)] hover:opacity-90",
                  )}
                >
                  <span>View release notes</span>
                  <ArrowUpRight className="h-3.5 w-3.5" strokeWidth={2.2} />
                </a>
              )}
            </div>

            {checkedAt && (
              <p className="mt-2.5 text-[11px] text-[var(--ink-muted)]">
                Checked {checkedAt}
              </p>
            )}
          </div>
        </>
      )}
    </div>
  );
}
