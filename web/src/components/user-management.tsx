"use client";

import { useCallback, useEffect, useState, type FormEvent } from "react";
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
    try {
      await api.patch(`/api/v1/users/${user.id}`, { enabled: !user.enabled });
      await load();
    } catch {
      setError("Could not update the account.");
    }
  }

  async function deleteUser(user: User) {
    if (!window.confirm(`Permanently delete ${user.username}? Their sessions will be removed.`)) return;
    setError("");
    try {
      await api.del(`/api/v1/users/${user.id}?permanent=true`);
      await load();
    } catch {
      setError("Could not delete the account.");
    }
  }

  async function rotatePassword(user: User) {
    if (!window.confirm(`Generate a new password for ${user.username}? Their sessions will be signed out.`)) return;
    setError("");
    setBusy(true);
    const generated = generatePassphrase(20);
    try {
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
      setNewPassword("");
      setResetUser(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not reset password.");
    } finally {
      setBusy(false);
    }
  }

  if (!users) return error ? <p role="alert">{error}</p> : null;
  const field = "h-11 w-full rounded-[12px] bg-[var(--bg-subtle)] px-3.5 text-[14px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--accent)] focus:outline-none";

  return (
    <div className="space-y-5">
      <section className="surface-card space-y-4 p-5">
        <div>
          <h2 className="text-[15px] font-semibold text-[var(--ink)]">Users</h2>
          <p className="text-[12px] text-[var(--ink-muted)]">
            Manage sign-ins, rotate passwords, disable accounts, or remove users.
          </p>
        </div>

        {rotatedInfo && (
          <div className="space-y-1.5 rounded-[12px] bg-[var(--bg-subtle)] p-3.5 text-[13px]">
            <p className="font-medium text-[var(--ink)]">
              New password for {rotatedInfo.username} (shown once)
            </p>
            <div className="flex flex-wrap items-center gap-2">
              <code className="rounded bg-[var(--bg-surface)] px-2.5 py-1 text-[13px] text-[var(--ink)]">
                {rotatedInfo.password}
              </code>
              <button
                type="button"
                onClick={() => void navigator.clipboard?.writeText(rotatedInfo.password)}
                className="rounded-full bg-[var(--accent)] px-3 py-1 text-[12px] font-semibold text-[var(--accent-ink)]"
              >
                Copy
              </button>
              <button
                type="button"
                onClick={() => setRotatedInfo(null)}
                className="rounded-full border border-[var(--line)] px-3 py-1 text-[12px] text-[var(--ink-muted)]"
              >
                Dismiss
              </button>
            </div>
          </div>
        )}

        {users.length === 0 ? (
          <p className="text-[13px] text-[var(--ink-muted)]">No user accounts created yet.</p>
        ) : (
          <div className="divide-y divide-[var(--line)]">
            {users.map((user) => (
              <div
                key={user.id}
                className="flex flex-col gap-3 py-3 text-[13px] sm:flex-row sm:items-center sm:justify-between"
              >
                <div className="min-w-0">
                  <p className="truncate font-semibold text-[var(--ink)]">{user.username}</p>
                  <p className="text-[12px] text-[var(--ink-muted)]">
                    {user.role} · {user.enabled ? "Active" : "Disabled"}
                  </p>
                </div>
                <div className="flex flex-wrap gap-2">
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() => void rotatePassword(user)}
                    className="min-h-9 rounded-full bg-[var(--bg-subtle)] px-3 text-[12px] font-medium text-[var(--ink)] disabled:opacity-50"
                  >
                    Rotate password
                  </button>
                  <button
                    type="button"
                    onClick={() => {
                      setResetUser(user);
                      setNewPassword("");
                    }}
                    className="min-h-9 rounded-full border border-[var(--line)] px-3 text-[12px] font-medium text-[var(--ink-secondary)]"
                  >
                    Set password
                  </button>
                  <button
                    type="button"
                    onClick={() => void setEnabled(user)}
                    className="min-h-9 rounded-full border border-[var(--line)] px-3 text-[12px] font-medium text-[var(--ink-secondary)]"
                  >
                    {user.enabled ? "Disable" : "Enable"}
                  </button>
                  <button
                    type="button"
                    onClick={() => void deleteUser(user)}
                    className="min-h-9 rounded-full border border-[var(--danger)] px-3 text-[12px] font-medium text-[var(--danger)]"
                  >
                    Delete
                  </button>
                </div>
              </div>
            ))}
          </div>
        )}

        {resetUser && (
          <form onSubmit={changePassword} className="space-y-3 rounded-[12px] bg-[var(--bg-subtle)] p-4">
            <h3 className="text-[13px] font-semibold text-[var(--ink)]">
              Set password for {resetUser.username}
            </h3>
            <label className="block space-y-1 text-[12px] font-medium text-[var(--ink-secondary)]">
              <span>New password</span>
              <input
                className="h-10 w-full rounded-[10px] bg-[var(--bg-surface)] px-3 text-[14px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--accent)] focus:outline-none"
                required
                minLength={16}
                type="password"
                value={newPassword}
                onChange={(e) => setNewPassword(e.target.value)}
                autoComplete="new-password"
              />
            </label>
            <p className="text-[12px] text-[var(--ink-muted)]">Their active sessions will be signed out.</p>
            <div className="flex gap-2">
              <button
                disabled={busy}
                className="min-h-9 rounded-full bg-[var(--accent)] px-4 text-[12px] font-semibold text-[var(--accent-ink)] disabled:opacity-50"
              >
                Save password
              </button>
              <button
                type="button"
                onClick={() => {
                  setResetUser(null);
                  setNewPassword("");
                }}
                className="min-h-9 rounded-full border border-[var(--line)] px-4 text-[12px] text-[var(--ink-secondary)]"
              >
                Cancel
              </button>
            </div>
          </form>
        )}
      </section>

      <form onSubmit={create} className="surface-card space-y-4 p-5">
        <div>
          <h3 className="text-[15px] font-semibold text-[var(--ink)]">Add user</h3>
          <p className="text-[12px] text-[var(--ink-muted)]">
            Demo users start with fictional data in a separate session. Changes disappear when they sign out.
          </p>
        </div>
        <div className="grid gap-3 sm:grid-cols-2">
          <label className="block space-y-1.5 text-[13px] font-medium text-[var(--ink-secondary)]">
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
          <label className="block space-y-1.5 text-[13px] font-medium text-[var(--ink-secondary)]">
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
        <label className="block space-y-1.5 text-[13px] font-medium text-[var(--ink-secondary)]">
          <span>Account type</span>
          <select className={field} value={role} onChange={(e) => setRole(e.target.value)}>
            <option value="user">Private user</option>
            <option value="demo">Demo</option>
          </select>
        </label>
        {error && <p role="alert" className="text-[13px] text-[var(--danger)]">{error}</p>}
        <button
          disabled={busy}
          className="min-h-11 rounded-full bg-[var(--accent)] px-5 text-[14px] font-semibold text-[var(--accent-ink)] disabled:opacity-50"
        >
          {busy ? "Creating..." : "Create user"}
        </button>
      </form>
    </div>
  );
}
