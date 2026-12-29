"use client";

import * as Dialog from "@radix-ui/react-dialog";
import * as Switch from "@radix-ui/react-switch";
import { AlertTriangle, ArrowUpRight, ChevronDown, ChevronRight, Database, Info, LogOut, Monitor, Moon, Plus, RefreshCw, Server, Settings, Shield, Sun, Users } from "lucide-react";
import { useTheme } from "next-themes";
import { useRouter } from "next/navigation";
import { type FormEvent, useCallback, useEffect, useMemo, useState, useSyncExternalStore } from "react";
import { BrandLogo } from "@/components/brand-logo";
import { PaletteIcon } from "@/components/palette-icon";
import { usePalette } from "@/components/palette-provider";
import { ResponsiveSheet } from "@/components/responsive-sheet";
import { Select } from "@/components/ui-select";
import { UserManagement } from "@/components/user-management";
import { api, ApiError } from "@/lib/api";
import { PALETTES } from "@/lib/palettes";
import { useUpdateStatus } from "@/lib/use-updates";
import { releases } from "@/lib/updates";
import { cn } from "@/lib/utils";

type AdminTab = "users" | "security" | "server" | "backups" | "settings";

interface ServerSettings {
  serverName: string;
  demoEnabled: boolean;
  registrationOpen: boolean;
  defaultCurrency: string;
  sessionTtlDays: number;
  maxFailedLogins: number;
  maxDemoSessions: number;
  maintenanceMode: boolean;
}

interface ServerInfo {
  version: string;
  schemaVersion: number;
  databaseSizeBytes: number;
  userCount: number;
  activeSessions: number;
  demoSessions: number;
  backupCount: number;
}

interface BackupInfo {
  filename: string;
  sizeBytes: number;
  modifiedMs: number;
}

interface AdminProfile {
  username: string;
  usingDefaultPassword?: boolean;
}

const CURRENCIES = ["PHP", "USD", "EUR", "GBP", "SGD", "JPY", "AUD", "CAD"];
const NAV_ITEMS: { id: AdminTab; label: string; icon: typeof Users }[] = [
  { id: "users", label: "Users", icon: Users },
  { id: "security", label: "Security", icon: Shield },
  { id: "server", label: "Server", icon: Server },
  { id: "backups", label: "Backups", icon: Database },
  { id: "settings", label: "Settings", icon: Settings },
];

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function classifyBackup(filename: string): { label: string; type: string } {
  if (filename.includes(".manual-")) {
    return { label: "Manual backup", type: "Manual" };
  }
  if (filename.includes("-pre-move-")) {
    return { label: "Pre-move snapshot", type: "Pre-move" };
  }
  const mig = filename.match(/\.pre-v(\d+)-to-v(\d+)-/);
  if (mig) {
    return { label: `Schema v${mig[1]} to v${mig[2]}`, type: "Migration" };
  }
  return { label: "Database snapshot", type: "Snapshot" };
}

function formatBackupDate(ms: number): string {
  if (!Number.isFinite(ms) || ms <= 0) return "Unknown";
  return new Date(ms).toLocaleString(undefined, {
    month: "short",
    day: "numeric",
    year: "numeric",
    hour: "numeric",
    minute: "2-digit",
  });
}

export default function AdminPage() {
  const router = useRouter();
  const { theme, setTheme } = useTheme();
  const { paletteId, setPaletteId } = usePalette();
  const mounted = useSyncExternalStore(
    () => () => {},
    () => true,
    () => false,
  );
  const [tab, setTab] = useState<AdminTab>("users");
  const [paletteSheetOpen, setPaletteSheetOpen] = useState(false);
  const {
    checking,
    webChanged,
    release,
    checkedAt,
    hasUpdate,
    releaseUrl,
    check: checkUpdates,
  } = useUpdateStatus({ checkServer: true });
  const updateSubtitle =
    release && release.order > 0
      ? `Version ${release.tag.replace(/^v/, "")}`
      : webChanged === true
        ? "Web update ready"
        : "";
  const activePalette = useMemo(
    () => PALETTES.find((p) => p.id === paletteId) ?? PALETTES[0],
    [paletteId],
  );
  const [settings, setSettings] = useState<ServerSettings | null>(null);
  const [info, setInfo] = useState<ServerInfo | null>(null);
  const [backups, setBackups] = useState<BackupInfo[]>([]);
  const [profile, setProfile] = useState<AdminProfile | null>(null);
  const [forbidden, setForbidden] = useState(false);
  const [error, setError] = useState("");

  const [currentPassword, setCurrentPassword] = useState("");
  const [newPassword, setNewPassword] = useState("");
  const [pwBusy, setPwBusy] = useState(false);
  const [pwError, setPwError] = useState("");

  const [securitySheet, setSecuritySheet] = useState<
    "password" | "sessionTtl" | "maxFailed" | "revokeConfirm" | null
  >(null);
  const [draftSessionTtl, setDraftSessionTtl] = useState("");
  const [draftMaxFailed, setDraftMaxFailed] = useState("");
  const [policyBusy, setPolicyBusy] = useState(false);
  const [policyError, setPolicyError] = useState("");
  const [securityNotice, setSecurityNotice] = useState("");

  const [serverSheet, setServerSheet] = useState<"name" | "currency" | null>(null);
  const [draftServerName, setDraftServerName] = useState("");
  const [draftCurrency, setDraftCurrency] = useState("PHP");
  const [serverSheetBusy, setServerSheetBusy] = useState(false);
  const [serverSheetError, setServerSheetError] = useState("");
  const [serverNotice, setServerNotice] = useState("");
  const [toggleBusy, setToggleBusy] = useState<"demo" | "maintenance" | null>(null);

  const [backupBusy, setBackupBusy] = useState(false);
  const [backupStatus, setBackupStatus] = useState("");
  const [revokeBusy, setRevokeBusy] = useState(false);

  const [loggingOut, setLoggingOut] = useState(false);
  const [accountMenuOpen, setAccountMenuOpen] = useState(false);

  const load = useCallback(async (signal?: AbortSignal) => {
    try {
      const [srv, prof, srvInfo, bks] = await Promise.all([
        api.get<ServerSettings>("/api/v1/admin/settings"),
        api.get<AdminProfile>("/api/v1/profile"),
        api.get<ServerInfo>("/api/v1/admin/info"),
        api.get<BackupInfo[]>("/api/v1/admin/backups"),
      ]);
      if (signal?.aborted) return;
      setSettings(srv);
      setProfile(prof);
      setInfo(srvInfo);
      setBackups(bks);
      setForbidden(false);
    } catch (err) {
      if (signal?.aborted) return;
      if (err instanceof ApiError && err.status === 403) {
        setForbidden(true);
      } else if (err instanceof ApiError && err.status === 401) {
        router.replace("/login");
      } else {
        setError(err instanceof Error ? err.message : "Could not load admin settings.");
      }
    }
  }, [router]);

  useEffect(() => {
    const controller = new AbortController();
    void Promise.resolve().then(() => {
      if (!controller.signal.aborted) return load(controller.signal);
    });
    return () => controller.abort();
  }, [load]);

  async function saveServerField(e: FormEvent, kind: "name" | "currency") {
    e.preventDefault();
    if (!settings || serverSheetBusy) return;
    setServerSheetError("");
    const trimmed = draftServerName.trim();
    if (kind === "name" && !trimmed) {
      setServerSheetError("Enter a server name.");
      return;
    }
    setServerSheetBusy(true);
    setServerNotice("");
    try {
      const payload =
        kind === "name" ? { serverName: trimmed } : { defaultCurrency: draftCurrency };
      const updated = await api.patch<ServerSettings>("/api/v1/admin/settings", payload);
      setSettings(updated);
      setServerSheet(null);
      setServerNotice(
        kind === "name"
          ? `Server name updated to ${updated.serverName}.`
          : `Default currency updated to ${updated.defaultCurrency}.`,
      );
    } catch (err) {
      setServerSheetError(err instanceof Error ? err.message : "Could not save setting.");
    } finally {
      setServerSheetBusy(false);
    }
  }

  async function toggleServerSetting(kind: "demo" | "maintenance", next: boolean) {
    if (!settings || toggleBusy) return;
    const prev = settings;
    setToggleBusy(kind);
    setServerNotice("");
    setError("");
    setSettings(
      kind === "demo"
        ? { ...settings, demoEnabled: next }
        : { ...settings, maintenanceMode: next },
    );
    try {
      const payload = kind === "demo" ? { demoEnabled: next } : { maintenanceMode: next };
      const updated = await api.patch<ServerSettings>("/api/v1/admin/settings", payload);
      setSettings(updated);
      setServerNotice(
        kind === "demo"
          ? next
            ? "Demo access enabled."
            : "Demo access disabled."
          : next
            ? "Maintenance mode enabled."
            : "Maintenance mode disabled.",
      );
    } catch (err) {
      setSettings(prev);
      setError(err instanceof Error ? err.message : "Could not update server setting.");
    } finally {
      setToggleBusy(null);
    }
  }

  async function saveSessionPolicy(e: FormEvent, kind: "sessionTtl" | "maxFailed") {
    e.preventDefault();
    if (!settings || policyBusy) return;
    setPolicyError("");
    const parsed = Number(kind === "sessionTtl" ? draftSessionTtl : draftMaxFailed);
    if (kind === "sessionTtl" && (!Number.isInteger(parsed) || parsed < 1 || parsed > 365)) {
      setPolicyError("Enter a whole number between 1 and 365 days.");
      return;
    }
    if (kind === "maxFailed" && (!Number.isInteger(parsed) || parsed < 3 || parsed > 100)) {
      setPolicyError("Enter a whole number between 3 and 100 attempts.");
      return;
    }
    setPolicyBusy(true);
    setSecurityNotice("");
    try {
      const payload =
        kind === "sessionTtl" ? { sessionTtlDays: parsed } : { maxFailedLogins: parsed };
      const updated = await api.patch<ServerSettings>("/api/v1/admin/settings", payload);
      setSettings(updated);
      setSecuritySheet(null);
      setSecurityNotice(
        kind === "sessionTtl"
          ? `Session lifetime updated to ${updated.sessionTtlDays} ${updated.sessionTtlDays === 1 ? "day" : "days"}.`
          : `Failed sign-in limit updated to ${updated.maxFailedLogins} attempts.`,
      );
    } catch (err) {
      setPolicyError(err instanceof Error ? err.message : "Could not save setting.");
    } finally {
      setPolicyBusy(false);
    }
  }

  async function changePassword(e: FormEvent) {
    e.preventDefault();
    if (pwBusy) return;
    setPwBusy(true);
    setPwError("");
    setSecurityNotice("");
    try {
      await api.put("/api/v1/profile/password", { currentPassword, newPassword });
      setCurrentPassword("");
      setNewPassword("");
      setProfile((prev) => (prev ? { ...prev, usingDefaultPassword: false } : prev));
      setSecuritySheet(null);
      setSecurityNotice("Admin password updated. Other admin sessions were signed out.");
    } catch (err) {
      setPwError(err instanceof Error ? err.message : "Could not update password.");
    } finally {
      setPwBusy(false);
    }
  }

  async function createBackupNow() {
    if (backupBusy) return;
    setBackupBusy(true);
    setBackupStatus("");
    setError("");
    try {
      const created = await api.post<BackupInfo>("/api/v1/admin/backups");
      setBackups((prev) => [created, ...prev]);
      setInfo((prev) => (prev ? { ...prev, backupCount: prev.backupCount + 1 } : prev));
      setBackupStatus(`Created ${created.filename}.`);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not create backup.");
    } finally {
      setBackupBusy(false);
    }
  }

  async function revokeAllUsers() {
    if (revokeBusy) return;
    setRevokeBusy(true);
    setSecurityNotice("");
    setError("");
    try {
      const res = await api.post<{ revoked: number }>("/api/v1/admin/sessions/revoke-all");
      setSecuritySheet(null);
      setSecurityNotice(`Signed out ${res.revoked} session${res.revoked === 1 ? "" : "s"}.`);
      void load();
    } catch (err) {
      setSecuritySheet(null);
      setError(err instanceof Error ? err.message : "Could not revoke sessions.");
    } finally {
      setRevokeBusy(false);
    }
  }

  async function logout() {
    if (loggingOut) return;
    setLoggingOut(true);
    try {
      await api.post("/api/v1/auth/logout");
    } catch {
      // Redirect to login even if the network call fails.
    } finally {
      router.replace("/login");
    }
  }

  if (forbidden) {
    return (
      <div className="mx-auto max-w-[480px] px-4 py-20">
        <div className="surface-card flex flex-col items-center gap-3 px-6 py-10 text-center">
          <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-[var(--bg-subtle)] text-[var(--ink-muted)]">
            <Shield className="h-5 w-5" strokeWidth={1.9} />
          </div>
          <h1 className="text-[18px] font-semibold text-[var(--ink)]">Admin access required</h1>
          <p className="text-[13px] text-[var(--ink-muted)]">
            Only the server admin account can open this console.
          </p>
          <button
            type="button"
            onClick={() => void logout()}
            className="mt-2 min-h-9 rounded-[10px] bg-[var(--bg-subtle)] px-4 text-[13px] font-semibold text-[var(--ink)]"
          >
            Sign in as admin
          </button>
        </div>
      </div>
    );
  }

  function selectTab(next: AdminTab) {
    setTab(next);
    setError("");
  }

  const activeLabel = NAV_ITEMS.find((n) => n.id === tab)?.label ?? "Users";
  const field =
    "h-10 w-full rounded-[10px] bg-[var(--bg-subtle)] px-3 text-[14px] text-[var(--ink)] ring-1 ring-[var(--line)] focus:ring-2 focus:ring-[var(--accent)] focus:outline-none";

  return (
    <div className="flex min-h-dvh w-full bg-[var(--bg-canvas)] text-[var(--ink)]">
      {/* Desktop sidebar (lg+) */}
      <aside className="fixed inset-y-0 left-0 z-20 hidden w-[232px] flex-col border-r border-[var(--line)] bg-[var(--bg-surface)] lg:flex">
        <div className="flex h-14 items-center gap-2.5 border-b border-[var(--line)] px-4">
          <BrandLogo size={26} />
          <span className="font-display text-[16px] leading-none font-bold tracking-[-0.02em] text-[var(--ink)]">
            Kinsena
          </span>
        </div>

        <nav aria-label="Admin sections" className="flex flex-1 flex-col gap-1 px-3 py-3">
          {NAV_ITEMS.map(({ id, label, icon: Icon }) => {
            const active = tab === id;
            return (
              <button
                key={id}
                type="button"
                onClick={() => selectTab(id)}
                aria-current={active ? "page" : undefined}
                className={cn(
                  "flex h-10 w-full items-center gap-3 rounded-[9px] px-3 text-left text-[14px] font-medium transition-colors",
                  active
                    ? "bg-[var(--bg-subtle)] text-[var(--accent)]"
                    : "text-[var(--ink-secondary)] hover:bg-[var(--bg-subtle)]/70 hover:text-[var(--ink)]",
                )}
              >
                <Icon className="h-5 w-5 shrink-0" strokeWidth={active ? 2 : 1.75} />
                <span className="flex-1 truncate">{label}</span>
              </button>
            );
          })}
        </nav>

        <div className="relative border-t border-[var(--line)] p-3">
          <button
            type="button"
            aria-expanded={accountMenuOpen}
            aria-haspopup="menu"
            aria-label={hasUpdate ? "Admin account, update available" : "Admin account"}
            title={hasUpdate ? "Update available" : undefined}
            onClick={() => setAccountMenuOpen((v) => !v)}
            className="flex w-full items-center gap-2.5 rounded-[10px] px-2.5 py-2 text-left transition-colors hover:bg-[var(--bg-subtle)]"
          >
            <span className="relative grid h-8 w-8 shrink-0 place-items-center rounded-full bg-[var(--bg-subtle)] text-[12px] font-semibold text-[var(--ink-secondary)]">
              {(profile?.username?.[0] ?? "A").toUpperCase()}
              {hasUpdate && (
                <span
                  aria-hidden="true"
                  className="absolute -right-0.5 -bottom-0.5 h-[9px] w-[9px] rounded-full bg-[var(--accent)] ring-2 ring-[var(--bg-surface)]"
                />
              )}
            </span>
            <div className="min-w-0 flex-1">
              <p className="truncate text-[13.5px] leading-tight font-medium text-[var(--ink)]">
                Admin
              </p>
              <p className="truncate text-[12px] leading-tight text-[var(--ink-muted)]">
                @{profile?.username ?? "admin"}
              </p>
            </div>
            <ChevronDown
              className={cn(
                "h-4 w-4 shrink-0 text-[var(--ink-muted)] transition-transform",
                accountMenuOpen && "rotate-180",
              )}
              strokeWidth={1.9}
            />
          </button>
          {accountMenuOpen && (
            <>
              <div
                aria-hidden="true"
                className="fixed inset-0 z-20"
                onClick={() => setAccountMenuOpen(false)}
              />
              <div
                role="menu"
                className="surface-popover absolute right-3 bottom-full left-3 z-30 mb-2 overflow-hidden rounded-[12px] p-1.5"
              >
                {hasUpdate && (
                  <>
                    <button
                      type="button"
                      role="menuitem"
                      onClick={() => {
                        setAccountMenuOpen(false);
                        selectTab("settings");
                      }}
                      className="flex w-full items-center gap-2.5 rounded-[8px] px-2.5 py-2 text-left transition-colors hover:bg-[var(--bg-subtle)]"
                    >
                      <span
                        aria-hidden="true"
                        className="h-2 w-2 shrink-0 rounded-full bg-[var(--accent)]"
                      />
                      <span className="min-w-0 flex-1">
                        <span className="block truncate text-[13px] font-semibold text-[var(--ink)]">
                          Update available
                        </span>
                        <span className="block truncate text-[11.5px] text-[var(--ink-muted)]">
                          {updateSubtitle}
                        </span>
                      </span>
                      <ChevronRight className="h-3.5 w-3.5 shrink-0 text-[var(--ink-muted)]" strokeWidth={2} />
                    </button>
                    <div className="my-1 h-px bg-[var(--line)]" />
                  </>
                )}
                <button
                  type="button"
                  role="menuitem"
                  disabled={loggingOut}
                  onClick={() => {
                    setAccountMenuOpen(false);
                    void logout();
                  }}
                  className="flex h-9 w-full items-center gap-2 rounded-[8px] px-2.5 text-left text-[13px] font-medium text-[var(--danger)] transition-colors hover:bg-[var(--danger-soft)] disabled:opacity-50"
                >
                  <LogOut className="h-4 w-4 shrink-0" strokeWidth={1.9} />
                  <span>{loggingOut ? "Logging out..." : "Log out"}</span>
                </button>
              </div>
            </>
          )}
        </div>
      </aside>

      {/* Main content area */}
      <div className="flex min-h-dvh w-full flex-col lg:pl-[232px]">
        {/* Desktop top breadcrumb bar */}
        <header className="hidden h-14 items-center border-b border-[var(--line)] bg-[var(--bg-canvas)] lg:flex">
          <div className="mx-auto flex w-full max-w-[1200px] items-center justify-between gap-4 px-8">
            <p className="text-[13.5px] text-[var(--ink-muted)]">
              Admin <span className="mx-1.5 text-[var(--line-strong)]">/</span>
              <span className="font-semibold text-[var(--ink)]">{activeLabel}</span>
            </p>
          </div>
        </header>

        {/* Mobile & tablet compact header with Admin account menu */}
        <header className="sticky top-0 z-20 border-b border-[var(--line)] bg-[var(--bg-surface)] pt-[calc(0.75rem+var(--safe-top))] pb-3 lg:hidden">
          <div className="mx-auto flex w-full max-w-[1200px] items-center justify-between gap-3 px-4 sm:px-8">
            <div className="flex items-center gap-2.5">
              <BrandLogo size={28} />
              <span className="font-display text-[17px] leading-none font-bold tracking-[-0.02em] text-[var(--ink)]">
                Kinsena
              </span>
            </div>
            <div className="relative">
              <button
                type="button"
                aria-expanded={accountMenuOpen}
                aria-haspopup="menu"
                aria-label={hasUpdate ? "Admin account, update available" : "Admin account"}
                title={hasUpdate ? "Update available" : undefined}
                onClick={() => setAccountMenuOpen((v) => !v)}
                className="inline-flex h-9 items-center gap-2 rounded-full bg-[var(--bg-subtle)] pr-3 pl-1 text-[13px] leading-none font-medium text-[var(--ink)] ring-1 ring-[var(--line)] transition-colors hover:bg-[var(--bg-hover)]"
              >
                <span className="relative grid h-7 w-7 shrink-0 place-items-center rounded-full bg-[var(--bg-surface)] text-[11px] font-semibold text-[var(--ink-secondary)]">
                  {(profile?.username?.[0] ?? "A").toUpperCase()}
                  {hasUpdate && (
                    <span
                      aria-hidden="true"
                      className="absolute -right-0.5 -bottom-0.5 h-[8px] w-[8px] rounded-full bg-[var(--accent)] ring-2 ring-[var(--bg-subtle)]"
                    />
                  )}
                </span>
                <span>Admin</span>
                <ChevronDown
                  className={`h-3.5 w-3.5 shrink-0 text-[var(--ink-muted)] transition-transform ${accountMenuOpen ? "rotate-180" : ""}`}
                  strokeWidth={2}
                />
              </button>
              {accountMenuOpen && (
                <>
                  <div
                    aria-hidden="true"
                    className="fixed inset-0 z-20"
                    onClick={() => setAccountMenuOpen(false)}
                  />
                  <div
                    role="menu"
                    className="surface-popover absolute top-full right-0 z-30 mt-2 w-56 overflow-hidden rounded-[12px] p-1.5"
                  >
                    {hasUpdate && (
                      <>
                        <button
                          type="button"
                          role="menuitem"
                          onClick={() => {
                            setAccountMenuOpen(false);
                            selectTab("settings");
                          }}
                          className="flex w-full items-center gap-2.5 rounded-[8px] px-2.5 py-2 text-left transition-colors hover:bg-[var(--bg-subtle)]"
                        >
                          <span
                            aria-hidden="true"
                            className="h-2 w-2 shrink-0 rounded-full bg-[var(--accent)]"
                          />
                          <span className="min-w-0 flex-1">
                            <span className="block truncate text-[13px] font-semibold text-[var(--ink)]">
                              Update available
                            </span>
                            <span className="block truncate text-[11.5px] text-[var(--ink-muted)]">
                              {updateSubtitle}
                            </span>
                          </span>
                          <ChevronRight className="h-3.5 w-3.5 shrink-0 text-[var(--ink-muted)]" strokeWidth={2} />
                        </button>
                        <div className="my-1 h-px bg-[var(--line)]" />
                      </>
                    )}
                    <button
                      type="button"
                      role="menuitem"
                      disabled={loggingOut}
                      onClick={() => {
                        setAccountMenuOpen(false);
                        void logout();
                      }}
                      className="flex h-9 w-full items-center gap-2 rounded-[8px] px-2.5 text-left text-[13px] font-medium text-[var(--danger)] transition-colors hover:bg-[var(--danger-soft)] disabled:opacity-50"
                    >
                      <LogOut className="h-4 w-4 shrink-0" strokeWidth={1.9} />
                      <span>{loggingOut ? "Logging out..." : "Log out"}</span>
                    </button>
                  </div>
                </>
              )}
            </div>
          </div>
        </header>

        <main className="mx-auto w-full max-w-[1200px] flex-1 px-4 pt-6 pb-28 sm:px-8 lg:py-7">
          {error && (
            <p role="alert" className="mb-5 rounded-[10px] bg-[var(--danger-soft)] px-3.5 py-2.5 text-[13px] text-[var(--danger)]">
              {error}
            </p>
          )}
          {profile?.usingDefaultPassword && tab !== "security" && (
            <div
              role="alert"
              className="mb-5 flex flex-wrap items-center justify-between gap-3 rounded-[10px] bg-[var(--warn-soft)] px-3.5 py-2.5 text-[13px] text-[var(--ink)]"
            >
              <span>Using default admin password. Change it now in Security.</span>
              <button
                type="button"
                onClick={() => selectTab("security")}
                className="rounded-[8px] bg-[var(--surface-card,var(--bg-surface))] px-3 py-1 text-[12px] font-semibold ring-1 ring-[var(--line)]"
              >
                Open Security
              </button>
            </div>
          )}

          {tab === "users" && <UserManagement />}

          {tab === "security" && (
            <div className="space-y-7">
              <div>
                <h1 className="page-title">Security</h1>
                <p className="mt-1 text-[13px] text-[var(--ink-muted)]">
                  Manage authentication and session policies.
                </p>
              </div>

              {securityNotice && (
                <p
                  role="status"
                  className="rounded-[10px] border border-[var(--line)] bg-[var(--bg-surface)] px-4 py-2.5 text-[13px] text-[var(--positive)]"
                >
                  {securityNotice}
                </p>
              )}

              <section aria-label="Authentication" className="space-y-2.5">
                <h2 className="px-1 text-[11px] font-semibold tracking-[0.06em] text-[var(--ink-muted)] uppercase">
                  Authentication
                </h2>
                <div className="surface-card divide-y divide-[var(--line)]">
                  <div className="flex items-center justify-between gap-4 px-5 py-4">
                    <div>
                      <p className="text-[14.5px] font-medium text-[var(--ink)]">Admin password</p>
                      <p className="mt-0.5 text-[12.5px] text-[var(--ink-muted)]">
                        Manage your administrator credentials.
                      </p>
                    </div>
                    <button
                      type="button"
                      onClick={() => {
                        setCurrentPassword("");
                        setNewPassword("");
                        setPwError("");
                        setSecuritySheet("password");
                      }}
                      className="inline-flex h-9 shrink-0 items-center rounded-[8px] border border-[var(--line)] bg-[var(--bg-subtle)] px-3.5 text-[13px] font-medium text-[var(--ink)] transition-colors hover:bg-[var(--bg-surface)]"
                    >
                      Change
                    </button>
                  </div>
                </div>
              </section>

              {settings && (
                <section aria-label="Session policy" className="space-y-2.5">
                  <h2 className="px-1 text-[11px] font-semibold tracking-[0.06em] text-[var(--ink-muted)] uppercase">
                    Session policy
                  </h2>
                  <div className="surface-card divide-y divide-[var(--line)]">
                    <button
                      type="button"
                      onClick={() => {
                        setDraftSessionTtl(String(settings.sessionTtlDays));
                        setPolicyError("");
                        setSecuritySheet("sessionTtl");
                      }}
                      className="flex w-full items-center justify-between gap-4 px-5 py-4 text-left transition-colors hover:bg-[var(--bg-subtle)]/50"
                    >
                      <div>
                        <p className="text-[14.5px] font-medium text-[var(--ink)]">Session lifetime</p>
                        <p className="mt-0.5 text-[12.5px] text-[var(--ink-muted)]">
                          How long new sessions remain signed in.
                        </p>
                      </div>
                      <span className="inline-flex shrink-0 items-center gap-1.5 text-[13.5px] font-medium text-[var(--ink-secondary)] tabular">
                        {settings.sessionTtlDays} {settings.sessionTtlDays === 1 ? "day" : "days"}
                        <ChevronRight className="h-4 w-4 text-[var(--ink-muted)]" />
                      </span>
                    </button>

                    <button
                      type="button"
                      onClick={() => {
                        setDraftMaxFailed(String(settings.maxFailedLogins));
                        setPolicyError("");
                        setSecuritySheet("maxFailed");
                      }}
                      className="flex w-full items-center justify-between gap-4 px-5 py-4 text-left transition-colors hover:bg-[var(--bg-subtle)]/50"
                    >
                      <div>
                        <p className="text-[14.5px] font-medium text-[var(--ink)]">Failed sign-in limit</p>
                        <p className="mt-0.5 text-[12.5px] text-[var(--ink-muted)]">
                          Maximum failed attempts before sign-in is rate limited.
                        </p>
                      </div>
                      <span className="inline-flex shrink-0 items-center gap-1.5 text-[13.5px] font-medium text-[var(--ink-secondary)] tabular">
                        {settings.maxFailedLogins} attempts
                        <ChevronRight className="h-4 w-4 text-[var(--ink-muted)]" />
                      </span>
                    </button>
                  </div>
                </section>
              )}

              <section aria-label="Session management" className="space-y-2.5">
                <h2 className="px-1 text-[11px] font-semibold tracking-[0.06em] text-[var(--ink-muted)] uppercase">
                  Session management
                </h2>
                <div className="surface-card divide-y divide-[var(--line)]">
                  <div className="flex items-center justify-between gap-4 px-5 py-4">
                    <div>
                      <p className="text-[14.5px] font-medium text-[var(--ink)]">
                        Revoke all user sessions
                      </p>
                      <p className="mt-0.5 text-[12.5px] text-[var(--ink-muted)]">
                        Sign out all regular and demo users. Your admin session stays active.
                      </p>
                    </div>
                    <button
                      type="button"
                      disabled={revokeBusy}
                      onClick={() => setSecuritySheet("revokeConfirm")}
                      className="inline-flex h-9 shrink-0 items-center rounded-[8px] bg-[var(--danger-soft)] px-3.5 text-[13px] font-semibold text-[var(--danger)] transition-opacity disabled:opacity-50"
                    >
                      {revokeBusy ? "Signing out..." : "Sign out all"}
                    </button>
                  </div>
                </div>
              </section>
            </div>
          )}

          {tab === "server" && settings && (
            <div className="space-y-7">
              <div>
                <h1 className="page-title">Server</h1>
                <p className="mt-2 text-[13.5px] text-[var(--ink-muted)]">
                  Manage this Kinsena server.
                </p>
              </div>

              {settings.maintenanceMode && (
                <div
                  role="status"
                  className="flex items-start gap-3 rounded-[12px] border border-[var(--warning)]/30 bg-[var(--warn-soft)] px-4 py-3.5"
                >
                  <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-[var(--warning)]" strokeWidth={2} aria-hidden />
                  <div className="text-[13px] leading-relaxed">
                    <p className="font-semibold text-[var(--warning)]">Maintenance mode is active</p>
                    <p className="text-[var(--ink-secondary)]">
                      Regular accounts are read-only. Admin remains available.
                    </p>
                  </div>
                </div>
              )}

              {serverNotice && (
                <p
                  role="status"
                  className="rounded-[10px] border border-[var(--line)] bg-[var(--bg-surface)] px-4 py-2.5 text-[13px] text-[var(--positive)]"
                >
                  {serverNotice}
                </p>
              )}

              <section aria-label="General" className="space-y-2.5">
                <h2 className="px-1 text-[11px] font-semibold tracking-[0.06em] text-[var(--ink-muted)] uppercase">
                  General
                </h2>
                <div className="surface-card divide-y divide-[var(--line)] overflow-hidden rounded-[14px]">
                  <button
                    type="button"
                    onClick={() => {
                      setDraftServerName(settings.serverName);
                      setServerSheetError("");
                      setServerSheet("name");
                    }}
                    className="flex min-h-[72px] w-full items-center justify-between gap-4 px-5 py-4 text-left transition-colors hover:bg-[var(--bg-subtle)]/50"
                  >
                    <div>
                      <p className="text-[14.5px] font-medium text-[var(--ink)]">Server name</p>
                      <p className="mt-1 text-[13px] text-[var(--ink-muted)]">
                        Display name of this server.
                      </p>
                    </div>
                    <span className="inline-flex shrink-0 items-center gap-1.5 text-[13.5px] font-medium text-[var(--ink-secondary)]">
                      {settings.serverName}
                      <ChevronRight className="h-4 w-4 text-[var(--ink-muted)]" />
                    </span>
                  </button>

                  <button
                    type="button"
                    onClick={() => {
                      setDraftCurrency(settings.defaultCurrency);
                      setServerSheetError("");
                      setServerSheet("currency");
                    }}
                    className="flex min-h-[72px] w-full items-center justify-between gap-4 px-5 py-4 text-left transition-colors hover:bg-[var(--bg-subtle)]/50"
                  >
                    <div>
                      <p className="text-[14.5px] font-medium text-[var(--ink)]">Default currency</p>
                      <p className="mt-1 text-[13px] text-[var(--ink-muted)]">
                        For newly created user workspaces.
                      </p>
                    </div>
                    <span className="inline-flex shrink-0 items-center gap-1.5 text-[13.5px] font-medium text-[var(--ink-secondary)]">
                      {settings.defaultCurrency}
                      <ChevronRight className="h-4 w-4 text-[var(--ink-muted)]" />
                    </span>
                  </button>
                </div>
              </section>

              <section aria-label="Access" className="space-y-2.5">
                <h2 className="px-1 text-[11px] font-semibold tracking-[0.06em] text-[var(--ink-muted)] uppercase">
                  Access
                </h2>
                <div className="surface-card divide-y divide-[var(--line)] overflow-hidden rounded-[14px]">
                  <div className="flex min-h-[72px] items-center justify-between gap-4 px-5 py-4">
                    <div>
                      <p className="text-[14.5px] font-medium text-[var(--ink)]">Demo access</p>
                      <p className="mt-1 text-[13px] text-[var(--ink-muted)]">
                        Allow demo logins with isolated temporary data.
                      </p>
                    </div>
                    <Switch.Root
                      checked={settings.demoEnabled}
                      disabled={toggleBusy !== null}
                      onCheckedChange={(v) => void toggleServerSetting("demo", v)}
                      aria-label="Demo access"
                      className="relative h-6 w-11 shrink-0 rounded-full bg-[var(--bg-subtle)] transition-colors disabled:opacity-50 data-[state=checked]:bg-[var(--accent)]"
                    >
                      <Switch.Thumb className="block h-4 w-4 translate-x-1 rounded-full bg-[var(--bg-surface)] shadow transition-transform data-[state=checked]:translate-x-6" />
                    </Switch.Root>
                  </div>

                  <div className="flex min-h-[72px] items-center justify-between gap-4 px-5 py-4">
                    <div>
                      <p className="text-[14.5px] font-medium text-[var(--ink)]">Maintenance mode</p>
                      <p className="mt-1 text-[13px] text-[var(--ink-muted)]">
                        Pause changes for regular users.
                      </p>
                    </div>
                    <Switch.Root
                      checked={settings.maintenanceMode}
                      disabled={toggleBusy !== null}
                      onCheckedChange={(v) => void toggleServerSetting("maintenance", v)}
                      aria-label="Maintenance mode"
                      className="relative h-6 w-11 shrink-0 rounded-full bg-[var(--bg-subtle)] transition-colors disabled:opacity-50 data-[state=checked]:bg-[var(--accent)]"
                    >
                      <Switch.Thumb className="block h-4 w-4 translate-x-1 rounded-full bg-[var(--bg-surface)] shadow transition-transform data-[state=checked]:translate-x-6" />
                    </Switch.Root>
                  </div>
                </div>
              </section>
            </div>
          )}

          {tab === "backups" && (
            <div className="space-y-6">
              <div className="flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between">
                <div>
                  <h1 className="font-display text-[32px] leading-tight font-bold tracking-[-0.03em] text-[var(--ink)]">
                    Backups
                  </h1>
                  <p className="mt-1.5 text-[14px] text-[var(--ink-muted)]">
                    Manage database snapshots.
                  </p>
                </div>
                <button
                  type="button"
                  disabled={backupBusy}
                  onClick={() => void createBackupNow()}
                  className="inline-flex h-10 w-full shrink-0 items-center justify-center gap-1.5 rounded-[8px] bg-[var(--accent)] px-4 text-[13.5px] font-semibold text-[var(--accent-ink)] transition-opacity hover:opacity-90 disabled:opacity-50 sm:w-auto"
                >
                  <Plus className="h-4 w-4" strokeWidth={2.3} aria-hidden />
                  {backupBusy ? "Creating backup..." : "Create backup"}
                </button>
              </div>

              {backupStatus && (
                <div
                  role="status"
                  className="flex items-center justify-between gap-3 rounded-[10px] border border-[var(--line)] bg-[var(--bg-surface)] px-4 py-2.5 text-[13px] text-[var(--ink)]"
                >
                  <span>{backupStatus}</span>
                  <button
                    type="button"
                    onClick={() => setBackupStatus("")}
                    className="text-[12px] font-medium text-[var(--ink-muted)] hover:text-[var(--ink)]"
                  >
                    Dismiss
                  </button>
                </div>
              )}

              {info && (
                <section
                  aria-label="Main database information"
                  className="overflow-hidden rounded-[12px] border border-[var(--line)] bg-[var(--bg-surface)]"
                >
                  <div className="flex items-center justify-between gap-4 border-b border-[var(--line)] px-6 py-4">
                    <div className="flex items-center gap-3">
                      <span className="grid h-9 w-9 shrink-0 place-items-center rounded-[8px] bg-[var(--bg-subtle)] text-[var(--ink-secondary)]">
                        <Database className="h-4 w-4" strokeWidth={1.85} aria-hidden />
                      </span>
                      <div>
                        <p className="text-[14.5px] font-semibold text-[var(--ink)]">Main database</p>
                        <p className="text-[12.5px] text-[var(--ink-muted)]">kinsena.db</p>
                      </div>
                    </div>
                    <p className="text-[18px] font-semibold text-[var(--ink)] tabular">
                      {formatBytes(info.databaseSizeBytes)}
                    </p>
                  </div>
                  <div className="divide-y divide-[var(--line)] px-6 text-[13.5px]">
                    <div className="flex items-center justify-between py-3">
                      <span className="text-[var(--ink-muted)]">Application version</span>
                      <span className="font-medium text-[var(--ink)] tabular">v{info.version}</span>
                    </div>
                    <div className="flex items-center justify-between py-3">
                      <span className="text-[var(--ink-muted)]">Database schema</span>
                      <span className="font-medium text-[var(--ink)] tabular">v{info.schemaVersion}</span>
                    </div>
                  </div>
                </section>
              )}

              <div
                role="note"
                className="flex items-start gap-3 rounded-[12px] border border-[var(--line)] bg-[var(--warn-soft)] px-4 py-3.5"
              >
                <Info className="mt-0.5 h-4 w-4 shrink-0 text-[var(--warning)]" strokeWidth={2} aria-hidden />
                <div className="text-[13px] leading-relaxed">
                  <p className="font-semibold text-[var(--ink)]">Backup coverage</p>
                  <p className="text-[var(--ink-secondary)]">
                    Snapshots cover the main database only. Private user workspaces are not included.
                  </p>
                </div>
              </div>

              <section aria-label="Snapshots" className="space-y-3">
                <div className="flex items-baseline gap-2.5">
                  <h2 className="text-[18px] font-semibold text-[var(--ink)]">Snapshots</h2>
                  <span className="text-[13px] text-[var(--ink-muted)] tabular">
                    {backups.length} {backups.length === 1 ? "backup" : "backups"}
                  </span>
                </div>

                <div className="overflow-hidden rounded-[12px] border border-[var(--line)] bg-[var(--bg-surface)]">
                  {backups.length === 0 ? (
                    <p className="p-6 text-[13.5px] text-[var(--ink-muted)]">
                      No backups saved yet.
                    </p>
                  ) : (
                    <>
                      {/* Desktop & tablet table */}
                      <table className="hidden w-full text-left text-[13.5px] sm:table">
                        <thead className="border-b border-[var(--line)] bg-[var(--bg-subtle)]/40 text-[13px] font-medium text-[var(--ink-secondary)]">
                          <tr>
                            <th className="px-5 py-3">Backup</th>
                            <th className="px-5 py-3">Created</th>
                            <th className="px-5 py-3">Type</th>
                            <th className="px-5 py-3 text-right">Size</th>
                          </tr>
                        </thead>
                        <tbody className="divide-y divide-[var(--line)]">
                          {backups.slice(0, 12).map((b) => {
                            const meta = classifyBackup(b.filename);
                            return (
                              <tr key={b.filename} className="min-h-16">
                                <td className="max-w-[340px] px-5 py-3.5">
                                  <p className="font-semibold text-[var(--ink)]">{meta.label}</p>
                                  <p className="mt-0.5 truncate text-[12px] text-[var(--ink-muted)]">
                                    {b.filename}
                                  </p>
                                </td>
                                <td className="whitespace-nowrap px-5 py-3.5 text-[var(--ink-secondary)]">
                                  {formatBackupDate(b.modifiedMs)}
                                </td>
                                <td className="whitespace-nowrap px-5 py-3.5">
                                  <span className="inline-flex items-center rounded-[6px] border border-[var(--line)] bg-[var(--bg-subtle)]/70 px-2.5 py-0.5 text-[12px] font-medium text-[var(--ink-secondary)]">
                                    {meta.type}
                                  </span>
                                </td>
                                <td className="whitespace-nowrap px-5 py-3.5 text-right font-medium text-[var(--ink)] tabular">
                                  {formatBytes(b.sizeBytes)}
                                </td>
                              </tr>
                            );
                          })}
                        </tbody>
                      </table>

                      {/* Mobile stacked rows */}
                      <div className="divide-y divide-[var(--line)] sm:hidden">
                        {backups.slice(0, 12).map((b) => {
                          const meta = classifyBackup(b.filename);
                          return (
                            <div key={b.filename} className="flex items-start justify-between gap-3 px-4 py-3.5">
                              <div className="min-w-0">
                                <p className="text-[14px] font-semibold text-[var(--ink)]">{meta.label}</p>
                                <p className="mt-0.5 truncate text-[12px] text-[var(--ink-muted)]">
                                  {b.filename}
                                </p>
                                <p className="mt-1 text-[12px] text-[var(--ink-secondary)]">
                                  {meta.type} · {formatBackupDate(b.modifiedMs)}
                                </p>
                              </div>
                              <span className="shrink-0 text-[13px] font-medium text-[var(--ink)] tabular">
                                {formatBytes(b.sizeBytes)}
                              </span>
                            </div>
                          );
                        })}
                      </div>
                    </>
                  )}
                </div>
              </section>
            </div>
          )}

          {tab === "settings" && (
            <div className="max-w-[720px] space-y-6">
              <div>
                <h1 className="page-title">Settings</h1>
                <p className="mt-1 text-[13px] text-[var(--ink-muted)]">
                  Appearance, updates, and support.
                </p>
              </div>

              {hasUpdate && (
                <section aria-label="Update available">
                  {webChanged === true ? (
                    <button
                      type="button"
                      onClick={() => {
                        if (window.confirm("Refresh Kinsena to update? Unsaved changes will be lost.")) {
                          window.location.reload();
                        }
                      }}
                      className="flex w-full items-center gap-3.5 rounded-[14px] border border-[var(--line)] bg-[var(--bg-surface)] px-5 py-4 text-left transition-colors hover:bg-[var(--bg-subtle)]"
                    >
                      <span
                        aria-hidden="true"
                        className="h-2.5 w-2.5 shrink-0 rounded-full bg-[var(--accent)]"
                      />
                      <span className="min-w-0 flex-1">
                        <span className="block text-[14.5px] font-semibold text-[var(--ink)]">
                          Update to latest version
                        </span>
                        <span className="mt-0.5 block text-[13px] text-[var(--ink-muted)]">
                          {release && release.order > 0
                            ? `Version ${release.tag.replace(/^v/, "")} available · Refresh to update`
                            : "Refresh to update"}
                        </span>
                      </span>
                      <RefreshCw className="h-4 w-4 shrink-0 text-[var(--ink-secondary)]" strokeWidth={2} aria-hidden="true" />
                    </button>
                  ) : releaseUrl && release ? (
                    <a
                      href={releaseUrl}
                      target="_blank"
                      rel="noreferrer"
                      className="flex w-full items-center gap-3.5 rounded-[14px] border border-[var(--line)] bg-[var(--bg-surface)] px-5 py-4 text-left transition-colors hover:bg-[var(--bg-subtle)]"
                    >
                      <span
                        aria-hidden="true"
                        className="h-2.5 w-2.5 shrink-0 rounded-full bg-[var(--accent)]"
                      />
                      <span className="min-w-0 flex-1">
                        <span className="block text-[14.5px] font-semibold text-[var(--ink)]">
                          Update to latest version
                        </span>
                        <span className="mt-0.5 block text-[13px] text-[var(--ink-muted)]">
                          Version {release.tag.replace(/^v/, "")} available
                        </span>
                      </span>
                      <ArrowUpRight className="h-4 w-4 shrink-0 text-[var(--ink-secondary)]" strokeWidth={2} aria-hidden="true" />
                    </a>
                  ) : null}
                </section>
              )}

              <div className="surface-card flex items-center justify-between gap-4 px-5 py-4">
                <p className="text-[14px] font-semibold text-[var(--ink)]">Theme</p>
                {mounted && (
                  <div className="flex items-center gap-0.5 rounded-full bg-[var(--bg-subtle)] p-1">
                    {(
                      [
                        { id: "system", icon: Monitor, label: "System" },
                        { id: "light", icon: Sun, label: "Light" },
                        { id: "dark", icon: Moon, label: "Dark" },
                      ] as const
                    ).map(({ id, icon: Icon, label }) => {
                      const active = theme === id;
                      return (
                        <button
                          key={id}
                          type="button"
                          onClick={() => setTheme(id)}
                          aria-label={label}
                          title={label}
                          aria-pressed={active}
                          className={cn(
                            "flex h-8 w-8 items-center justify-center rounded-full transition-colors",
                            active
                              ? "surface-card text-[var(--ink)]"
                              : "text-[var(--ink-muted)] hover:text-[var(--ink)]",
                          )}
                        >
                          <Icon className="h-4 w-4" strokeWidth={1.9} />
                        </button>
                      );
                    })}
                  </div>
                )}
              </div>

              <section className="space-y-2.5">
                <h2 className="px-1 text-[15px] font-bold text-[var(--ink)]">
                  Color palette{" "}
                  <span className="tabular ml-1 font-normal text-[var(--ink-muted)]">
                    {PALETTES.length}
                  </span>
                </h2>
                <button
                  type="button"
                  aria-haspopup="dialog"
                  aria-expanded={paletteSheetOpen}
                  aria-label={`Color palette: ${activePalette.personality}, ${activePalette.name}`}
                  onClick={() => setPaletteSheetOpen(true)}
                  className="surface-card flex w-full items-center justify-between gap-3 px-5 py-4 text-left transition-colors hover:bg-[var(--bg-subtle)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)]"
                >
                  <span className="flex min-w-0 items-center gap-3">
                    <span
                      className="flex h-10 w-10 shrink-0 items-center justify-center rounded-[12px] shadow-xs"
                      style={{ background: activePalette.hero }}
                      aria-hidden="true"
                    >
                      <PaletteIcon name={activePalette.icon} color={activePalette.accent} className="h-6 w-6" />
                    </span>
                    <span className="min-w-0">
                      <span className="block truncate text-[14px] font-bold text-[var(--ink)]">
                        {activePalette.personality}
                      </span>
                      <span className="block truncate text-[12px] text-[var(--ink-muted)]">
                        {activePalette.name}
                      </span>
                    </span>
                  </span>
                  <span className="flex shrink-0 items-center gap-3">
                    <span className="flex items-center gap-1.5" aria-hidden="true">
                      <span
                        className="h-4 w-4 rounded-full ring-1 ring-inset ring-black/10 dark:ring-white/15"
                        style={{ background: activePalette.hero }}
                      />
                      <span
                        className="h-4 w-4 rounded-full ring-1 ring-inset ring-black/10 dark:ring-white/15"
                        style={{ background: activePalette.accent }}
                      />
                    </span>
                    <ChevronRight className="h-4 w-4 text-[var(--ink-muted)]" strokeWidth={2} aria-hidden="true" />
                  </span>
                </button>
              </section>

              <section aria-label="Support" className="space-y-2.5">
                <div className="flex items-center justify-between gap-2 px-1">
                  <h2 className="text-[13px] font-medium text-[var(--ink-muted)]">
                    Support
                  </h2>
                  <button
                    type="button"
                    disabled={checking}
                    onClick={() => void checkUpdates(true)}
                    className="text-[12.5px] font-medium text-[var(--ink-secondary)] transition-colors hover:text-[var(--ink)] disabled:opacity-50"
                  >
                    {checking ? "Checking..." : "Check for updates"}
                  </button>
                </div>
                <div className="overflow-hidden rounded-[14px] border border-[var(--line)] bg-[var(--bg-surface)] divide-y divide-[var(--line)]">
                  {[
                    { label: "What's new", href: releases },
                    { label: "GitHub repository", href: "https://github.com/raquezha/kinsena" },
                    { label: "Report an issue", href: "https://github.com/raquezha/kinsena/issues" },
                    { label: "License", href: "https://github.com/raquezha/kinsena/blob/main/LICENSE" },
                  ].map((item) => (
                    <a
                      key={item.label}
                      href={item.href}
                      target="_blank"
                      rel="noreferrer"
                      className="flex min-h-[52px] items-center justify-between gap-3 px-5 py-3 text-[14px] font-medium text-[var(--ink)] transition-colors hover:bg-[var(--bg-subtle)]"
                    >
                      <span>{item.label}</span>
                      <ArrowUpRight className="h-4 w-4 shrink-0 text-[var(--ink-muted)]" strokeWidth={1.9} aria-hidden="true" />
                    </a>
                  ))}
                </div>
                <p role="status" className="px-1 text-[12px] text-[var(--ink-muted)]">
                  {webChanged === null || release === null
                    ? "Unable to check for updates right now."
                    : hasUpdate
                      ? `Update available${checkedAt ? ` · Checked ${checkedAt}` : ""}`
                      : release && release.order < 0
                        ? `Ahead of latest release${checkedAt ? ` · Checked ${checkedAt}` : ""}`
                        : checkedAt
                          ? `Up to date · Checked ${checkedAt}`
                          : "Checks GitHub releases automatically once per day."}
                </p>
              </section>

              <footer className="flex flex-col items-center py-10 text-center">
                <BrandLogo size={52} />
                <p className="mt-3.5 font-display text-[17px] font-bold tracking-[-0.02em] text-[var(--ink)]">
                  Kinsena
                </p>
                <p className="mt-1 text-[13px] text-[var(--ink-muted)] tabular">
                  Version {info?.version ?? "unknown"}
                </p>
                <p className="mt-1 text-[12px] text-[var(--ink-muted)]">
                  Self-hosted · Open source
                </p>
              </footer>

              <ResponsiveSheet
                open={paletteSheetOpen}
                onOpenChange={setPaletteSheetOpen}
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
                        <PaletteIcon name={p.icon} color={p.accent} className="h-[22px] w-[22px] sm:h-6 sm:w-6" />
                      </button>
                    );
                  })}
                </div>
              </ResponsiveSheet>
            </div>
          )}
        </main>

        {/* Soft fade scrim under mobile floating dock */}
        <div
          aria-hidden="true"
          className="pointer-events-none fixed inset-x-0 bottom-0 z-20 h-24 bg-gradient-to-t from-[var(--bg-canvas)] via-[var(--bg-canvas)]/85 to-transparent lg:hidden"
        />

        {/* Mobile and tablet floating bottom dock (5 icons only, theme accent active) */}
        <nav
          aria-label="Admin navigation"
          className="surface-dock fixed inset-x-3 bottom-[max(14px,calc(env(safe-area-inset-bottom)+8px))] z-30 mx-auto grid h-14 max-w-[300px] grid-cols-5 items-center rounded-full p-1.5 text-[var(--ink-secondary)] lg:hidden"
        >
          {NAV_ITEMS.map(({ id, label, icon: Icon }) => {
            const active = tab === id;
            return (
              <button
                key={id}
                type="button"
                onClick={() => selectTab(id)}
                aria-label={label}
                title={label}
                aria-current={active ? "page" : undefined}
                className={cn(
                  "flex h-11 min-w-0 items-center justify-center rounded-full transition-colors duration-150",
                  active && "bg-[var(--bg-subtle)] text-[var(--accent)]",
                )}
              >
                <Icon className="size-5" strokeWidth={active ? 2.2 : 1.85} />
              </button>
            );
          })}
        </nav>

        <ResponsiveSheet
          open={serverSheet === "name"}
          onOpenChange={(open) => {
            if (!open) setServerSheet(null);
          }}
          title="Server name"
          description="Shown on the sign-in screen and header."
        >
          <form onSubmit={(e) => void saveServerField(e, "name")} className="space-y-4">
            <label className="block space-y-1.5 text-[13px] font-medium text-[var(--ink-secondary)]">
              <span>Display name</span>
              <input
                type="text"
                required
                maxLength={64}
                value={draftServerName}
                onChange={(e) => {
                  setDraftServerName(e.target.value);
                  setServerSheetError("");
                }}
                className={field}
              />
            </label>
            {settings && (
              <p className="text-[12.5px] text-[var(--ink-muted)]">
                Current setting: {settings.serverName}
              </p>
            )}
            {serverSheetError && (
              <p role="alert" className="text-[13px] text-[var(--danger)]">
                {serverSheetError}
              </p>
            )}
            <div className="flex items-center justify-end gap-2.5 pt-2">
              <button
                type="button"
                onClick={() => setServerSheet(null)}
                className="inline-flex h-10 items-center rounded-[8px] border border-[var(--line)] px-4 text-[13.5px] font-medium text-[var(--ink-secondary)] hover:bg-[var(--bg-subtle)]"
              >
                Cancel
              </button>
              <button
                type="submit"
                disabled={
                  serverSheetBusy ||
                  !settings ||
                  !draftServerName.trim() ||
                  draftServerName.trim() === settings.serverName
                }
                className="inline-flex h-10 items-center rounded-[8px] bg-[var(--accent)] px-4 text-[13.5px] font-semibold text-[var(--accent-ink)] disabled:opacity-50"
              >
                {serverSheetBusy ? "Saving..." : "Save changes"}
              </button>
            </div>
          </form>
        </ResponsiveSheet>

        <ResponsiveSheet
          open={serverSheet === "currency"}
          onOpenChange={(open) => {
            if (!open) setServerSheet(null);
          }}
          title="Default currency"
          description="Applies when initializing new user workspaces. Existing accounts keep their currency."
        >
          <form onSubmit={(e) => void saveServerField(e, "currency")} className="space-y-4">
            <label className="block space-y-1.5 text-[13px] font-medium text-[var(--ink-secondary)]">
              <span>Currency</span>
              <Select
                value={draftCurrency}
                onChange={(e) => {
                  setDraftCurrency(e.target.value);
                  setServerSheetError("");
                }}
                className="h-11 rounded-[10px] text-[14px]"
              >
                {CURRENCIES.map((c) => (
                  <option key={c} value={c}>
                    {c}
                  </option>
                ))}
              </Select>
            </label>
            {settings && (
              <p className="text-[12.5px] text-[var(--ink-muted)]">
                Current setting: {settings.defaultCurrency}
              </p>
            )}
            {serverSheetError && (
              <p role="alert" className="text-[13px] text-[var(--danger)]">
                {serverSheetError}
              </p>
            )}
            <div className="flex items-center justify-end gap-2.5 pt-2">
              <button
                type="button"
                onClick={() => setServerSheet(null)}
                className="inline-flex h-10 items-center rounded-[8px] border border-[var(--line)] px-4 text-[13.5px] font-medium text-[var(--ink-secondary)] hover:bg-[var(--bg-subtle)]"
              >
                Cancel
              </button>
              <button
                type="submit"
                disabled={
                  serverSheetBusy ||
                  !settings ||
                  draftCurrency === settings.defaultCurrency
                }
                className="inline-flex h-10 items-center rounded-[8px] bg-[var(--accent)] px-4 text-[13.5px] font-semibold text-[var(--accent-ink)] disabled:opacity-50"
              >
                {serverSheetBusy ? "Saving..." : "Save changes"}
              </button>
            </div>
          </form>
        </ResponsiveSheet>

        <ResponsiveSheet
          open={securitySheet === "password"}
          onOpenChange={(open) => {
            if (!open) setSecuritySheet(null);
          }}
          title="Admin password"
          description="Updating the admin password signs out other admin sessions."
        >
          <form onSubmit={(e) => void changePassword(e)} className="space-y-4">
            <label className="block space-y-1.5 text-[13px] font-medium text-[var(--ink-secondary)]">
              <span>Current password</span>
              <input
                type="password"
                required
                autoComplete="current-password"
                value={currentPassword}
                onChange={(e) => setCurrentPassword(e.target.value)}
                className={field}
              />
            </label>
            <label className="block space-y-1.5 text-[13px] font-medium text-[var(--ink-secondary)]">
              <span>New password</span>
              <input
                type="password"
                required
                minLength={8}
                autoComplete="new-password"
                value={newPassword}
                onChange={(e) => setNewPassword(e.target.value)}
                placeholder="At least 8 characters"
                className={field}
              />
            </label>
            {pwError && (
              <p role="alert" className="text-[13px] text-[var(--danger)]">
                {pwError}
              </p>
            )}
            <div className="flex items-center justify-end gap-2.5 pt-2">
              <button
                type="button"
                onClick={() => setSecuritySheet(null)}
                className="inline-flex h-10 items-center rounded-[8px] border border-[var(--line)] px-4 text-[13.5px] font-medium text-[var(--ink-secondary)] hover:bg-[var(--bg-subtle)]"
              >
                Cancel
              </button>
              <button
                type="submit"
                disabled={pwBusy || !currentPassword || newPassword.length < 8}
                className="inline-flex h-10 items-center rounded-[8px] bg-[var(--accent)] px-4 text-[13.5px] font-semibold text-[var(--accent-ink)] disabled:opacity-50"
              >
                {pwBusy ? "Updating..." : "Save changes"}
              </button>
            </div>
          </form>
        </ResponsiveSheet>

        <ResponsiveSheet
          open={securitySheet === "sessionTtl"}
          onOpenChange={(open) => {
            if (!open) setSecuritySheet(null);
          }}
          title="Session lifetime"
          description="Applies only to newly created sessions. Existing sessions keep their expiration."
        >
          <form onSubmit={(e) => void saveSessionPolicy(e, "sessionTtl")} className="space-y-4">
            <label className="block space-y-1.5 text-[13px] font-medium text-[var(--ink-secondary)]">
              <span>Days before expiry</span>
              <input
                type="number"
                min={1}
                max={365}
                required
                value={draftSessionTtl}
                onChange={(e) => {
                  setDraftSessionTtl(e.target.value);
                  setPolicyError("");
                }}
                className={cn(field, "tabular")}
              />
            </label>
            {settings && (
              <p className="text-[12.5px] text-[var(--ink-muted)] tabular">
                Current setting: {settings.sessionTtlDays}{" "}
                {settings.sessionTtlDays === 1 ? "day" : "days"}
              </p>
            )}
            {policyError && (
              <p role="alert" className="text-[13px] text-[var(--danger)]">
                {policyError}
              </p>
            )}
            <div className="flex items-center justify-end gap-2.5 pt-2">
              <button
                type="button"
                onClick={() => setSecuritySheet(null)}
                className="inline-flex h-10 items-center rounded-[8px] border border-[var(--line)] px-4 text-[13.5px] font-medium text-[var(--ink-secondary)] hover:bg-[var(--bg-subtle)]"
              >
                Cancel
              </button>
              <button
                type="submit"
                disabled={
                  policyBusy ||
                  !settings ||
                  Number(draftSessionTtl) === settings.sessionTtlDays ||
                  !draftSessionTtl.trim()
                }
                className="inline-flex h-10 items-center rounded-[8px] bg-[var(--accent)] px-4 text-[13.5px] font-semibold text-[var(--accent-ink)] disabled:opacity-50"
              >
                {policyBusy ? "Saving..." : "Save changes"}
              </button>
            </div>
          </form>
        </ResponsiveSheet>

        <ResponsiveSheet
          open={securitySheet === "maxFailed"}
          onOpenChange={(open) => {
            if (!open) setSecuritySheet(null);
          }}
          title="Failed sign-in limit"
          description="Takes effect immediately for new sign-in attempts."
        >
          <form onSubmit={(e) => void saveSessionPolicy(e, "maxFailed")} className="space-y-4">
            <label className="block space-y-1.5 text-[13px] font-medium text-[var(--ink-secondary)]">
              <span>Maximum attempts</span>
              <input
                type="number"
                min={3}
                max={100}
                required
                value={draftMaxFailed}
                onChange={(e) => {
                  setDraftMaxFailed(e.target.value);
                  setPolicyError("");
                }}
                className={cn(field, "tabular")}
              />
            </label>
            {settings && (
              <p className="text-[12.5px] text-[var(--ink-muted)] tabular">
                Current setting: {settings.maxFailedLogins} attempts
              </p>
            )}
            {policyError && (
              <p role="alert" className="text-[13px] text-[var(--danger)]">
                {policyError}
              </p>
            )}
            <div className="flex items-center justify-end gap-2.5 pt-2">
              <button
                type="button"
                onClick={() => setSecuritySheet(null)}
                className="inline-flex h-10 items-center rounded-[8px] border border-[var(--line)] px-4 text-[13.5px] font-medium text-[var(--ink-secondary)] hover:bg-[var(--bg-subtle)]"
              >
                Cancel
              </button>
              <button
                type="submit"
                disabled={
                  policyBusy ||
                  !settings ||
                  Number(draftMaxFailed) === settings.maxFailedLogins ||
                  !draftMaxFailed.trim()
                }
                className="inline-flex h-10 items-center rounded-[8px] bg-[var(--accent)] px-4 text-[13.5px] font-semibold text-[var(--accent-ink)] disabled:opacity-50"
              >
                {policyBusy ? "Saving..." : "Save changes"}
              </button>
            </div>
          </form>
        </ResponsiveSheet>

        <Dialog.Root
          open={securitySheet === "revokeConfirm"}
          onOpenChange={(open) => {
            if (!open) setSecuritySheet(null);
          }}
        >
          <Dialog.Portal>
            <Dialog.Overlay className="fixed inset-0 z-50 bg-black/45 backdrop-blur-[2px]" />
            <Dialog.Content className="fixed top-1/2 left-1/2 z-50 w-[calc(100%-32px)] max-w-[420px] -translate-x-1/2 -translate-y-1/2 rounded-[16px] border border-[var(--line)] bg-[var(--bg-surface)] p-6 shadow-2xl focus:outline-none">
              <Dialog.Title className="text-[17px] font-semibold text-[var(--ink)]">
                Sign out all users?
              </Dialog.Title>
              <Dialog.Description className="mt-2 text-[13.5px] leading-relaxed text-[var(--ink-secondary)]">
                All regular and demo users will be signed out of their active sessions and will need
                to sign in again. Your current admin session stays active. This action cannot be
                undone.
              </Dialog.Description>
              <div className="mt-6 flex items-center justify-end gap-2.5">
                <button
                  type="button"
                  onClick={() => setSecuritySheet(null)}
                  className="inline-flex h-10 items-center rounded-[8px] border border-[var(--line)] px-4 text-[13.5px] font-medium text-[var(--ink-secondary)] hover:bg-[var(--bg-subtle)]"
                >
                  Cancel
                </button>
                <button
                  type="button"
                  disabled={revokeBusy}
                  onClick={() => void revokeAllUsers()}
                  className="inline-flex h-10 items-center rounded-[8px] bg-[var(--danger)] px-4 text-[13.5px] font-semibold text-white disabled:opacity-50"
                >
                  {revokeBusy ? "Signing out..." : "Sign out all users"}
                </button>
              </div>
            </Dialog.Content>
          </Dialog.Portal>
        </Dialog.Root>
      </div>
    </div>
  );
}
