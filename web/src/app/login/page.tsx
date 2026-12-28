"use client";

import { ArrowRight, Eye, EyeOff, Lock, Monitor, Moon, Palette, Sun } from "lucide-react";
import { motion } from "motion/react";
import { useTheme } from "next-themes";
import { useRouter } from "next/navigation";
import { type FormEvent, useEffect, useState, useSyncExternalStore } from "react";
import { BrandLogo } from "@/components/brand-logo";
import { usePalette } from "@/components/palette-provider";
import { PaletteIcon } from "@/components/palette-icon";
import { ResponsiveSheet } from "@/components/responsive-sheet";
import { ApiError, api } from "@/lib/api";
import { PALETTES } from "@/lib/palettes";
import { cn } from "@/lib/utils";

const REPO_URL = "https://github.com/raquezha/kinsena";

function GithubMark({ className }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true" className={className}>
      <path d="M12 .5C5.65.5.5 5.65.5 12c0 5.08 3.29 9.39 7.86 10.91.58.11.79-.25.79-.55 0-.27-.01-1.17-.02-2.12-3.2.7-3.87-1.36-3.87-1.36-.52-1.33-1.28-1.68-1.28-1.68-1.05-.72.08-.7.08-.7 1.16.08 1.77 1.19 1.77 1.19 1.03 1.76 2.7 1.25 3.36.96.1-.75.4-1.25.73-1.54-2.55-.29-5.24-1.28-5.24-5.69 0-1.26.45-2.28 1.19-3.09-.12-.29-.52-1.46.11-3.04 0 0 .97-.31 3.18 1.18a11.06 11.06 0 0 1 5.8 0c2.2-1.49 3.17-1.18 3.17-1.18.63 1.58.23 2.75.11 3.04.74.81 1.19 1.83 1.19 3.09 0 4.42-2.69 5.39-5.26 5.68.41.35.78 1.05.78 2.12 0 1.53-.01 2.76-.01 3.14 0 .3.21.67.8.55A11.51 11.51 0 0 0 23.5 12C23.5 5.65 18.35.5 12 .5Z" />
    </svg>
  );
}

export default function LoginPage() {
  const router = useRouter();
  const { theme, setTheme } = useTheme();
  const { paletteId, setPaletteId } = usePalette();
  const [username, setUsername] = useState("admin");
  const [password, setPassword] = useState("");
  const [showPassword, setShowPassword] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [serverName, setServerName] = useState("Kinsena");
  const [version, setVersion] = useState<string | null>(null);
  const [maintenance, setMaintenance] = useState(false);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const mounted = useSyncExternalStore(
    () => () => {},
    () => true,
    () => false,
  );

  const activePalette = PALETTES.find((p) => p.id === paletteId) ?? PALETTES[0];

  useEffect(() => {
    let alive = true;
    api
      .get<{ serverName?: string; version?: string; maintenanceMode?: boolean }>("/api/v1/health")
      .then((h) => {
        if (!alive) return;
        if (h.serverName) setServerName(h.serverName);
        if (h.version) setVersion(h.version);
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
    <main className="flex min-h-dvh flex-col items-center justify-center bg-[var(--bg-canvas)] px-4 py-10">
      <motion.div
        initial={{ opacity: 0, y: 12, scale: 0.98 }}
        animate={{ opacity: 1, y: 0, scale: 1 }}
        transition={{ duration: 0.28, ease: [0.22, 1, 0.36, 1] }}
        className="w-full max-w-[380px]"
      >
        <div className="surface-popover p-7">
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
              <span className="mb-1.5 block text-[13px] font-medium text-[var(--ink-secondary)]">
                Username
              </span>
              <input
                type="text"
                autoComplete="username"
                required
                value={username}
                onChange={(e) => setUsername(e.target.value)}
                className="h-11 w-full rounded-[12px] bg-[var(--bg-subtle)] px-3.5 text-[15px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
              />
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
                  type={showPassword ? "text" : "password"}
                  autoComplete="current-password"
                  required
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  placeholder="Enter your passphrase"
                  className="h-11 w-full rounded-[12px] bg-[var(--bg-subtle)] pr-10 pl-10 text-[15px] text-[var(--ink)] placeholder:text-[var(--ink-muted)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
                />
                <button
                  type="button"
                  onClick={() => setShowPassword((v) => !v)}
                  aria-label={showPassword ? "Hide passphrase" : "Show passphrase"}
                  className="absolute top-1/2 right-2.5 flex h-7 w-7 -translate-y-1/2 items-center justify-center rounded-full text-[var(--ink-muted)] transition-colors hover:bg-[var(--bg-hover)] hover:text-[var(--ink)]"
                >
                  {showPassword ? (
                    <EyeOff className="h-4 w-4" strokeWidth={1.85} />
                  ) : (
                    <Eye className="h-4 w-4" strokeWidth={1.85} />
                  )}
                </button>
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
        </div>

        <div className="mt-5 flex flex-col items-center gap-3">
          <div className="flex items-center gap-1.5 rounded-full border border-[var(--line)] bg-[var(--bg-surface)] p-1">
            {(
              [
                { id: "light", label: "Light mode", Icon: Sun },
                { id: "dark", label: "Dark mode", Icon: Moon },
                { id: "system", label: "System theme", Icon: Monitor },
              ] as const
            ).map(({ id, label, Icon }) => {
              const active = mounted && theme === id;
              return (
                <button
                  key={id}
                  type="button"
                  onClick={() => setTheme(id)}
                  aria-label={label}
                  aria-pressed={active}
                  title={label}
                  className={cn(
                    "flex h-7 w-7 items-center justify-center rounded-full transition-colors",
                    active
                      ? "bg-[var(--ink)] text-[var(--bg-canvas)]"
                      : "text-[var(--ink-muted)] hover:bg-[var(--bg-subtle)] hover:text-[var(--ink)]",
                  )}
                >
                  <Icon className="h-3.5 w-3.5" strokeWidth={2} />
                </button>
              );
            })}
            <span className="mx-0.5 h-4 w-px bg-[var(--line)]" aria-hidden="true" />
            <button
              type="button"
              onClick={() => setPaletteOpen(true)}
              aria-label="Change color palette"
              title="Change color palette"
              className="flex h-7 items-center gap-1.5 rounded-full px-2.5 text-[12px] font-medium text-[var(--ink-secondary)] transition-colors hover:bg-[var(--bg-subtle)] hover:text-[var(--ink)]"
            >
              <Palette className="h-3.5 w-3.5" strokeWidth={2} />
              <span>{mounted ? activePalette.personality : "Palette"}</span>
            </button>
          </div>

          <div className="flex items-center gap-2.5 text-[12px] text-[var(--ink-muted)]">
            {version && <span className="tabular">v{version}</span>}
            {version && <span aria-hidden="true">·</span>}
            <span>Open source</span>
            <span aria-hidden="true">·</span>
            <a
              href={REPO_URL}
              target="_blank"
              rel="noreferrer"
              aria-label="GitHub repository"
              title="View source on GitHub"
              className="inline-flex items-center gap-1 text-[var(--ink-secondary)] transition-colors hover:text-[var(--ink)]"
            >
              <GithubMark className="h-3.5 w-3.5" />
              <span>GitHub</span>
            </a>
          </div>
          <p className="text-[11px] text-[var(--ink-muted)]">
            Self-hosted. Your data stays on your server.
          </p>
        </div>
      </motion.div>

      <ResponsiveSheet
        open={paletteOpen}
        onOpenChange={setPaletteOpen}
        title="Color palette"
        description={`${activePalette.personality} · ${activePalette.name}`}
      >
        <div
          role="group"
          aria-label="Color palettes"
          className="grid grid-cols-6 gap-2.5 p-1 sm:grid-cols-7 sm:gap-3"
        >
          {PALETTES.map((p) => {
            const selected = paletteId === p.id;
            return (
              <button
                key={p.id}
                type="button"
                title={`${p.personality} (${p.name})`}
                aria-label={`${p.personality}, ${p.name}`}
                aria-pressed={selected}
                onClick={() => setPaletteId(p.id)}
                style={{ background: p.hero }}
                className={cn(
                  "group relative flex aspect-square items-center justify-center rounded-[14px] transition-transform hover:scale-[1.06] active:scale-[0.95] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--ink)]",
                  selected
                    ? "scale-[1.05] ring-2 ring-[var(--ink)] ring-offset-2 ring-offset-[var(--bg-surface)]"
                    : "ring-1 ring-inset ring-black/10 dark:ring-white/10",
                )}
              >
                <PaletteIcon
                  name={p.icon}
                  color={p.accent}
                  className="h-[22px] w-[22px] sm:h-6 sm:w-6"
                />
              </button>
            );
          })}
        </div>
      </ResponsiveSheet>
    </main>
  );
}
