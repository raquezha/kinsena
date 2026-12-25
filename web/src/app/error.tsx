"use client";

import Link from "next/link";
import { BrandLogo } from "@/components/brand-logo";

export default function ErrorPage({
  error,
  reset,
}: {
  error: Error & { digest?: string };
  reset: () => void;
}) {
  return (
    <main className="flex min-h-dvh flex-col items-center justify-center gap-4 bg-[var(--bg-canvas)] px-6 text-center">
      <BrandLogo size={56} />
      <h1 className="text-2xl font-bold text-[var(--ink)]">Something went wrong</h1>
      <p className="max-w-sm text-sm text-[var(--ink-muted)]">
        {error.message || "An unexpected error occurred."}
      </p>
      <div className="mt-2 flex items-center gap-3">
        <button
          type="button"
          onClick={() => reset()}
          className="h-10 rounded-full bg-[var(--bg-subtle)] px-5 text-sm font-semibold text-[var(--ink)] transition-colors hover:bg-[var(--bg-hover)]"
        >
          Try again
        </button>
        <Link
          href="/"
          className="flex h-10 items-center rounded-full bg-[var(--accent)] px-5 text-sm font-semibold text-[var(--accent-ink)] transition-transform active:scale-[0.98] focus-visible:ring-2 focus-visible:ring-[var(--accent)] focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--bg-canvas)] focus-visible:outline-none"
        >
          Back to checklist
        </Link>
      </div>
    </main>
  );
}
