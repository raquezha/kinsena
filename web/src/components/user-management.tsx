"use client";

import { useCallback, useEffect, useMemo, useState, type FormEvent } from "react";
import { ChevronRight, Eye, EyeOff, MoreHorizontal, Plus, Search, SlidersHorizontal } from "lucide-react";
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
  const [showPassword, setShowPassword] = useState(false);
  const [role, setRole] = useState("user");
  const [rotatedInfo, setRotatedInfo] = useState<{ username: string; password: string } | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const [selected, select] = useState<User | "create" | null>(null);
  function close() {
    select(null);
    setUsername("");
    setPassword("");
    setShowPassword(false);
    setRole("user");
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

  async function create(event?: FormEvent) {
    event?.preventDefault();
    if (!username.trim() || password.length < 8 || busy) return;
    setBusy(true);
    setError("");
    setRotatedInfo(null);
    try {
      await api.post("/api/v1/users", { username: username.trim(), password, role });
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
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not rotate password.");
    } finally {
      setBusy(false);
    }
  }

  if (!users) {
    return error ? (
      <p role="alert">{error}</p>
    ) : (
      <p role="status" className="text-sm text-[var(--ink-muted)]">
        Loading users...
      </p>
    );
  }

  const field =
    "h-12 w-full rounded-[8px] border border-[var(--line)] bg-[var(--bg-surface)] px-3.5 text-[14.5px] text-[var(--ink)] placeholder:text-[var(--ink-muted)] focus:border-[var(--accent)] focus:ring-2 focus:ring-[var(--accent)]/25 focus:outline-none";
  const user = selected === "create" ? null : selected;
  const action =
    "flex min-h-11 w-full items-center justify-between rounded-[10px] px-3 text-left text-[13.5px] font-medium transition-colors hover:bg-[var(--bg-subtle)]";
  const roleLabel = (u: User) => (u.role === "demo" ? "Demo" : "Private");
  const filterLabel =
    roleFilter === "all" ? "Filter" : roleFilter === "user" ? "Private" : "Demo";
  const filterTitle =
    roleFilter === "all"
      ? "Filter by account type (All)"
      : roleFilter === "user"
        ? "Filtered: Private (click to show Demo)"
        : "Filtered: Demo (click to clear)";
  const hasFilter = roleFilter !== "all" || query.trim().length > 0;
  const canCreate = username.trim().length > 0 && password.length >= 8 && !busy;

  return (
    <section className="space-y-6">
      {/* Page heading + metadata */}
      <div>
        <div className="flex items-center gap-2.5">
          <h1 className="font-display text-[32px] leading-tight font-bold tracking-[-0.03em] text-[var(--ink)]">
            Users
          </h1>
          <span className="inline-flex h-6 min-w-6 items-center justify-center rounded-full bg-[var(--bg-subtle)] px-2 text-[12px] font-semibold text-[var(--ink-secondary)] tabular">
            {users.length}
          </span>
        </div>
        <p className="mt-1.5 text-[14px] text-[var(--ink-muted)]">
          Manage accounts on this server.
        </p>
      </div>

      {/* Separated toolbar */}
      <div className="flex flex-wrap items-center gap-2">
        <div className="relative min-w-[180px] flex-1">
          <Search
            size={15}
            className="pointer-events-none absolute top-1/2 left-3.5 -translate-y-1/2 text-[var(--ink-muted)]"
            aria-hidden
          />
          <input
            type="search"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search users..."
            aria-label="Search users"
            className="h-10 w-full rounded-[8px] border border-[var(--line)] bg-[var(--bg-surface)] pr-3 pl-9 text-[13.5px] text-[var(--ink)] placeholder:text-[var(--ink-muted)] focus:border-[var(--accent)] focus:ring-2 focus:ring-[var(--accent)]/25 focus:outline-none"
          />
        </div>
        <button
          type="button"
          onClick={cycleFilter}
          title={filterTitle}
          aria-label={filterTitle}
          aria-pressed={roleFilter !== "all"}
          className={cn(
            "inline-flex h-10 shrink-0 items-center gap-1.5 rounded-[8px] border px-3.5 text-[13px] font-medium transition-colors",
            roleFilter === "all"
              ? "border-[var(--line)] bg-[var(--bg-surface)] text-[var(--ink-secondary)] hover:bg-[var(--bg-subtle)] hover:text-[var(--ink)]"
              : "border-[var(--accent)] bg-[var(--bg-subtle)] text-[var(--ink)]",
          )}
        >
          <SlidersHorizontal size={14} strokeWidth={2} aria-hidden />
          <span>{filterLabel}</span>
        </button>
        <button
          type="button"
          disabled={busy}
          onClick={() => select("create")}
          className="inline-flex h-10 w-full shrink-0 items-center justify-center gap-1.5 rounded-[8px] bg-[var(--accent)] px-4 text-[13.5px] font-semibold text-[var(--accent-ink)] transition-opacity hover:opacity-90 disabled:opacity-50 sm:w-auto"
        >
          <Plus size={15} strokeWidth={2.3} aria-hidden />
          Add user
        </button>
      </div>

      {!selected && error && (
        <p role="alert" className="text-[13px] text-[var(--danger)]">
          {error}
        </p>
      )}

      <div className="overflow-hidden rounded-[12px] border border-[var(--line)] bg-[var(--bg-surface)]">
        {!filtered.length ? (
          <p className="p-6 text-[13.5px] text-[var(--ink-muted)]">
            {users.length ? "No matching accounts." : "No user accounts yet."}
          </p>
        ) : (
          <>
            {/* Desktop & tablet table */}
            <table className="hidden w-full text-left text-[14px] sm:table">
              <thead className="border-b border-[var(--line)] bg-[var(--bg-subtle)]/40 text-[13px] font-medium text-[var(--ink-secondary)]">
                <tr>
                  <th className="px-5 py-3">Username</th>
                  <th className="px-5 py-3">Account type</th>
                  <th className="px-5 py-3">Status</th>
                  <th className="w-20 px-5 py-3 text-right">Actions</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-[var(--line)]">
                {filtered.map((u) => (
                  <tr
                    key={u.id}
                    onClick={() => select(u)}
                    className="h-16 cursor-pointer transition-colors hover:bg-[var(--bg-hover)]"
                  >
                    <td className="px-5 py-3">
                      <div className="flex items-center gap-3">
                        <span className="grid h-8 w-8 shrink-0 place-items-center rounded-full bg-[var(--bg-subtle)] text-[12px] font-semibold text-[var(--ink-secondary)]">
                          {Array.from(u.username)[0]?.toUpperCase()}
                        </span>
                        <span className="truncate font-semibold text-[var(--ink)]">
                          {u.username}
                        </span>
                      </div>
                    </td>
                    <td className="px-5 py-3">
                      <span className="inline-flex items-center rounded-[6px] border border-[var(--line)] bg-[var(--bg-subtle)]/70 px-2.5 py-0.5 text-[12px] font-medium text-[var(--ink-secondary)]">
                        {roleLabel(u)}
                      </span>
                    </td>
                    <td className="px-5 py-3">
                      <span className="inline-flex items-center gap-2 text-[13.5px] text-[var(--ink-secondary)]">
                        <span
                          className={cn(
                            "h-2 w-2 rounded-full",
                            u.banned
                              ? "bg-[var(--danger)]"
                              : u.enabled
                                ? "bg-emerald-500"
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
                        className="inline-grid h-9 w-9 place-items-center rounded-[8px] text-[var(--ink-muted)] transition-colors hover:bg-[var(--bg-subtle)] hover:text-[var(--ink)]"
                      >
                        <MoreHorizontal size={17} aria-hidden />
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
                  className="flex min-h-16 w-full items-center gap-3 px-4 py-3 text-left transition-colors hover:bg-[var(--bg-hover)]"
                >
                  <span className="grid h-8 w-8 shrink-0 place-items-center rounded-full bg-[var(--bg-subtle)] text-[12px] font-semibold text-[var(--ink-secondary)]">
                    {Array.from(u.username)[0]?.toUpperCase()}
                  </span>
                  <span className="min-w-0 flex-1">
                    <span className="block truncate text-[14px] font-semibold text-[var(--ink)]">
                      {u.username}
                    </span>
                    <span className="mt-0.5 flex items-center gap-2 text-[12.5px] text-[var(--ink-muted)]">
                      <span>{roleLabel(u)}</span>
                      <span className="inline-flex items-center gap-1.5">
                        <span
                          className={cn(
                            "h-1.5 w-1.5 rounded-full",
                            u.banned
                              ? "bg-[var(--danger)]"
                              : u.enabled
                                ? "bg-emerald-500"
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
        {hasFilter && (
          <div className="border-t border-[var(--line)] px-5 py-2.5 text-[12.5px] text-[var(--ink-muted)]">
            Showing {filtered.length} of {users.length} {users.length === 1 ? "user" : "users"}
          </div>
        )}
      </div>

      <ResponsiveSheet
        open={!!selected}
        onOpenChange={(open) => {
          if (!open && !busy) close();
        }}
        title={user?.username ?? "Add user"}
        description={
          user
            ? `${roleLabel(user)} · ${user.banned ? "Banned" : user.enabled ? "Active" : "Disabled"}`
            : "Create an account on this server."
        }
        footer={
          selected === "create" ? (
            <div className="flex items-center gap-3 md:gap-2.5 lg:justify-end">
              <button
                type="button"
                disabled={busy}
                onClick={close}
                className="hidden h-11 flex-1 items-center justify-center rounded-[8px] border border-[var(--line)] px-4 text-[14px] font-medium text-[var(--ink-secondary)] transition-colors hover:bg-[var(--bg-subtle)] disabled:opacity-50 md:inline-flex lg:flex-none"
              >
                Cancel
              </button>
              <button
                type="submit"
                form="create-user-form"
                disabled={!canCreate}
                className="inline-flex h-11 w-full items-center justify-center rounded-[8px] bg-[var(--accent)] px-5 text-[14px] font-semibold text-[var(--accent-ink)] transition-opacity disabled:opacity-50 md:flex-[1.35] lg:w-auto lg:flex-none"
              >
                {busy ? "Creating..." : "Create user"}
              </button>
            </div>
          ) : undefined
        }
      >
        {selected === "create" ? (
          <form id="create-user-form" onSubmit={create} className="space-y-6">
            <label className="grid gap-2 text-[14px] font-medium text-[var(--ink-secondary)]">
              <span>Username</span>
              <input
                className={field}
                required
                maxLength={64}
                value={username}
                onChange={(e) => setUsername(e.target.value)}
                placeholder="Enter username"
                autoComplete="off"
              />
            </label>

            <label className="grid gap-2 text-[14px] font-medium text-[var(--ink-secondary)]">
              <span>Password</span>
              <div className="relative">
                <input
                  className={cn(field, "pr-11")}
                  required
                  minLength={8}
                  type={showPassword ? "text" : "password"}
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  autoComplete="new-password"
                  placeholder="Enter password"
                />
                <button
                  type="button"
                  onClick={() => setShowPassword((v) => !v)}
                  aria-label={showPassword ? "Hide password" : "Show password"}
                  className="absolute top-1/2 right-2 flex h-8 w-8 -translate-y-1/2 items-center justify-center rounded-[6px] text-[var(--ink-muted)] transition-colors hover:bg-[var(--bg-subtle)] hover:text-[var(--ink)]"
                >
                  {showPassword ? (
                    <EyeOff className="h-4 w-4" strokeWidth={1.85} />
                  ) : (
                    <Eye className="h-4 w-4" strokeWidth={1.85} />
                  )}
                </button>
              </div>
              <span className="text-[12.5px] font-normal text-[var(--ink-muted)]">
                At least 8 characters.
              </span>
            </label>

            <fieldset className="space-y-2">
              <legend className="text-[14px] font-medium text-[var(--ink-secondary)]">
                Account type
              </legend>
              <div className="grid grid-cols-2 gap-1 rounded-[10px] border border-[var(--line)] bg-[var(--bg-subtle)] p-1">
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
                    <span className="grid h-10 place-items-center rounded-[7px] text-[13.5px] font-medium text-[var(--ink-secondary)] peer-checked:bg-[var(--bg-surface)] peer-checked:font-semibold peer-checked:text-[var(--ink)] peer-checked:shadow-sm peer-focus-visible:ring-2 peer-focus-visible:ring-[var(--accent)]">
                      {value === "demo" ? "Demo" : "Private"}
                    </span>
                  </label>
                ))}
              </div>
              <p className="text-[12.5px] text-[var(--ink-muted)]">
                {role === "demo"
                  ? "Temporary in-memory workspace that resets at sign-out."
                  : "Keeps data in a persistent private workspace."}
              </p>
            </fieldset>

            {error && (
              <p role="alert" className="text-[13px] text-[var(--danger)]">
                {error}
              </p>
            )}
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
        ) : (
          user && (
            <div className="space-y-4">
              {error && (
                <p role="alert" className="text-[13px] text-[var(--danger)]">
                  {error}
                </p>
              )}
              <div className="space-y-1">
                <button disabled={busy} className={action} onClick={() => rotatePassword(user)}>
                  <span>Generate new password</span>
                  <ChevronRight className="text-[var(--ink-muted)]" size={16} aria-hidden />
                </button>
                <button disabled={busy} className={action} onClick={() => setEnabled(user)}>
                  <span>{user.enabled ? "Disable account" : "Enable account"}</span>
                  <ChevronRight className="text-[var(--ink-muted)]" size={16} aria-hidden />
                </button>
                <button disabled={busy} className={action} onClick={() => toggleBan(user)}>
                  <span>{user.banned ? "Unban account" : "Ban account"}</span>
                  <ChevronRight className="text-[var(--ink-muted)]" size={16} aria-hidden />
                </button>
              </div>
              <div className="border-t border-[var(--line)] pt-3">
                <button
                  disabled={busy}
                  className={cn(action, "text-[var(--danger)] hover:bg-[var(--danger-soft)]")}
                  onClick={() => deleteUser(user)}
                >
                  <span>Delete account</span>
                  <ChevronRight size={16} aria-hidden />
                </button>
              </div>
            </div>
          )
        )}
      </ResponsiveSheet>
    </section>
  );
}
