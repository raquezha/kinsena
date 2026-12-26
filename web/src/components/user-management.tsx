"use client";

import { useCallback, useEffect, useMemo, useState, type FormEvent } from "react";
import { ChevronRight, MoreHorizontal, Plus, Search, SlidersHorizontal } from "lucide-react";
import { ResponsiveSheet } from "./responsive-sheet";
import { api, ApiError } from "@/lib/api";
import { cn } from "@/lib/utils";

type User = { id: number; username: string; role: string; enabled: boolean; banned?: boolean; banReason?: string };
type RoleFilter = "all" | "user" | "demo";

function generatePassphrase(length = 20): string {
  const alphabet = "ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";
  const bytes = new Uint8Array(length);
  crypto.getRandomValues(bytes);
  return Array.from(bytes, (b) => alphabet[b % alphabet.length]).join("");
}

export function UserManagement() {
  const [users, setUsers] = useState<User[] | null>(null);
  const [query, setQuery] = useState("");
  const [roleFilter, setRoleFilter] = useState<RoleFilter>("all");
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

  const filtered = useMemo(() => {
    if (!users) return [];
    const q = query.trim().toLowerCase();
    return users.filter((u) => {
      if (roleFilter !== "all" && u.role !== roleFilter) return false;
      if (q && !u.username.toLowerCase().includes(q)) return false;
      return true;
    });
  }, [users, query, roleFilter]);

  function cycleFilter() {
    setRoleFilter((prev) => (prev === "all" ? "user" : prev === "user" ? "demo" : "all"));
  }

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

  async function toggleBan(user: User) {
    const nextBanned = !user.banned;
    if (nextBanned) {
      const reason = window.prompt(`Ban ${user.username}? Optional reason (leave blank for none):`);
      if (reason === null) return;
      setError("");
      setBusy(true);
      try {
        await api.patch(`/api/v1/users/${user.id}`, { banned: true, banReason: reason.trim() });
        close();
        await load();
      } catch {
        setError("Could not ban the account.");
      } finally {
        setBusy(false);
      }
      return;
    }
    setError("");
    setBusy(true);
    try {
      await api.patch(`/api/v1/users/${user.id}`, { banned: false });
      close();
      await load();
    } catch {
      setError("Could not unban the account.");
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

  if (!users) return error ? <p role="alert">{error}</p> : <p role="status" className="text-sm text-[var(--ink-muted)]">Loading users...</p>;
  const field = "h-11 w-full rounded-[10px] bg-[var(--bg-subtle)] px-3.5 text-[14px] text-[var(--ink)] ring-1 ring-[var(--line)] focus:ring-2 focus:ring-[var(--accent)] focus:outline-none";
  const user = selected === "create" ? null : selected;
  const action = "flex min-h-11 w-full items-center justify-between rounded-[10px] px-3 text-left text-[13.5px] font-medium transition-colors hover:bg-[var(--bg-subtle)]";
  const roleLabel = (u: User) => (u.role === "demo" ? "Demo" : "Private");
  const filterTitle =
    roleFilter === "all" ? "Filter: All" : roleFilter === "user" ? "Filter: Private" : "Filter: Demo";

  return (
    <section className="space-y-5">
      <div className="flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <h1 className="page-title">Users</h1>
          <p className="mt-1 text-[13px] text-[var(--ink-muted)]">
            Manage accounts and roles. {users.length} {users.length === 1 ? "account" : "accounts"} total.
          </p>
        </div>

        <div className="flex items-center gap-2">
          <div className="relative flex-1 sm:w-[210px] sm:flex-none">
            <Search
              size={14}
              className="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-[var(--ink-muted)]"
              aria-hidden
            />
            <input
              type="search"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Search users..."
              aria-label="Search users"
              className="h-9 w-full rounded-[9px] bg-[var(--bg-surface)] pr-3 pl-8 text-[13px] text-[var(--ink)] ring-1 ring-[var(--line)] placeholder:text-[var(--ink-muted)] focus:ring-2 focus:ring-[var(--accent)] focus:outline-none"
            />
          </div>
          <button
            type="button"
            onClick={cycleFilter}
            title={filterTitle}
            aria-label={filterTitle}
            className={cn(
              "grid h-9 w-9 shrink-0 place-items-center rounded-[9px] ring-1 transition-colors",
              roleFilter === "all"
                ? "bg-[var(--bg-surface)] text-[var(--ink-secondary)] ring-[var(--line)] hover:text-[var(--ink)]"
                : "bg-[var(--bg-subtle)] text-[var(--ink)] ring-[var(--accent)]",
            )}
          >
            <SlidersHorizontal size={14} strokeWidth={2} aria-hidden />
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={() => select("create")}
            className="inline-flex h-9 shrink-0 items-center gap-1.5 rounded-[9px] bg-[var(--accent)] px-3.5 text-[13px] font-semibold text-[var(--accent-ink)] transition-opacity hover:opacity-90 disabled:opacity-50"
          >
            <Plus size={15} strokeWidth={2.3} aria-hidden /> Add user
          </button>
        </div>
      </div>

      {!selected && error && <p role="alert" className="text-[13px] text-[var(--danger)]">{error}</p>}

      <div className="surface-card overflow-hidden">
        {!filtered.length ? (
          <p className="p-6 text-[13px] text-[var(--ink-muted)]">
            {users.length ? "No matching accounts." : "No user accounts yet."}
          </p>
        ) : (
          <>
            {/* Desktop & tablet table */}
            <table className="hidden w-full text-left text-[13.5px] sm:table">
              <thead className="border-b border-[var(--line)] bg-[var(--bg-subtle)]/50 text-[11px] font-semibold uppercase tracking-wide text-[var(--ink-muted)]">
                <tr>
                  <th className="px-5 py-2.5">Name</th>
                  <th className="px-5 py-2.5">Role</th>
                  <th className="px-5 py-2.5">Status</th>
                  <th className="px-5 py-2.5 text-right">Actions</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-[var(--line)]">
                {filtered.map((u) => (
                  <tr
                    key={u.id}
                    onClick={() => select(u)}
                    className="cursor-pointer transition-colors hover:bg-[var(--bg-hover)]"
                  >
                    <td className="px-5 py-3">
                      <div className="flex items-center gap-3">
                        <span className="grid h-8 w-8 shrink-0 place-items-center rounded-full bg-[var(--bg-subtle)] text-[12px] font-semibold text-[var(--ink-secondary)]">
                          {Array.from(u.username)[0]?.toUpperCase()}
                        </span>
                        <div className="min-w-0">
                          <p className="truncate font-semibold leading-tight text-[var(--ink)]">{u.username}</p>
                          <p className="truncate text-[12px] text-[var(--ink-muted)]">@{u.username.toLowerCase()}</p>
                        </div>
                      </div>
                    </td>
                    <td className="px-5 py-3">
                      <span
                        className={cn(
                          "inline-flex items-center rounded-full px-2.5 py-0.5 text-[11.5px] font-medium ring-1",
                          u.role === "demo"
                            ? "bg-[var(--bg-subtle)] text-[var(--ink-secondary)] ring-[var(--line)]"
                            : "bg-[var(--warning-soft)] text-[var(--warning)] ring-[var(--warning)]/25",
                        )}
                      >
                        {roleLabel(u)}
                      </span>
                    </td>
                    <td className="px-5 py-3">
                      <span className="inline-flex items-center gap-1.5 text-[13px] text-[var(--ink-secondary)]">
                        <span
                          className={cn(
                            "h-1.5 w-1.5 rounded-full",
                            u.banned
                              ? "bg-[var(--danger)]"
                              : u.enabled
                                ? "bg-[var(--positive)]"
                                : "bg-[var(--ink-muted)]",
                          )}
                        />
                        {u.banned ? "Banned" : u.enabled ? "Active" : "Disabled"}
                      </span>
                    </td>
                    <td className="px-5 py-3 text-right">
                      <button
                        type="button"
                        disabled={busy}
                        aria-label={`Manage ${u.username}`}
                        onClick={(e) => {
                          e.stopPropagation();
                          select(u);
                        }}
                        className="inline-grid h-8 w-8 place-items-center rounded-[8px] text-[var(--ink-muted)] transition-colors hover:bg-[var(--bg-subtle)] hover:text-[var(--ink)]"
                      >
                        <MoreHorizontal size={16} aria-hidden />
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>

            {/* Mobile compact rows */}
            <div className="divide-y divide-[var(--line)] sm:hidden">
              {filtered.map((u) => (
                <button
                  type="button"
                  key={u.id}
                  disabled={busy}
                  onClick={() => select(u)}
                  className="flex w-full items-center gap-3 px-4 py-3 text-left transition-colors hover:bg-[var(--bg-hover)]"
                >
                  <span className="grid h-8 w-8 shrink-0 place-items-center rounded-full bg-[var(--bg-subtle)] text-[12px] font-semibold text-[var(--ink-secondary)]">
                    {Array.from(u.username)[0]?.toUpperCase()}
                  </span>
                  <span className="min-w-0 flex-1">
                    <span className="block truncate text-[14px] font-semibold text-[var(--ink)]">{u.username}</span>
                    <span className="mt-0.5 flex items-center gap-2 text-[12px] text-[var(--ink-muted)]">
                      <span>{roleLabel(u)}</span>
                      <span className="inline-flex items-center gap-1">
                        <span
                          className={cn(
                            "h-1.5 w-1.5 rounded-full",
                            u.banned
                              ? "bg-[var(--danger)]"
                              : u.enabled
                                ? "bg-[var(--positive)]"
                                : "bg-[var(--ink-muted)]",
                          )}
                        />
                        {u.banned ? "Banned" : u.enabled ? "Active" : "Disabled"}
                      </span>
                    </span>
                  </span>
                  <ChevronRight className="shrink-0 text-[var(--ink-muted)]" size={16} aria-hidden />
                </button>
              ))}
            </div>
          </>
        )}
        <div className="border-t border-[var(--line)] px-5 py-2.5 text-[12px] text-[var(--ink-muted)]">
          Showing {filtered.length} of {users.length} {users.length === 1 ? "user" : "users"}
        </div>
      </div>

      <ResponsiveSheet
        open={!!selected}
        onOpenChange={(open) => {
          if (!open && !busy) close();
        }}
        title={user?.username ?? "Add user"}
        description={user ? `${roleLabel(user)} · ${user.banned ? "Banned" : user.enabled ? "Active" : "Disabled"}` : undefined}
      >
        {selected === "create" ? (
          <form onSubmit={create} className="space-y-5 py-2">
            <div className="grid gap-4">
              <label className="grid gap-1.5 text-[13px] font-medium text-[var(--ink-secondary)]">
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
              <label className="grid gap-1.5 text-[13px] font-medium text-[var(--ink-secondary)]">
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
            <fieldset className="space-y-2">
              <legend className="text-[13px] font-medium text-[var(--ink-secondary)]">Account type</legend>
              <div className="grid grid-cols-2 gap-1 rounded-[12px] bg-[var(--bg-subtle)] p-1">
                {["user", "demo"].map((value) => (
                  <label key={value} className="cursor-pointer">
                    <input
                      className="peer sr-only"
                      type="radio"
                      name="role"
                      checked={role === value}
                      onChange={() => setRole(value)}
                      value={value}
                    />
                    <span className="grid h-9 place-items-center rounded-[8px] text-[13px] font-medium text-[var(--ink-secondary)] peer-checked:bg-[var(--bg-surface)] peer-checked:font-semibold peer-checked:text-[var(--ink)] peer-checked:shadow-sm peer-focus-visible:ring-2 peer-focus-visible:ring-[var(--accent)]">
                      {value === "demo" ? "Demo" : "Private"}
                    </span>
                  </label>
                ))}
              </div>
              {role === "demo" && (
                <p className="text-[12px] text-[var(--ink-muted)]">Demo data resets at sign-out.</p>
              )}
            </fieldset>
            <button
              disabled={busy}
              className="h-10 w-full rounded-[10px] bg-[var(--accent)] px-4 text-[14px] font-semibold text-[var(--accent-ink)] disabled:opacity-50"
            >
              {busy ? "Creating..." : "Create user"}
            </button>
          </form>
        ) : rotatedInfo ? (
          <div className="space-y-3">
            <p className="text-[13px] text-[var(--ink-secondary)]">Save this password before closing.</p>
            <code className="block select-all break-all rounded-[10px] bg-[var(--bg-subtle)] px-3 py-2 text-[13px] text-[var(--ink)]">
              {rotatedInfo.password}
            </code>
            <button
              className={action}
              onClick={async () => {
                try {
                  await navigator.clipboard.writeText(rotatedInfo.password);
                  setError("");
                } catch {
                  setError("Select the password and copy it manually.");
                }
              }}
            >
              Copy password
            </button>
            <button className={action} onClick={close}>
              Done
            </button>
          </div>
        ) : resetUser ? (
          <form onSubmit={changePassword} className="space-y-4 py-2">
            <label className="grid gap-1.5 text-[13px] font-medium text-[var(--ink-secondary)]">
              <span>New password</span>
              <input
                className={field}
                placeholder="At least 16 characters"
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
                className="h-9 rounded-[10px] bg-[var(--accent)] px-4 text-[13px] font-semibold text-[var(--accent-ink)] disabled:opacity-50"
              >
                Save password
              </button>
              <button
                type="button"
                onClick={() => {
                  setResetUser(null);
                  setNewPassword("");
                }}
                className="h-9 rounded-[10px] border border-[var(--line)] px-4 text-[13px] text-[var(--ink-secondary)]"
              >
                Cancel
              </button>
            </div>
          </form>
        ) : (
          user && (
            <fieldset disabled={busy} className="space-y-1">
              <button
                className={action}
                onClick={() => {
                  setError("");
                  setResetUser(user);
                }}
              >
                Set password <ChevronRight size={16} aria-hidden />
              </button>
              <button className={action} onClick={() => void rotatePassword(user)}>
                Generate password
              </button>
              <button className={action} onClick={() => void setEnabled(user)}>
                {user.enabled ? "Disable" : "Enable"} account
              </button>
              <button className={action} onClick={() => void toggleBan(user)}>
                {user.banned ? "Unban" : "Ban"} account
              </button>
              {user.banned && user.banReason && (
                <p className="px-3 text-[12px] text-[var(--ink-muted)]">Reason: {user.banReason}</p>
              )}
              <div className="mt-3 border-t border-[var(--line)] pt-3 text-[var(--danger)]">
                <button className={action} onClick={() => void deleteUser(user)}>
                  Delete account
                </button>
              </div>
            </fieldset>
          )
        )}
        {error && (
          <p className="mt-3 text-[13px] text-[var(--danger)]" role="alert">
            {error}
          </p>
        )}
      </ResponsiveSheet>
    </section>
  );
}
