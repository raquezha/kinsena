"use client";

import { ArrowRight, Eye, EyeOff, Monitor, Moon, Palette, Sun } from "lucide-react";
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
const LANDSCAPE_SRC = "/backgrounds/dusk-slate-honey/landscape.webp";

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
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [showPassword, setShowPassword] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [serverName, setServerName] = useState("Kinsena");
  const [version, setVersion] = useState<string | null>(null);
  const [maintenance, setMaintenance] = useState(false);
  const [demoEnabled, setDemoEnabled] = useState(false);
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
      .get<{
        serverName?: string;
        version?: string;
        maintenanceMode?: boolean;
        demoEnabled?: boolean;
      }>("/api/v1/health")
      .then((h) => {
        if (!alive) return;
        if (h.serverName) setServerName(h.serverName);
        if (h.version) setVersion(h.version);
        setMaintenance(Boolean(h.maintenanceMode));
        setDemoEnabled(Boolean(h.demoEnabled));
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

  async function onTryDemo() {
    setBusy(true);
    setError(null);
    try {
      await api.post("/api/v1/auth/demo", {});
      router.replace("/");
    } catch (err) {
      setError(
        err instanceof ApiError ? err.message : "Could not start demo. Try again.",
      );
    } finally {
      setBusy(false);
    }
  }

  return (
    <main className="relative flex min-h-dvh flex-col bg-[var(--bg-canvas)] text-[var(--ink)] lg:flex-row">
      {/* Top utility bar overlaid cleanly across the full viewport */}
      <header className="pointer-events-none fixed inset-x-0 top-0 z-20 flex items-center justify-between gap-3 px-4 pt-4 sm:px-6 sm:pt-5 lg:absolute">
        <a
          href={REPO_URL}
          target="_blank"
          rel="noreferrer"
          aria-label="Kinsena on GitHub"
          title="View source on GitHub"
          className="pointer-events-auto inline-flex h-8 items-center gap-1.5 rounded-[8px] px-2 text-[12px] font-medium text-white/85 transition-colors hover:bg-white/10 hover:text-white"
        >
          <GithubMark className="h-4 w-4 shrink-0" />
          {version ? (
            <span className="tabular">v{version}</span>
          ) : (
            <span>GitHub</span>
          )}
        </a>

        <div className="pointer-events-auto flex items-center gap-1 rounded-[10px] bg-black/25 p-0.5 backdrop-blur-sm lg:bg-transparent lg:p-0 lg:backdrop-blur-none">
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
                  "flex h-8 w-8 items-center justify-center rounded-[8px] transition-colors",
                  active
                    ? "bg-white/20 text-white lg:bg-[var(--bg-subtle)] lg:text-[var(--ink)]"
                    : "text-white/75 hover:bg-white/10 hover:text-white lg:text-[var(--ink-muted)] lg:hover:bg-[var(--bg-subtle)]/70 lg:hover:text-[var(--ink)]",
                )}
              >
                <Icon className="h-4 w-4" strokeWidth={1.85} />
              </button>
            );
          })}
          <span
            className="mx-1 h-4 w-px bg-white/25 lg:bg-[var(--line)]"
            aria-hidden="true"
          />
          <button
            type="button"
            onClick={() => setPaletteOpen(true)}
            aria-label="Change color palette"
            title={`Palette: ${mounted ? activePalette.personality : "Palette"}`}
            className="flex h-8 items-center gap-1.5 rounded-[8px] px-2 text-[12px] font-medium text-white/80 transition-colors hover:bg-white/10 hover:text-white lg:text-[var(--ink-muted)] lg:hover:bg-[var(--bg-subtle)]/70 lg:hover:text-[var(--ink)]"
          >
            <Palette className="h-4 w-4" strokeWidth={1.85} />
            <span className="hidden sm:inline">
              {mounted ? activePalette.personality : "Palette"}
            </span>
          </button>
        </div>
      </header>

      {/* Isolated scenic background artwork + separate interface gradient overlay */}
      <div
        aria-hidden="true"
        className="relative h-[160px] w-full shrink-0 overflow-hidden bg-[#121a24] sm:h-[340px] lg:h-auto lg:min-h-dvh lg:w-1/2"
      >
        <img
          src={LANDSCAPE_SRC}
          alt=""
          className="h-full w-full object-cover object-[22%_62%] sm:object-[20%_56%] lg:object-[18%_60%]"
        />
        {/* Subtle top scrim for top-bar readability on portrait/mobile */}
        <div className="pointer-events-none absolute inset-x-0 top-0 h-20 bg-gradient-to-b from-black/50 via-black/20 to-transparent" />
        {/* Bottom fade into canvas on mobile and tablet (dark mode melts seamlessly; light mode stays crisp) */}
        <div
          className="pointer-events-none absolute inset-x-0 bottom-0 hidden h-28 dark:block lg:hidden dark:lg:hidden"
          style={{
            background:
              "linear-gradient(to top, var(--bg-canvas) 0%, color-mix(in srgb, var(--bg-canvas) 75%, transparent) 42%, transparent 100%)",
          }}
        />
        {/* Right-edge fade into canvas on desktop (dark mode melts seamlessly; light mode stays crisp) */}
        <div
          className="pointer-events-none absolute inset-y-0 right-0 hidden w-56 dark:lg:block"
          style={{
            background:
              "linear-gradient(to left, var(--bg-canvas) 0%, color-mix(in srgb, var(--bg-canvas) 82%, transparent) 38%, transparent 100%)",
          }}
        />
      </div>

      {/* Open-canvas sign-in form */}
      <div className="relative z-10 flex flex-1 items-start justify-center px-6 pt-8 pb-12 sm:pt-14 lg:w-1/2 lg:items-center lg:px-12 lg:py-16">
        <motion.div
          initial={{ opacity: 0, y: 10 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{ duration: 0.26, ease: [0.22, 1, 0.36, 1] }}
          className="w-full max-w-[420px]"
        >
          <div className="mb-10 flex flex-col items-start">
            <div className="mb-8 flex items-center gap-3.5">
              <BrandLogo size={52} />
              <span className="font-display text-[26px] font-bold tracking-[-0.03em] text-[var(--ink)]">
                {serverName}
              </span>
            </div>
            <h1 className="font-display text-[28px] leading-[1.15] font-bold tracking-[-0.03em] text-[var(--ink)] lg:text-[32px]">
              Your payday, organized.
            </h1>
            <p className="mt-2 text-[15px] leading-relaxed text-[var(--ink-secondary)]">
              Give every paycheck a plan.
            </p>
          </div>

          {maintenance && (
            <p
              role="status"
              className="mb-5 rounded-[8px] border border-[var(--line)] bg-[var(--warn-soft)] px-3.5 py-2.5 text-[13px] text-[var(--ink)]"
            >
              Maintenance mode is active. Regular accounts are read-only right now.
            </p>
          )}

          <form onSubmit={onSubmit} className="space-y-6">
            <label className="block">
              <span className="mb-2 block text-[14px] font-medium text-[var(--ink-secondary)]">
                Username
              </span>
              <input
                type="text"
                autoComplete="username"
                required
                value={username}
                onChange={(e) => setUsername(e.target.value)}
                placeholder="Enter your username"
                className="h-[52px] w-full rounded-[8px] border border-[var(--line)] bg-[var(--bg-surface)] px-4 text-[15px] text-[var(--ink)] placeholder:text-[var(--ink-muted)] focus:border-[var(--accent)] focus:ring-2 focus:ring-[var(--accent)]/25 focus:outline-none"
              />
            </label>
            <label className="block">
              <span className="mb-2 block text-[14px] font-medium text-[var(--ink-secondary)]">
                Password
              </span>
              <div className="relative">
                <input
                  type={showPassword ? "text" : "password"}
                  autoComplete="current-password"
                  required
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  placeholder="Enter your password"
                  className="h-[52px] w-full rounded-[8px] border border-[var(--line)] bg-[var(--bg-surface)] pr-11 pl-4 text-[15px] text-[var(--ink)] placeholder:text-[var(--ink-muted)] focus:border-[var(--accent)] focus:ring-2 focus:ring-[var(--accent)]/25 focus:outline-none"
                />
                <button
                  type="button"
                  onClick={() => setShowPassword((v) => !v)}
                  aria-label={showPassword ? "Hide password" : "Show password"}
                  className="absolute top-1/2 right-2.5 flex h-8 w-8 -translate-y-1/2 items-center justify-center rounded-[6px] text-[var(--ink-muted)] transition-colors hover:bg-[var(--bg-subtle)] hover:text-[var(--ink)]"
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
                className="rounded-[8px] bg-[var(--danger-soft)] px-3.5 py-2.5 text-[13px] text-[var(--danger)]"
              >
                {error}
              </p>
            )}

            <button
              type="submit"
              disabled={busy}
              className="mt-8 flex h-[52px] w-full items-center justify-center gap-2 rounded-[8px] bg-[var(--accent)] px-5 text-[15px] font-semibold text-[var(--accent-ink)] transition-transform active:scale-[0.985] focus-visible:ring-2 focus-visible:ring-[var(--accent)] focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--bg-canvas)] focus-visible:outline-none disabled:opacity-60"
            >
              <span>{busy ? "Signing in..." : "Sign in"}</span>
              <ArrowRight className="h-4 w-4" strokeWidth={2.2} />
            </button>

            <div className="flex items-center justify-between gap-6 pt-0">
              {demoEnabled ? (
                <button
                  type="button"
                  disabled={busy}
                  onClick={onTryDemo}
                  className="text-[13.5px] font-medium text-[var(--ink-secondary)] transition-colors hover:text-[var(--ink)] disabled:opacity-60"
                >
                  Try demo
                </button>
              ) : (
                <span className="text-[13px] text-[var(--ink-muted)]">
                  Need an account? Ask your server admin.
                </span>
              )}
              <a
                href={REPO_URL}
                target="_blank"
                rel="noreferrer"
                className="shrink-0 text-[13px] font-medium text-[var(--ink-muted)] transition-colors hover:text-[var(--ink)]"
              >
                Self-hosted
              </a>
            </div>
          </form>
        </motion.div>
      </div>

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
                  "group relative flex aspect-square items-center justify-center rounded-[12px] transition-transform hover:scale-[1.06] active:scale-[0.95] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--ink)]",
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
