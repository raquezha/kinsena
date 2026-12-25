import Link from "next/link";
import { BrandLogo } from "@/components/brand-logo";

export default function NotFound() {
  return (
    <main className="flex min-h-dvh flex-col items-center justify-center gap-4 bg-[var(--bg-canvas)] px-6 text-center">
      <BrandLogo size={56} />
      <h1 className="text-2xl font-bold text-[var(--ink)]">Page not found</h1>
      <p className="max-w-sm text-sm text-[var(--ink-muted)]">
        The page you opened does not exist or was moved.
      </p>
      <Link
        href="/"
        className="mt-2 flex h-10 items-center rounded-full bg-[var(--accent)] px-5 text-sm font-semibold text-[var(--accent-ink)] transition-transform active:scale-[0.98] focus-visible:ring-2 focus-visible:ring-[var(--accent)] focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--bg-canvas)] focus-visible:outline-none"
      >
        Back to checklist
      </Link>
    </main>
  );
}
