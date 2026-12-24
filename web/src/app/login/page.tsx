"use client";

import { ArrowRight, Lock } from "lucide-react";
import { motion } from "motion/react";
import { useRouter } from "next/navigation";
import { type FormEvent, useState } from "react";
import { BrandLogo } from "@/components/brand-logo";
import { ApiError, api } from "@/lib/api";

export default function LoginPage() {
  const router = useRouter();
  const [username, setUsername] = useState("owner");
  const [password, setPassword] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function onSubmit(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await api.post("/api/v1/auth/login", { username, passphrase: password });
      router.replace("/");
    } catch (err) {
      setError(
        err instanceof ApiError ? err.message : "Could not sign in. Try again.",
      );
    } finally {
      setBusy(false);
    }
  }

  return (
    <main className="flex min-h-dvh items-center justify-center bg-[var(--bg-canvas)] px-4 py-12">
      <motion.div
        initial={{ opacity: 0, y: 12, scale: 0.98 }}
        animate={{ opacity: 1, y: 0, scale: 1 }}
        transition={{ duration: 0.28, ease: [0.22, 1, 0.36, 1] }}
        className="surface-popover w-full max-w-[380px] p-7"
      >
        <div className="mb-6 flex items-center gap-3">
          <BrandLogo size={40} />
          <div>
            <h1 className="text-[20px] font-semibold text-[var(--ink)]">
              Kinsena
            </h1>
            <p className="text-[13px] text-[var(--ink-muted)]">
              Payday routing checklist
            </p>
          </div>
        </div>

        <form onSubmit={onSubmit} className="space-y-4">
          <label className="block">
            <span className="mb-1.5 block text-[13px] font-medium text-[var(--ink-secondary)]">Username</span>
            <input type="text" autoComplete="username" required value={username} onChange={(e) => setUsername(e.target.value)} className="h-11 w-full rounded-[12px] bg-[var(--bg-subtle)] px-3.5 text-[15px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none" />
          </label>
          <label className="block">
            <span className="mb-1.5 block text-[13px] font-medium text-[var(--ink-secondary)]">
              Passphrase
            </span>
            <div className="relative">
              <Lock
                className="pointer-events-none absolute top-1/2 left-3.5 h-4 w-4 -translate-y-1/2 text-[var(--ink-muted)]"
                strokeWidth={1.85}
              />
              <input
                type="password"
                autoComplete="current-password"
                required
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                placeholder="Enter your passphrase"
                className="h-11 w-full rounded-[12px] bg-[var(--bg-subtle)] pr-3.5 pl-10 text-[15px] text-[var(--ink)] placeholder:text-[var(--ink-muted)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
              />
            </div>
          </label>

          {error && (
            <p
              role="alert"
              className="rounded-[10px] bg-[var(--danger-soft)] px-3 py-2 text-[13px] text-[var(--danger)]"
            >
              {error}
            </p>
          )}

          <button
            type="submit"
            disabled={busy}
            className="flex h-12 w-full items-center justify-between rounded-full bg-[var(--ink)] pr-2 pl-5 text-[14px] font-semibold text-[var(--bg-canvas)] transition-transform active:scale-[0.98] disabled:opacity-60"
          >
            <span>{busy ? "Signing in..." : "Sign in"}</span>
            <span className="flex h-8 w-8 items-center justify-center rounded-full bg-[var(--pastel-mint)] text-[var(--pastel-mint-ink)]">
              <ArrowRight className="h-4 w-4" strokeWidth={2.2} />
            </span>
          </button>
        </form>
      </motion.div>
    </main>
  );
}
