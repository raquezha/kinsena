"use client";

import { useCallback, useEffect, useState, type FormEvent } from "react";
import { ChevronRight, Plus, UserRound } from "lucide-react";
import { ResponsiveSheet } from "./responsive-sheet";
import { api, ApiError } from "@/lib/api";

type User = { id: number; username: string; role: string; enabled: boolean };

function generatePassphrase(length = 20): string {
  const alphabet = "ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";
  const bytes = new Uint8Array(length);
  crypto.getRandomValues(bytes);
  return Array.from(bytes, (b) => alphabet[b % alphabet.length]).join("");
}

export function UserManagement() {
  const [users, setUsers] = useState<User[] | null>(null);
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [role, setRole] = useState("user");
  const [resetUser, setResetUser] = useState<User | null>(null);
  const [newPassword, setNewPassword] = useState("");
  const [rotatedInfo, setRotatedInfo] = useState<{ username: string; password: string } | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const [selected, select] = useState<User | "create" | null>(null);
  function close() {
    select(null);
    setUsername("");
    setPassword("");
    setRole("user");
    setNewPassword("");
    setResetUser(null);
    setRotatedInfo(null);
    setError("");
  }

  const load = useCallback(async () => {
    try {
      setUsers(await api.get<User[]>("/api/v1/users"));
    } catch (err) {
      if (!(err instanceof ApiError && err.status === 403)) {
        setError("Could not load users.");
      }
    }
  }, []);

  useEffect(() => {
    let active = true;
    api
      .get<User[]>("/api/v1/users")
      .then((data) => {
        if (active) setUsers(data);
      })
      .catch((err: unknown) => {
        if (active && !(err instanceof ApiError && err.status === 403)) {
          setError("Could not load users.");
        }
      });
    return () => {
      active = false;
    };
  }, []);

  async function create(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError("");
    setRotatedInfo(null);
    try {
      await api.post("/api/v1/users", { username, password, role });
      setUsername("");
      setPassword("");
      close();
      await load();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not create user.");
    } finally {
      setBusy(false);
    }
  }

  async function setEnabled(user: User) {
    if (user.enabled && !window.confirm(`Disable ${user.username} and sign out their sessions?`)) return;
    setError("");
    setBusy(true);
    try {
      await api.patch(`/api/v1/users/${user.id}`, { enabled: !user.enabled });
      close();
      await load();
    } catch {
      setError("Could not update the account.");
    } finally {
      setBusy(false);
    }
  }

  async function deleteUser(user: User) {
    if (!window.confirm(`Permanently delete ${user.username}? Their sessions will be removed.`)) return;
    setError("");
    setBusy(true);
    try {
      await api.del(`/api/v1/users/${user.id}?permanent=true`);
      close();
      await load();
    } catch {
      setError("Could not delete the account.");
    } finally {
      setBusy(false);
    }
  }

  async function rotatePassword(user: User) {
    if (!window.confirm(`Generate a new password for ${user.username}? Their sessions will be signed out.`)) return;
    setError("");
    setBusy(true);
    try {
      const generated = generatePassphrase(20);
      await api.put(`/api/v1/users/${user.id}/password`, { password: generated });
      setRotatedInfo({ username: user.username, password: generated });
      setResetUser(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not rotate password.");
    } finally {
      setBusy(false);
    }
  }

  async function changePassword(event: FormEvent) {
    event.preventDefault();
    if (!resetUser) return;
    setError("");
    setBusy(true);
    setRotatedInfo(null);
    try {
      await api.put(`/api/v1/users/${resetUser.id}/password`, { password: newPassword });
      close();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not reset password.");
    } finally {
      setBusy(false);
    }
  }

  if (!users) return error ? <p role="alert">{error}</p> : <p role="status">Loading users…</p>;
  const field = "h-11 w-full rounded-[12px] bg-[var(--bg-subtle)] px-3.5 text-base text-[var(--ink)] focus:ring-2 focus:ring-[var(--accent)] focus:outline-none";

  const user = selected === "create" ? null : selected;
  const action = "flex min-h-12 w-full items-center justify-between rounded-xl px-3 text-left font-medium hover:bg-[var(--bg-subtle)]";
  const roleLabel = (u: User) => u.role === "demo" ? "Demo" : "Private user";

  return (
    <section className="space-y-3">
      <div className="flex items-center justify-between px-1">
        <h2 className="text-lg font-semibold">Users</h2>
        <button type="button" disabled={busy} onClick={() => select("create")}
          className="flex min-h-11 items-center gap-1 rounded-full bg-[var(--accent)] px-4 text-sm font-semibold text-[var(--accent-ink)]">
          <Plus size={18} aria-hidden /> Add user
        </button>
      </div>
      {!selected && error && <p role="alert">{error}</p>}
      <div className="surface-card divide-y divide-[var(--line)]">
        {!users.length && <p className="p-5 text-[var(--ink-secondary)]">No users yet</p>}
        {users.map(u => (
          <button type="button" key={u.id} disabled={busy} onClick={() => select(u)}
            className="flex w-full items-center gap-3 first:rounded-t-2xl last:rounded-b-2xl px-4 py-4 text-left hover:bg-[var(--bg-subtle)] sm:px-5">
            <span className="grid size-11 shrink-0 place-items-center rounded-2xl bg-[var(--bg-subtle)] text-[var(--ink-secondary)]">
              <UserRound size={20} strokeWidth={1.8} aria-hidden />
            </span>
            <span className="min-w-0 flex-1">
              <span className="block truncate font-semibold">{u.username}</span>
              <span className="block text-sm text-[var(--ink-secondary)]">{roleLabel(u)}{!u.enabled && " · Disabled"}</span>
            </span>
            <ChevronRight className="shrink-0 text-[var(--ink-secondary)]" size={18} aria-hidden />
          </button>
        ))}
      </div>
      <ResponsiveSheet open={!!selected} onOpenChange={open => { if (!open && !busy) close(); }}
        title={user?.username ?? "Add user"} description={user ? roleLabel(user) : undefined}>
        {selected === "create" ? (
      <form onSubmit={create} className="space-y-5">
        <div className="grid gap-3 sm:grid-cols-2">
          <label className="block space-y-1.5 text-sm font-medium text-[var(--ink-secondary)]">
            <span>Username</span>
            <input
              className={field}
              required
              maxLength={64}
              value={username}
              onChange={(e) => setUsername(e.target.value)}
              autoComplete="off"
            />
          </label>
          <label className="block space-y-1.5 text-sm font-medium text-[var(--ink-secondary)]">
            <span>Password</span>
            <input
              className={field}
              required
              minLength={16}
              type="password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              autoComplete="new-password"
              placeholder="At least 16 characters"
            />
          </label>
        </div>
        <label className="block space-y-1.5 text-sm font-medium text-[var(--ink-secondary)]">
          <span>Account type</span>
          <select className={field} value={role} onChange={(e) => setRole(e.target.value)}>
            <option value="user">Private user</option>
            <option value="demo">Demo</option>
          </select>
        </label>
        {role === "demo" && <p>Demo data resets at sign-out.</p>}
        <button
          disabled={busy}
          className="min-h-11 rounded-full bg-[var(--accent)] px-5 text-base font-semibold text-[var(--accent-ink)] disabled:opacity-50"
        >
          {busy ? "Creating..." : "Create user"}
        </button>
      </form>
        ) : rotatedInfo ? (
          <div className="space-y-3">
            <p>Save this password before closing.</p>
            <code className="block select-all break-all">{rotatedInfo.password}</code>
            <button className={action} onClick={async () => {
              try { await navigator.clipboard.writeText(rotatedInfo.password); setError(""); }
              catch { setError("Select the password and copy it manually."); }
            }}>Copy password</button>
            <button className={action} onClick={close}>Done</button>
          </div>
        ) : resetUser ? (
          <form onSubmit={changePassword} className="space-y-3 rounded-[12px] bg-[var(--bg-subtle)] p-4">
            <label className="block space-y-1 text-sm font-medium text-[var(--ink-secondary)]">
              <span>New password</span>
              <input
                className="h-11 w-full rounded-[10px] bg-[var(--bg-surface)] px-3 text-base text-[var(--ink)] focus:ring-2 focus:ring-[var(--accent)] focus:outline-none"
                required
                minLength={16}
                type="password"
                value={newPassword}
                onChange={(e) => setNewPassword(e.target.value)}
                autoComplete="new-password"
              />
            </label>
            <p className="text-sm text-[var(--ink-muted)]">Their active sessions will be signed out.</p>
            <div className="flex gap-2">
              <button
                disabled={busy}
                className="min-h-11 rounded-full bg-[var(--accent)] px-4 text-sm font-semibold text-[var(--accent-ink)] disabled:opacity-50"
              >
                Save password
              </button>
              <button
                type="button"
                onClick={() => {
                  setResetUser(null);
                  setNewPassword("");
                }}
                className="min-h-11 rounded-full border border-[var(--line)] px-4 text-sm text-[var(--ink-secondary)]"
              >
                Cancel
              </button>
            </div>
          </form>
        ) : user && (
          <fieldset disabled={busy}>
            <button className={action} onClick={() => {setError(""); setResetUser(user);}}>Set password <ChevronRight size={18} aria-hidden /></button>
            <button className={action} onClick={() => void rotatePassword(user)}>Generate password</button>
            <button className={action} onClick={() => void setEnabled(user)}>{user.enabled ? "Disable" : "Enable"} account</button>
            <div className="mt-3 border-t border-[var(--line)] pt-3 text-[var(--danger)]">
              <button className={action} onClick={() => void deleteUser(user)}>Delete account</button>
            </div>
          </fieldset>
        )}
        {error && <p className="mt-3 text-[var(--danger)]" role="alert">{error}</p>}
      </ResponsiveSheet>
    </section>
  );
}
