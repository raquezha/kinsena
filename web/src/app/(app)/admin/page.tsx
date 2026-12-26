"use client";

import * as Switch from "@radix-ui/react-switch";
import { LogOut, Shield } from "lucide-react";
import { useRouter } from "next/navigation";
import { type FormEvent, useCallback, useEffect, useState } from "react";
import { Select } from "@/components/ui-select";
import { UserManagement } from "@/components/user-management";
import { api, ApiError } from "@/lib/api";
import { cn } from "@/lib/utils";

type AdminTab = "users" | "security" | "server" | "backups";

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
const TABS: { id: AdminTab; label: string }[] = [
  { id: "users", label: "Users" },
  { id: "security", label: "Security" },
  { id: "server", label: "Server" },
  { id: "backups", label: "Backups" },
];

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export default function AdminPage() {
  const router = useRouter();
  const [tab, setTab] = useState<AdminTab>("users");
  const [settings, setSettings] = useState<ServerSettings | null>(null);
  const [info, setInfo] = useState<ServerInfo | null>(null);
  const [backups, setBackups] = useState<BackupInfo[]>([]);
  const [profile, setProfile] = useState<AdminProfile | null>(null);
  const [forbidden, setForbidden] = useState(false);
  const [saving, setSaving] = useState(false);
  const [status, setStatus] = useState("");
  const [error, setError] = useState("");

  const [currentPassword, setCurrentPassword] = useState("");
  const [newPassword, setNewPassword] = useState("");
  const [pwBusy, setPwBusy] = useState(false);
  const [pwStatus, setPwStatus] = useState("");
  const [pwError, setPwError] = useState("");

  const [backupBusy, setBackupBusy] = useState(false);
  const [backupStatus, setBackupStatus] = useState("");
  const [revokeBusy, setRevokeBusy] = useState(false);
  const [revokeStatus, setRevokeStatus] = useState("");

  const [loggingOut, setLoggingOut] = useState(false);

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
    void Promise.resolve().then(() => { if (!controller.signal.aborted) return load(controller.signal); });
    return () => controller.abort();
  }, [load]);

  async function save(e: FormEvent) {
    e.preventDefault();
    if (!settings || saving) return;
    setSaving(true);
    setError("");
    setStatus("");
    try {
      const updated = await api.patch<ServerSettings>("/api/v1/admin/settings", settings);
      setSettings(updated);
      setStatus("Settings saved.");
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not save server settings.");
    } finally {
      setSaving(false);
    }
  }

  async function changePassword(e: FormEvent) {
    e.preventDefault();
    if (pwBusy) return;
    setPwBusy(true);
    setPwError("");
    setPwStatus("");
    try {
      await api.put("/api/v1/profile/password", { currentPassword, newPassword });
      setCurrentPassword("");
      setNewPassword("");
      setProfile((prev) => (prev ? { ...prev, usingDefaultPassword: false } : prev));
      setPwStatus("Password updated. Other admin sessions were signed out.");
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
    if (!window.confirm("Sign out all non-admin users and demo sessions now?")) return;
    setRevokeBusy(true);
    setRevokeStatus("");
    setError("");
    try {
      const res = await api.post<{ revoked: number }>("/api/v1/admin/sessions/revoke-all");
      setRevokeStatus(`Signed out ${res.revoked} session${res.revoked === 1 ? "" : "s"}.`);
      void load();
    } catch (err) {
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
      <div className="mx-auto max-w-[520px] py-16">
        <div className="surface-card flex flex-col items-center gap-3 px-6 py-10 text-center">
          <div className="flex h-11 w-11 items-center justify-center rounded-full bg-[var(--bg-subtle)] text-[var(--ink-muted)]">
            <Shield className="h-5 w-5" strokeWidth={1.9} />
          </div>
          <h1 className="text-[18px] font-semibold text-[var(--ink)]">Admin access required</h1>
          <p className="text-[13px] text-[var(--ink-muted)]">
            Only the server admin account can open this screen.
          </p>
          <button
            type="button"
            onClick={() => router.replace("/")}
            className="mt-2 min-h-10 rounded-full bg-[var(--bg-subtle)] px-5 text-[13px] font-semibold text-[var(--ink)]"
          >
            Back to Kinsena
          </button>
        </div>
      </div>
    );
  }

  return (
    <div className="space-y-5">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div className="min-w-0">
          <h1 className="page-title">Admin</h1>
          <p className="mt-1 text-[13px] text-[var(--ink-muted)]">
            Signed in as {profile?.username ?? "admin"}
            {profile?.usingDefaultPassword ? " (default password)" : ""}
          </p>
        </div>
        <button
          type="button"
          disabled={loggingOut}
          onClick={() => void logout()}
          className="flex min-h-10 shrink-0 items-center gap-2 rounded-full bg-[var(--danger-soft)] px-4 text-[13px] font-semibold text-[var(--danger)] disabled:opacity-50"
        >
          <LogOut className="h-4 w-4" strokeWidth={1.9} />
          {loggingOut ? "Logging out..." : "Log out"}
        </button>
      </header>

      <nav
        aria-label="Admin sections"
        className="inline-flex max-w-full gap-1 overflow-x-auto rounded-full bg-[var(--bg-surface)] p-1 ring-1 ring-[var(--line)]"
      >
        {TABS.map((item) => {
          const active = tab === item.id;
          return (
            <button
              key={item.id}
              type="button"
              onClick={() => {
                setTab(item.id);
                setError("");
                setStatus("");
              }}
              aria-current={active ? "page" : undefined}
              className={cn(
                "shrink-0 rounded-full px-4 py-2 text-[13px] font-semibold transition-colors",
                active
                  ? "bg-[var(--accent)] text-[var(--accent-ink)]"
                  : "text-[var(--ink-secondary)] hover:bg-[var(--bg-subtle)]",
              )}
            >
              {item.label}
            </button>
          );
        })}
      </nav>

      {error && <p role="alert" className="text-[13px] text-[var(--danger)]">{error}</p>}

      {tab === "users" && <UserManagement />}

      {tab === "security" && (
        <div className="space-y-5">
          <form onSubmit={(e) => void changePassword(e)} className="surface-card space-y-4 p-5">
            <div>
              <h2 className="text-[15px] font-semibold text-[var(--ink)]">Change password</h2>
              <p className="text-[12px] text-[var(--ink-muted)]">
                {profile?.usingDefaultPassword
                  ? "You are using the default password. Change it now."
                  : "Updating the admin password signs out other admin sessions."}
              </p>
            </div>

            <div className="grid gap-3 sm:grid-cols-2">
              <label className="block space-y-1.5 text-[13px] font-medium text-[var(--ink-secondary)]">
                <span>Current password</span>
                <input
                  type="password"
                  required
                  autoComplete="current-password"
                  value={currentPassword}
                  onChange={(e) => setCurrentPassword(e.target.value)}
                  className="h-11 w-full rounded-[12px] bg-[var(--bg-subtle)] px-3.5 text-[14px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--accent)] focus:outline-none"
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
                  className="h-11 w-full rounded-[12px] bg-[var(--bg-subtle)] px-3.5 text-[14px] text-[var(--ink)] placeholder:text-[var(--ink-muted)] focus:ring-2 focus:ring-[var(--accent)] focus:outline-none"
                />
              </label>
            </div>

            {pwError && <p role="alert" className="text-[13px] text-[var(--danger)]">{pwError}</p>}
            {pwStatus && <p role="status" className="text-[13px] text-[var(--positive)]">{pwStatus}</p>}

            <button
              type="submit"
              disabled={pwBusy}
              className="min-h-11 rounded-full bg-[var(--accent)] px-5 text-[14px] font-semibold text-[var(--accent-ink)] disabled:opacity-50"
            >
              {pwBusy ? "Updating..." : "Update password"}
            </button>
          </form>

          {settings && (
            <form onSubmit={(e) => void save(e)} className="surface-card space-y-4 p-5">
              <div>
                <h2 className="text-[15px] font-semibold text-[var(--ink)]">Sessions & sign-in limits</h2>
                <p className="text-[12px] text-[var(--ink-muted)]">
                  Control how long sessions last and when failed sign-ins lock out.
                </p>
              </div>
              <div className="grid gap-3 sm:grid-cols-3">
                <label className="block space-y-1.5 text-[13px] font-medium text-[var(--ink-secondary)]">
                  <span>Session days</span>
                  <input
                    type="number"
                    min={1}
                    max={365}
                    value={settings.sessionTtlDays}
                    onChange={(e) => setSettings({ ...settings, sessionTtlDays: Number(e.target.value) || 7 })}
                    className="h-11 w-full rounded-[12px] bg-[var(--bg-subtle)] px-3.5 tabular text-[14px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--accent)] focus:outline-none"
                  />
                </label>
                <label className="block space-y-1.5 text-[13px] font-medium text-[var(--ink-secondary)]">
                  <span>Max failed logins</span>
                  <input
                    type="number"
                    min={3}
                    max={100}
                    value={settings.maxFailedLogins}
                    onChange={(e) => setSettings({ ...settings, maxFailedLogins: Number(e.target.value) || 10 })}
                    className="h-11 w-full rounded-[12px] bg-[var(--bg-subtle)] px-3.5 tabular text-[14px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--accent)] focus:outline-none"
                  />
                </label>
                <label className="block space-y-1.5 text-[13px] font-medium text-[var(--ink-secondary)]">
                  <span>Max demo sessions</span>
                  <input
                    type="number"
                    min={1}
                    max={200}
                    value={settings.maxDemoSessions}
                    onChange={(e) => setSettings({ ...settings, maxDemoSessions: Number(e.target.value) || 32 })}
                    className="h-11 w-full rounded-[12px] bg-[var(--bg-subtle)] px-3.5 tabular text-[14px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--accent)] focus:outline-none"
                  />
                </label>
              </div>
              {status && <p role="status" className="text-[13px] text-[var(--positive)]">{status}</p>}
              <div className="flex flex-wrap items-center gap-3">
                <button
                  type="submit"
                  disabled={saving}
                  className="min-h-11 rounded-full bg-[var(--accent)] px-5 text-[14px] font-semibold text-[var(--accent-ink)] disabled:opacity-50"
                >
                  {saving ? "Saving..." : "Save security settings"}
                </button>
                <button
                  type="button"
                  disabled={revokeBusy}
                  onClick={() => void revokeAllUsers()}
                  className="min-h-11 rounded-full bg-[var(--danger-soft)] px-5 text-[14px] font-semibold text-[var(--danger)] disabled:opacity-50"
                >
                  {revokeBusy ? "Signing out..." : "Sign out all users"}
                </button>
                {revokeStatus && <span role="status" className="text-[13px] text-[var(--ink-muted)]">{revokeStatus}</span>}
              </div>
            </form>
          )}
        </div>
      )}

      {tab === "server" && settings && (
        <form onSubmit={(e) => void save(e)} className="surface-card space-y-5 p-5">
          <div>
            <h2 className="text-[15px] font-semibold text-[var(--ink)]">Server settings</h2>
            <p className="text-[12px] text-[var(--ink-muted)]">
              Changes apply to this Kinsena server immediately.
            </p>
          </div>

          <label className="block space-y-1.5 text-[13px] font-medium text-[var(--ink-secondary)]">
            <span>Server name</span>
            <input
              required
              maxLength={64}
              value={settings.serverName}
              onChange={(e) => setSettings({ ...settings, serverName: e.target.value })}
              className="h-11 w-full rounded-[12px] bg-[var(--bg-subtle)] px-3.5 text-[14px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--accent)] focus:outline-none"
            />
          </label>

          <label className="block space-y-1.5 text-[13px] font-medium text-[var(--ink-secondary)]">
            <span>Default currency</span>
            <Select
              value={settings.defaultCurrency}
              onChange={(e) => setSettings({ ...settings, defaultCurrency: e.target.value })}
              className="h-11 text-[14px]"
            >
              {CURRENCIES.map((c) => (
                <option key={c} value={c}>{c}</option>
              ))}
            </Select>
          </label>

          <div className="divide-y divide-[var(--line)]">
            <div className="flex items-center justify-between gap-4 py-3">
              <div>
                <p className="text-[14px] font-medium text-[var(--ink)]">Demo access</p>
                <p className="text-[12px] text-[var(--ink-muted)]">
                  Allow demo logins with isolated temporary data.
                </p>
              </div>
              <Switch.Root
                checked={settings.demoEnabled}
                onCheckedChange={(v) => setSettings({ ...settings, demoEnabled: v })}
                className="relative h-7 w-12 shrink-0 rounded-full bg-[var(--bg-subtle)] transition-colors data-[state=checked]:bg-[var(--accent)]"
              >
                <Switch.Thumb className="block h-5 w-5 translate-x-1 rounded-full bg-[var(--bg-surface)] shadow transition-transform data-[state=checked]:translate-x-6" />
              </Switch.Root>
            </div>

            <div className="flex items-center justify-between gap-4 py-3">
              <div>
                <p className="text-[14px] font-medium text-[var(--ink)]">Open registration</p>
                <p className="text-[12px] text-[var(--ink-muted)]">
                  Keep off for private self-hosted servers.
                </p>
              </div>
              <Switch.Root
                checked={settings.registrationOpen}
                onCheckedChange={(v) => setSettings({ ...settings, registrationOpen: v })}
                className="relative h-7 w-12 shrink-0 rounded-full bg-[var(--bg-subtle)] transition-colors data-[state=checked]:bg-[var(--accent)]"
              >
                <Switch.Thumb className="block h-5 w-5 translate-x-1 rounded-full bg-[var(--bg-surface)] shadow transition-transform data-[state=checked]:translate-x-6" />
              </Switch.Root>
            </div>

            <div className="flex items-center justify-between gap-4 py-3">
              <div>
                <p className="text-[14px] font-medium text-[var(--ink)]">Maintenance mode</p>
                <p className="text-[12px] text-[var(--ink-muted)]">
                  Pause changes for regular users while Admin stays available.
                </p>
              </div>
              <Switch.Root
                checked={settings.maintenanceMode}
                onCheckedChange={(v) => setSettings({ ...settings, maintenanceMode: v })}
                className="relative h-7 w-12 shrink-0 rounded-full bg-[var(--bg-subtle)] transition-colors data-[state=checked]:bg-[var(--accent)]"
              >
                <Switch.Thumb className="block h-5 w-5 translate-x-1 rounded-full bg-[var(--bg-surface)] shadow transition-transform data-[state=checked]:translate-x-6" />
              </Switch.Root>
            </div>
          </div>

          {status && <p role="status" className="text-[13px] text-[var(--positive)]">{status}</p>}

          <button
            type="submit"
            disabled={saving}
            className="min-h-11 rounded-full bg-[var(--accent)] px-5 text-[14px] font-semibold text-[var(--accent-ink)] disabled:opacity-50"
          >
            {saving ? "Saving..." : "Save server settings"}
          </button>
        </form>
      )}

      {tab === "backups" && (
        <div className="space-y-5">
          {info && (
            <section aria-label="Server info" className="surface-card grid grid-cols-2 gap-4 p-5 sm:grid-cols-4">
              <div>
                <p className="text-[11px] font-semibold uppercase tracking-wide text-[var(--ink-muted)]">Version</p>
                <p className="mt-1 tabular text-[15px] font-semibold text-[var(--ink)]">v{info.version}</p>
              </div>
              <div>
                <p className="text-[11px] font-semibold uppercase tracking-wide text-[var(--ink-muted)]">Schema</p>
                <p className="mt-1 tabular text-[15px] font-semibold text-[var(--ink)]">v{info.schemaVersion}</p>
              </div>
              <div>
                <p className="text-[11px] font-semibold uppercase tracking-wide text-[var(--ink-muted)]">Database</p>
                <p className="mt-1 tabular text-[15px] font-semibold text-[var(--ink)]">{formatBytes(info.databaseSizeBytes)}</p>
              </div>
              <div>
                <p className="text-[11px] font-semibold uppercase tracking-wide text-[var(--ink-muted)]">Sessions</p>
                <p className="mt-1 tabular text-[15px] font-semibold text-[var(--ink)]">
                  {info.activeSessions} ({info.demoSessions} demo)
                </p>
              </div>
            </section>
          )}

          <section aria-label="Backups" className="surface-card space-y-4 p-5">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <h2 className="text-[15px] font-semibold text-[var(--ink)]">Database backups</h2>
                <p className="text-[12px] text-[var(--ink-muted)]">
                  Pre-migration snapshots are created automatically. Restore with the server CLI flag.
                </p>
              </div>
              <button
                type="button"
                disabled={backupBusy}
                onClick={() => void createBackupNow()}
                className="min-h-10 rounded-full bg-[var(--accent)] px-4 text-[13px] font-semibold text-[var(--accent-ink)] disabled:opacity-50"
              >
                {backupBusy ? "Creating..." : "Create backup"}
              </button>
            </div>

            {backupStatus && <p role="status" className="text-[13px] text-[var(--positive)]">{backupStatus}</p>}

            {backups.length === 0 ? (
              <p className="text-[13px] text-[var(--ink-muted)]">No backups saved yet.</p>
            ) : (
              <ul className="divide-y divide-[var(--line)]">
                {backups.slice(0, 12).map((b) => (
                  <li key={b.filename} className="flex items-center justify-between gap-3 py-2.5 text-[13px]">
                    <span className="min-w-0 truncate font-medium text-[var(--ink)]">{b.filename}</span>
                    <span className="shrink-0 tabular text-[var(--ink-muted)]">{formatBytes(b.sizeBytes)}</span>
                  </li>
                ))}
              </ul>
            )}
          </section>
        </div>
      )}
    </div>
  );
}
