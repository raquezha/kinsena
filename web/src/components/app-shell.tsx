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
import { api } from "@/lib/api";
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
  const destinations = enabled
    ? [activePage, spending, "add", history] as const
    : [activePage, history, "add", defaults, settings] as const;

  useEffect(() => {
    const desktop = window.matchMedia("(min-width: 768px)");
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
  const dockItem = "flex h-12 min-w-0 flex-col items-center justify-center gap-1 rounded-2xl text-[10px] font-medium leading-none transition-colors duration-150";
  const selected = "bg-[var(--bg-subtle)] font-bold text-[var(--ink)]";

  if (onAdmin) {
    return (
      <div className="min-h-dvh bg-[var(--bg-canvas)] text-[var(--ink)]">
        <div className="ios-edge-strip" aria-hidden="true" />
        <main className="mx-auto w-full max-w-[760px] px-4 pt-[calc(1.5rem+var(--safe-top))] pb-12 sm:px-6">
          {children}
        </main>
      </div>
    );
  }

  if (onAdmin) {
    return (
      <div className="min-h-dvh bg-[var(--bg-canvas)] text-[var(--ink)]">
        <div className="ios-edge-strip" aria-hidden="true" />
        <main className="mx-auto w-full max-w-[760px] px-4 pt-[calc(1.5rem+var(--safe-top))] pb-12 sm:px-6">
          {children}
        </main>
      </div>
    );
  }

  return (
    <div className="min-h-dvh bg-[var(--bg-canvas)] text-[var(--ink)]">
      {/* iOS 26+ installed apps blur the top edge unless a fixed box with a background sits there (see globals.css) */}
      <div className="ios-edge-strip" aria-hidden="true" />
      {/* Tablet icon rail (768px to 1023px) */}
      <aside className="fixed inset-y-0 left-0 z-30 hidden w-[74px] flex-col items-center border-r border-[var(--line)] bg-[var(--bg-surface)] py-5 md:flex lg:hidden">
        <Link
          href="/"
          aria-label="Kinsena home"
          className="mb-6 flex h-10 w-10 items-center justify-center"
        >
          <BrandLogo size={38} />
        </Link>
        <nav className="flex flex-1 flex-col items-center gap-1.5" aria-label="Primary">
          {NAV_ITEMS.filter(visible).map(({ href, label, icon: Icon }) => {
            const active = isActive(href);
            if (onAdmin) {
    return (
      <div className="min-h-dvh bg-[var(--bg-canvas)] text-[var(--ink)]">
        <div className="ios-edge-strip" aria-hidden="true" />
        <main className="mx-auto w-full max-w-[760px] px-4 pt-[calc(1.5rem+var(--safe-top))] pb-12 sm:px-6">
          {children}
        </main>
      </div>
    );
  }

  return (
              <Link
                key={href}
                href={href}
                aria-current={active ? "page" : undefined}
                aria-label={label}
                className={cn(
                  "relative flex h-11 w-11 items-center justify-center rounded-[14px] transition-colors",
                  active
                    ? "bg-[var(--accent)] text-[var(--accent-ink)]"
                    : "text-[var(--ink-muted)] hover:bg-[var(--bg-subtle)] hover:text-[var(--ink)]",
                )}
              >
                <Icon className="relative z-10 h-[19px] w-[19px]" strokeWidth={1.9} />
              </Link>
            );
          })}
        </nav>
        {tobyOn && (
          <div data-toby-dock="rail" aria-hidden="true" className="h-[60px] w-full shrink-0" />
        )}
      </aside>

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
            if (onAdmin) {
    return (
      <div className="min-h-dvh bg-[var(--bg-canvas)] text-[var(--ink)]">
        <div className="ios-edge-strip" aria-hidden="true" />
        <main className="mx-auto w-full max-w-[760px] px-4 pt-[calc(1.5rem+var(--safe-top))] pb-12 sm:px-6">
          {children}
        </main>
      </div>
    );
  }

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
      </aside>

      {/* Main content centered inside remaining viewport */}
      <div
        className={cn(
          "min-h-dvh w-full transition-[padding] duration-200 md:pl-[74px]",
          collapsed ? "lg:pl-[74px]" : "lg:pl-[238px]",
        )}
      >
        <main className="mx-auto w-full max-w-[840px] px-4 pt-[calc(1.25rem+var(--safe-top))] pb-28 sm:px-6 md:pt-8 md:pb-12">
          <PullToRefresh />
          {children}
        </main>
      </div>

      {/* Soft fade scrim under mobile floating dock */}
      <div
        aria-hidden="true"
        className="pointer-events-none fixed inset-x-0 bottom-0 z-20 h-24 bg-gradient-to-t from-[var(--bg-canvas)] via-[var(--bg-canvas)]/85 to-transparent md:hidden"
      />

      <nav
        aria-label="Mobile navigation"
        className="surface-dock fixed inset-x-3 bottom-[max(14px,calc(env(safe-area-inset-bottom)+8px))] z-30 mx-auto grid h-16 max-w-[400px] grid-cols-5 items-center rounded-[26px] px-1.5 text-[var(--ink-secondary)] md:hidden"
      >
        {destinations.map(item => {
          if (item === "add") {
            if (onAdmin) {
    return (
      <div className="min-h-dvh bg-[var(--bg-canvas)] text-[var(--ink)]">
        <div className="ios-edge-strip" aria-hidden="true" />
        <main className="mx-auto w-full max-w-[760px] px-4 pt-[calc(1.5rem+var(--safe-top))] pb-12 sm:px-6">
          {children}
        </main>
      </div>
    );
  }

  return (
              <button key="add" type="button"
                aria-label={onSpending ? "Add expense" : "Quick add item"}
                title={onSpending ? "Add expense" : "Add item"}
                onClick={() => {
                  if (onSpending) window.dispatchEvent(new CustomEvent("kinsena:add-expense"));
                  else if (pathname === "/") window.dispatchEvent(new CustomEvent("kinsena:quick-add"));
                  else router.push("/?add=1");
                }}
                className="flex size-11 items-center justify-center justify-self-center rounded-full bg-[var(--brand-mint)] text-[var(--brand-accent-ink)] transition-colors active:brightness-95"
              >
                <Plus className="size-6" strokeWidth={2.3} />
              </button>
            );
          }
          const { href, label, icon: Icon } = item;
          const active = isActive(href);
          if (onAdmin) {
    return (
      <div className="min-h-dvh bg-[var(--bg-canvas)] text-[var(--ink)]">
        <div className="ios-edge-strip" aria-hidden="true" />
        <main className="mx-auto w-full max-w-[760px] px-4 pt-[calc(1.5rem+var(--safe-top))] pb-12 sm:px-6">
          {children}
        </main>
      </div>
    );
  }

  return (
            <Link key={href} href={href} aria-current={active ? "page" : undefined}
              className={cn(dockItem, active && selected)}>
              <Icon className="size-5" strokeWidth={active ? 2.3 : 1.85} />
              {label}
            </Link>
          );
        })}
        {enabled && (
          <button type="button" aria-haspopup="dialog" aria-expanded={moreOpen}
            onClick={() => setMoreOpen(true)}
            className={cn(dockItem, (moreActive || moreOpen) && selected)}>
            <Ellipsis className="size-5" />
            More
          </button>
        )}
      </nav>
      {enabled && (
        <ResponsiveSheet title="More" open={moreOpen} onOpenChange={setMoreOpen}>
          <nav
            aria-label="More destinations"
            className="divide-y divide-[var(--line)] pb-[max(0.5rem,env(safe-area-inset-bottom))]"
          >
            {moreLinks.map(({ href, label, icon: Icon }) => (
              <Link key={href} href={href} onClick={() => setMoreOpen(false)}
                aria-current={isActive(href) ? "page" : undefined}
                className="flex min-h-14 items-center gap-3 px-1 text-[15px] aria-[current=page]:font-bold">
                <Icon className="size-5" />{label}
                <ChevronRight className="ml-auto size-4 text-[var(--ink-muted)]" />
              </Link>
            ))}
            <button
              type="button"
              disabled={loggingOut}
              onClick={async () => {
                setLoggingOut(true);
                try {
                  await api.post("/api/v1/auth/logout");
                } catch {
                  // Still redirect to login if the logout call fails offline.
                } finally {
                  setMoreOpen(false);
                  setLoggingOut(false);
                  router.replace("/login");
                }
              }}
              className="flex min-h-14 w-full items-center gap-3 px-1 text-left text-[15px] font-semibold text-[var(--danger)] transition-colors hover:bg-[var(--danger-soft)] disabled:opacity-50"
            >
              <LogOut className="size-5" />
              {loggingOut ? "Logging out..." : "Log out"}
            </button>
          </nav>
        </ResponsiveSheet>
      )}

      {tobyOn && <TobyCompanion collapsed={collapsed} />}
    </div>
  );
}
