"use client";

import * as Switch from "@radix-ui/react-switch";
import { LogOut, Shield } from "lucide-react";
import { useRouter } from "next/navigation";
import { type FormEvent, useCallback, useEffect, useState } from "react";
import { Select } from "@/components/ui-select";
import { UserManagement } from "@/components/user-management";
import { api, ApiError } from "@/lib/api";

interface ServerSettings {
  serverName: string;
  demoEnabled: boolean;
  registrationOpen: boolean;
  defaultCurrency: string;
}

interface AdminProfile {
  username: string;
  usingDefaultPassword?: boolean;
}

const CURRENCIES = ["PHP", "USD", "EUR", "GBP", "SGD", "JPY", "AUD", "CAD"];

export default function AdminPage() {
  const router = useRouter();
  const [settings, setSettings] = useState<ServerSettings | null>(null);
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

  const [loggingOut, setLoggingOut] = useState(false);

  const load = useCallback(async () => {
    try {
      const [srv, prof] = await Promise.all([
        api.get<ServerSettings>("/api/v1/admin/settings"),
        api.get<AdminProfile>("/api/v1/profile"),
      ]);
      setSettings(srv);
      setProfile(prof);
      setForbidden(false);
    } catch (err) {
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
    void load();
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
      setStatus("Server settings saved.");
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
    <div className="space-y-6">
      <header className="flex items-center justify-between gap-4">
        <div>
          <h1 className="page-title">Admin</h1>
          <p className="mt-1 text-[13px] text-[var(--ink-muted)]">
            Signed in as {profile?.username ?? "admin"}. Manage users, password, and server settings.
          </p>
        </div>
        <button
          type="button"
          disabled={loggingOut}
          onClick={() => void logout()}
          className="flex min-h-10 items-center gap-2 rounded-full bg-[var(--danger-soft)] px-4 text-[13px] font-semibold text-[var(--danger)] disabled:opacity-50"
        >
          <LogOut className="h-4 w-4" strokeWidth={1.9} />
          {loggingOut ? "Logging out..." : "Log out"}
        </button>
      </header>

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

      <UserManagement />

      {settings && (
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

          <div className="flex items-center justify-between gap-4 py-1">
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

          <div className="flex items-center justify-between gap-4 py-1">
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

          {error && <p role="alert" className="text-[13px] text-[var(--danger)]">{error}</p>}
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
    </div>
  );
}
