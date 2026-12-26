"use client";

import { ArrowRight, Lock } from "lucide-react";
import { motion } from "motion/react";
import { useRouter } from "next/navigation";
import { type FormEvent, useEffect, useState } from "react";
import { BrandLogo } from "@/components/brand-logo";
import { ApiError, api } from "@/lib/api";

export default function LoginPage() {
  const router = useRouter();
  const [username, setUsername] = useState("admin");
  const [password, setPassword] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [serverName, setServerName] = useState("Kinsena");
  const [maintenance, setMaintenance] = useState(false);

  useEffect(() => {
    let alive = true;
    api
      .get<{ serverName?: string; maintenanceMode?: boolean }>("/api/v1/health")
      .then((h) => {
        if (!alive) return;
        if (h.serverName) setServerName(h.serverName);
        setMaintenance(Boolean(h.maintenanceMode));
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, []);

  async function onSubmit(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await api.post("/api/v1/auth/login", { username, passphrase: password });
      const session = await api
        .get<{ role: string }>("/api/v1/auth/session")
        .catch(() => null);
      router.replace(session?.role === "admin" ? "/admin" : "/");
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
              {serverName}
            </h1>
            <p className="text-[13px] text-[var(--ink-muted)]">
              Payday routing checklist
            </p>
          </div>
        </div>

        {maintenance && (
          <p
            role="status"
            className="mb-4 rounded-[10px] bg-[var(--warn-soft)] px-3 py-2 text-[13px] text-[var(--ink)]"
          >
            Maintenance mode is active. Regular accounts are read-only right now.
          </p>
        )}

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
            className="flex h-12 w-full items-center justify-center gap-2 rounded-full bg-[var(--ink)] px-5 text-[14px] font-semibold text-[var(--bg-canvas)] transition-transform active:scale-[0.98] focus-visible:ring-2 focus-visible:ring-[var(--accent)] focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--bg-surface)] focus-visible:outline-none disabled:opacity-60"
          >
            <span>{busy ? "Signing in..." : "Sign in"}</span>
            <ArrowRight className="h-4 w-4" strokeWidth={2.2} />
          </button>
        </form>
      </motion.div>
    </main>
  );
}
