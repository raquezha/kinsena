"use client";

import {
  Bookmark,
  Calendar,
  CheckSquare,
  Clock,
  Ellipsis,
  ChevronRight,
  LogOut,
  PanelLeftClose,
  PanelLeftOpen,
  Plus,
  Settings,
  Wallet,
} from "lucide-react";
import { ResponsiveSheet } from "@/components/responsive-sheet";
import Link from "next/link";
import { TobyCompanion } from "@/components/toby-companion";
import { useSpendingPreference } from "@/lib/spending-pref";
import { useTobyEnabled } from "@/lib/toby-pref";
import { usePathname, useRouter } from "next/navigation";
import { type ReactNode, useEffect, useState } from "react";
import { BrandLogo } from "@/components/brand-logo";
import { PullToRefresh } from "@/components/pull-to-refresh";
import { ApiError, api } from "@/lib/api";
import { cn } from "@/lib/utils";

const NAV_ITEMS = [
  { href: "/", label: "Payday", icon: CheckSquare },
  { href: "/spending", label: "Spending", icon: Wallet },
  { href: "/history", label: "History", icon: Clock },
  { href: "/defaults", label: "Defaults", icon: Bookmark },
  { href: "/calendar", label: "Calendar", icon: Calendar },
  { href: "/settings", label: "Settings", icon: Settings },
] as const;

const [activePage, spending, history, defaults, calendar, settings] = NAV_ITEMS;
const moreLinks = [defaults, calendar, settings];

export function AppShell({ children }: { children: ReactNode }) {
  const pathname = usePathname();
  const { enabled } = useSpendingPreference();
  const visible = (item: (typeof NAV_ITEMS)[number]) =>
    enabled || item.href !== "/spending";
  const onAdmin = pathname.startsWith("/admin");
  const onSpending = enabled && pathname.replace(/\/+$/, "") === "/spending";
  const router = useRouter();
  const [collapsed, setCollapsed] = useState(false);
  const tobyOn = useTobyEnabled();
  const [moreOpen, setMoreOpen] = useState(false);
  const [loggingOut, setLoggingOut] = useState(false);
  const [maintenance, setMaintenance] = useState(false);
  const [appVersion, setAppVersion] = useState<string | null>(null);
  const [userProfile, setUserProfile] = useState<{ username: string; displayName: string; role: string } | null>(null);

  useEffect(() => {
    if (onAdmin) return;
    let alive = true;
    const check = () => {
      api
        .get<{ maintenanceMode?: boolean; version?: string }>("/api/v1/health")
        .then((h) => {
          if (!alive) return;
          setMaintenance(Boolean(h.maintenanceMode));
          if (h.version) setAppVersion(h.version);
        })
        .catch((err) => {
          if (!alive) return;
          if (err instanceof ApiError && err.status === 401) {
            router.replace("/login");
          }
        });
      api
        .get<{ username: string; displayName: string; role: string }>("/api/v1/profile")
        .then((p) => {
          if (!alive) return;
          if (p.role === "admin") {
            router.replace("/admin");
            return;
          }
          setUserProfile(p);
        })
        .catch((err) => {
          if (!alive) return;
          if (err instanceof ApiError && err.status === 401) {
            router.replace("/login");
          }
        });
    };
    check();
    window.addEventListener("focus", check);
    return () => {
      alive = false;
      window.removeEventListener("focus", check);
    };
  }, [onAdmin, router]);

  async function logout() {
    if (loggingOut) return;
    setLoggingOut(true);
    try {
      await api.post("/api/v1/auth/logout");
    } catch {
      // Redirect even if the logout request fails.
    } finally {
      router.replace("/login");
    }
  }

  const displayName = userProfile?.displayName?.trim() || userProfile?.username || "Account";
  const initial = (displayName[0] ?? "U").toUpperCase();
  const destinations = enabled
    ? [activePage, spending, "add", history] as const
    : [activePage, history, "add", defaults, settings] as const;

  useEffect(() => {
    const desktop = window.matchMedia("(min-width: 1024px)");
    const close = () => setMoreOpen(false);
    desktop.addEventListener("change", close);
    window.addEventListener("popstate", close);
    return () => {
      desktop.removeEventListener("change", close);
      window.removeEventListener("popstate", close);
    };
  }, []);

  const isActive = (href: string) =>
    href === "/" ? pathname === "/" : pathname.startsWith(href);

  const moreActive = moreLinks.some(link => isActive(link.href));
  const dockItem = "flex h-11 min-w-0 items-center justify-center rounded-full transition-colors duration-150";
  const selected = "bg-[var(--bg-subtle)] text-[var(--ink)]";

  if (onAdmin) {
    return (
      <div className="min-h-dvh w-full bg-[var(--bg-canvas)] text-[var(--ink)]">
        <div className="ios-edge-strip" aria-hidden="true" />
        {children}
      </div>
    );
  }



  if (!onAdmin && userProfile?.role === "admin") {
    return null;
  }

  return (
    <div className="min-h-dvh bg-[var(--bg-canvas)] text-[var(--ink)]">
      {/* iOS 26+ installed apps blur the top edge unless a fixed box with a background sits there (see globals.css) */}
      <div className="ios-edge-strip" aria-hidden="true" />
      {maintenance && (
        <div
          role="status"
          className="fixed inset-x-0 top-0 z-40 border-b border-[var(--line)] bg-[var(--warn-soft)] px-4 py-2 text-center text-[12.5px] font-medium text-[var(--ink)] lg:pl-[238px]"
        >
          Maintenance mode is active. Your data is read-only until the admin turns it off.
        </div>
      )}
      {/* Desktop collapsible sidebar (>= 1024px) */}
      <aside
        className={cn(
          "fixed inset-y-0 left-0 z-30 hidden flex-col border-r border-[var(--line)] bg-[var(--bg-surface)] py-5 transition-[width] duration-200 lg:flex",
          collapsed ? "w-[74px] px-3" : "w-[238px] px-3.5",
        )}
      >
        <div
          className={cn(
            "mb-6 flex items-center",
            collapsed ? "justify-center" : "justify-between px-2",
          )}
        >
          <Link href="/" className="flex items-center gap-2.5">
            <BrandLogo size={32} />
            {!collapsed && (
              <span className="font-display text-[17px] font-bold tracking-tight text-[var(--ink)]">
                kinsena
              </span>
            )}
          </Link>
          {!collapsed && (
            <button
              type="button"
              onClick={() => setCollapsed(true)}
              aria-label="Collapse sidebar"
              className="flex h-7 w-7 items-center justify-center rounded-[9px] text-[var(--ink-muted)] transition-colors hover:bg-[var(--bg-subtle)] hover:text-[var(--ink)]"
            >
              <PanelLeftClose className="h-4 w-4" strokeWidth={1.9} />
            </button>
          )}
        </div>

        <nav className="flex flex-1 flex-col gap-1" aria-label="Primary">
          {NAV_ITEMS.filter(visible).map(({ href, label, icon: Icon }) => {
            const active = isActive(href);


  return (
              <Link
                key={href}
                href={href}
                aria-label={label}
                aria-current={active ? "page" : undefined}
                className={cn(
                  "relative flex items-center rounded-[13px] px-3 py-2.5 text-[14px] font-medium transition-colors",
                  collapsed ? "justify-center" : "gap-2.5",
                  active
                    ? "bg-[var(--accent)] font-semibold text-[var(--accent-ink)]"
                    : "text-[var(--ink-muted)] hover:bg-[var(--bg-subtle)] hover:text-[var(--ink)]",
                )}
              >
                <Icon
                  className={cn(
                    "relative z-10 h-[18px] w-[18px] shrink-0",
                    active && "text-[var(--brand-mint)] dark:text-[#11221b]",
                  )}
                  strokeWidth={2}
                />
                {!collapsed && <span className="relative z-10">{label}</span>}
              </Link>
            );
          })}
        </nav>

        {tobyOn && (
          <div
            data-toby-dock="sidebar"
            aria-hidden="true"
            className={collapsed ? "h-[60px] w-full shrink-0" : "h-[84px] w-full shrink-0"}
          />
        )}

        {collapsed && (
          <button
            type="button"
            onClick={() => setCollapsed(false)}
            aria-label="Expand sidebar"
            className="mx-auto mt-2 flex h-9 w-9 items-center justify-center rounded-[10px] text-[var(--ink-muted)] transition-colors hover:bg-[var(--bg-subtle)] hover:text-[var(--ink)]"
          >
            <PanelLeftOpen className="h-4 w-4" strokeWidth={1.9} />
          </button>
        )}

        <div className="mt-2 border-t border-[var(--line)] pt-3">
          {collapsed ? (
            <div className="flex flex-col items-center gap-1.5">
              <Link
                href="/settings?tab=account"
                onClick={() => {
                  window.dispatchEvent(
                    new CustomEvent("kinsena:settings-tab", { detail: "account" }),
                  );
                }}
                aria-label={`Account: ${displayName}`}
                title={`${displayName}${appVersion ? ` · v${appVersion}` : ""}`}
                className="grid h-8 w-8 place-items-center rounded-full bg-[var(--bg-subtle)] text-[11px] font-semibold text-[var(--ink-secondary)] hover:text-[var(--ink)]"
              >
                {initial}
              </Link>
              <button
                type="button"
                disabled={loggingOut}
                onClick={() => void logout()}
                aria-label="Log out"
                title="Log out"
                className="flex h-9 w-9 items-center justify-center rounded-[9px] text-[var(--ink-secondary)] transition-colors hover:bg-[var(--danger-soft)] hover:text-[var(--danger)] disabled:opacity-50"
              >
                <LogOut className="h-4 w-4" strokeWidth={1.9} />
              </button>
            </div>
          ) : (
            <>
              <Link
                href="/settings?tab=account"
                onClick={() => {
                  window.dispatchEvent(
                    new CustomEvent("kinsena:settings-tab", { detail: "account" }),
                  );
                }}
                className="mb-1 flex items-center gap-2.5 rounded-[9px] px-2.5 py-1.5 transition-colors hover:bg-[var(--bg-subtle)]"
              >
                <span className="grid h-7 w-7 shrink-0 place-items-center rounded-full bg-[var(--bg-subtle)] text-[11px] font-semibold text-[var(--ink-secondary)]">
                  {initial}
                </span>
                <span className="min-w-0 flex-1">
                  <span className="block truncate text-[13px] font-medium text-[var(--ink)]">
                    {displayName}
                  </span>
                  <span className="block truncate text-[11px] text-[var(--ink-muted)] tabular">
                    {userProfile?.username ? `@${userProfile.username}` : ""}
                    {userProfile?.username && appVersion ? " · " : ""}
                    {appVersion ? `v${appVersion}` : ""}
                  </span>
                </span>
              </Link>
              <button
                type="button"
                disabled={loggingOut}
                onClick={() => void logout()}
                className="flex h-9 w-full items-center gap-2.5 rounded-[9px] px-2.5 text-left text-[13px] font-medium text-[var(--ink-secondary)] transition-colors hover:bg-[var(--danger-soft)] hover:text-[var(--danger)] disabled:opacity-50"
              >
                <LogOut className="h-4 w-4 shrink-0" strokeWidth={1.9} />
                <span>{loggingOut ? "Logging out..." : "Log out"}</span>
              </button>
            </>
          )}
        </div>
      </aside>

      {/* Main content centered inside remaining viewport */}
      <div
        className={cn(
          "min-h-dvh w-full transition-[padding] duration-200",
          collapsed ? "lg:pl-[74px]" : "lg:pl-[238px]",
        )}
      >
        <main className="mx-auto w-full max-w-[840px] px-4 pt-[calc(1.25rem+var(--safe-top))] pb-28 sm:px-6 lg:pt-8 lg:pb-12">
          <PullToRefresh />
          {children}
        </main>
      </div>

      {/* Soft fade scrim under mobile and tablet floating dock */}
      <div
        aria-hidden="true"
        className="pointer-events-none fixed inset-x-0 bottom-0 z-20 h-24 bg-gradient-to-t from-[var(--bg-canvas)] via-[var(--bg-canvas)]/85 to-transparent lg:hidden"
      />

      <div className="fixed inset-x-3 bottom-[max(14px,calc(env(safe-area-inset-bottom)+8px))] z-30 mx-auto flex max-w-[360px] items-center justify-center gap-3 md:max-w-[320px] lg:hidden">
        <nav
          aria-label="Navigation"
          className="surface-dock grid h-14 flex-1 grid-cols-4 items-center rounded-full p-1.5 text-[var(--ink-secondary)]"
        >
          {destinations
            .filter((item): item is Exclude<(typeof destinations)[number], "add"> => item !== "add")
            .map(({ href, label, icon: Icon }) => {
              const active = isActive(href);
              return (
                <Link
                  key={href}
                  href={href}
                  aria-label={label}
                  title={label}
                  aria-current={active ? "page" : undefined}
                  className={cn(dockItem, active && selected)}
                >
                  <Icon className="size-5" strokeWidth={active ? 2.3 : 1.85} />
                </Link>
              );
            })}
          {enabled && (
            <button
              type="button"
              aria-label="More"
              title="More"
              aria-haspopup="dialog"
              aria-expanded={moreOpen}
              onClick={() => setMoreOpen(true)}
              className={cn(dockItem, (moreActive || moreOpen) && selected)}
            >
              <Ellipsis className="size-5" />
            </button>
          )}
        </nav>
        <button
          key="add"
          type="button"
          aria-label={onSpending ? "Add expense" : "Quick add item"}
          title={onSpending ? "Add expense" : "Add item"}
          onClick={() => {
            if (onSpending) window.dispatchEvent(new CustomEvent("kinsena:add-expense"));
            else if (pathname === "/") window.dispatchEvent(new CustomEvent("kinsena:quick-add"));
            else router.push("/?add=1");
          }}
          className="surface-dock flex size-14 shrink-0 items-center justify-center rounded-full bg-[var(--brand-mint)] text-[var(--brand-accent-ink)] transition-transform active:scale-95 active:brightness-95 md:fixed md:right-6 md:bottom-[max(14px,calc(env(safe-area-inset-bottom)+8px))] md:z-30"
        >
          <Plus className="size-6" strokeWidth={2.3} />
        </button>
      </div>
      {enabled && (
        <ResponsiveSheet title="More" open={moreOpen} onOpenChange={setMoreOpen}>
          <nav
            aria-label="More destinations"
            className="divide-y divide-[var(--line)] pb-[max(0.5rem,env(safe-area-inset-bottom))]"
          >
            {moreLinks.map(({ href, label, icon: Icon }) => (
              <Link
                key={href}
                href={href}
                onClick={() => setMoreOpen(false)}
                aria-current={isActive(href) ? "page" : undefined}
                className="flex min-h-14 items-center gap-3 rounded-[10px] px-2.5 text-[15px] text-[var(--ink)] transition-colors hover:bg-[var(--bg-subtle)] active:bg-[var(--bg-subtle)] aria-[current=page]:font-bold"
              >
                <Icon className="size-5" />
                {label}
                <ChevronRight className="ml-auto size-4 text-[var(--ink-muted)]" />
              </Link>
            ))}
            <button
              type="button"
              disabled={loggingOut}
              onClick={() => {
                setMoreOpen(false);
                void logout();
              }}
              className="flex min-h-14 w-full items-center gap-3 rounded-[10px] px-2.5 text-left text-[15px] font-semibold text-[var(--danger)] transition-colors hover:bg-[var(--danger-soft)] active:bg-[var(--danger-soft)] disabled:opacity-50"
            >
              <LogOut className="size-5" strokeWidth={1.9} />
              <span>{loggingOut ? "Logging out..." : "Log out"}</span>
            </button>
          </nav>
        </ResponsiveSheet>
      )}

      {tobyOn && <TobyCompanion collapsed={collapsed} />}
    </div>
  );
}
