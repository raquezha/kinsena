"use client";

import { useCallback, useEffect, useState, type FormEvent } from "react";
import { api, ApiError } from "@/lib/api";

type User = { id: number; username: string; role: string; enabled: boolean };

export function UserManagement() {
  const [users, setUsers] = useState<User[] | null>(null);
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [role, setRole] = useState("user");
  const [resetUser, setResetUser] = useState<User | null>(null);
  const [newPassword, setNewPassword] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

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
    api.get<User[]>("/api/v1/users").then(data => {
      if (active) setUsers(data);
    }).catch((err: unknown) => {
      if (active && !(err instanceof ApiError && err.status === 403)) setError("Could not load users.");
    });
    return () => { active = false; };
  }, []);

  async function create(event: FormEvent) {
    event.preventDefault();
    setBusy(true); setError("");
    try {
      await api.post("/api/v1/users", { username, password, role });
      setUsername(""); setPassword("");
      await load();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not create user.");
    } finally { setBusy(false); }
  }
  async function setEnabled(user: User) {
    if (user.enabled && !window.confirm(`Disable ${user.username} and sign out their sessions?`)) return;
    setError("");
    try {
      await api.patch(`/api/v1/users/${user.id}`, { enabled: !user.enabled });
      await load();
    } catch { setError("Could not update the account."); }
  }
  async function deleteUser(user: User) {
    if (!window.confirm(`Permanently delete ${user.username}? Their sessions will be removed.`)) return;
    setError("");
    try {
      await api.del(`/api/v1/users/${user.id}?permanent=true`);
      await load();
    } catch { setError("Could not delete the account."); }
  }
  async function changePassword(event: FormEvent) {
    event.preventDefault();
    if (!resetUser) return;
    setError(""); setBusy(true);
    try {
      await api.put(`/api/v1/users/${resetUser.id}/password`, { password: newPassword });
      setNewPassword(""); setResetUser(null);
    } catch (err) { setError(err instanceof Error ? err.message : "Could not reset password."); }
    finally { setBusy(false); }
  }
  if (!users) return error ? <p role="alert">{error}</p> : null;
  const field = "w-full rounded-xl bg-[var(--bg-subtle)] px-3 py-2 text-[var(--ink)]";
  return (
    <section className="surface-card space-y-4 p-5">
      <div><h2 className="text-lg font-semibold">Users</h2><p className="text-sm text-[var(--ink-muted)]">Create sign-ins for people or a demo. Registration is closed.</p></div>
      {users.map(user => (
        <div key={user.id} className="flex flex-wrap items-center gap-3 border-b border-[var(--line-strong)] pb-3 text-sm">
          <div className="min-w-0 flex-1"><strong>{user.username}</strong><p className="text-[var(--ink-muted)]">{user.role} · {user.enabled ? "Active" : "Disabled"}</p></div>
          <button type="button" onClick={() => { setResetUser(user); setNewPassword(""); }} className="rounded-full border px-3 py-2">Reset password</button>
          <button type="button" onClick={() => void setEnabled(user)} className="rounded-full border px-3 py-2">{user.enabled ? "Disable" : "Enable"}</button>
          <button type="button" onClick={() => void deleteUser(user)} className="rounded-full border border-[var(--danger)] px-3 py-2 text-[var(--danger)]">Delete</button>
        </div>
      ))}
      {resetUser && <form onSubmit={changePassword} className="space-y-3 rounded-xl bg-[var(--bg-subtle)] p-3">
        <h3 className="font-semibold">Reset password for {resetUser.username}</h3>
        <label className="block text-sm">New password<input className={field} required minLength={16} type="password" value={newPassword} onChange={e => setNewPassword(e.target.value)} autoComplete="new-password" /></label>
        <p className="text-xs text-[var(--ink-muted)]">Their active sessions will be signed out.</p>
        <button disabled={busy} className="rounded-full border px-3 py-2 text-sm">Save password</button>{" "}
        <button type="button" onClick={() => { setResetUser(null); setNewPassword(""); }} className="rounded-full border px-3 py-2 text-sm">Cancel</button>
      </form>}
      <form onSubmit={create} className="space-y-3">
        <h3 className="font-semibold">Add user</h3>
        <label className="block text-sm">Username<input className={field} required maxLength={64} value={username} onChange={e => setUsername(e.target.value)} autoComplete="off" /></label>
        <label className="block text-sm">Password<input className={field} required minLength={16} type="password" value={password} onChange={e => setPassword(e.target.value)} autoComplete="new-password" /></label>
        <label className="block text-sm">Account type<select className={field} value={role} onChange={e => setRole(e.target.value)}><option value="user">Private user</option><option value="demo">Demo</option></select></label>
        <p className="text-xs text-[var(--ink-muted)]">Demo users start with fictional data in a separate session. Changes disappear when they sign out.</p>
        <button disabled={busy} className="min-h-11 rounded-full bg-[var(--ink)] px-5 py-2.5 text-sm font-semibold text-[var(--bg-canvas)] transition-transform active:scale-[0.98] focus-visible:ring-2 focus-visible:ring-[var(--accent)] focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--bg-surface)] focus-visible:outline-none disabled:opacity-50">{busy ? "Creating…" : "Create user"}</button>
      </form>
      {error && <p role="alert" className="text-sm text-[var(--danger)]">{error}</p>}
    </section>
  );
}
