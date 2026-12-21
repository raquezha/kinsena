"use client";

import {
  Bookmark,
  Calendar,
  CheckSquare,
  Clock,
  PanelLeftClose,
  PanelLeftOpen,
  Plus,
  Settings,
} from "lucide-react";
import { motion } from "motion/react";
import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";
import { type ReactNode, useState } from "react";
import { BrandLogo } from "@/components/brand-logo";
import { PullToRefresh } from "@/components/pull-to-refresh";
import { cn } from "@/lib/utils";

const NAV_ITEMS = [
  { href: "/", label: "Active", icon: CheckSquare },
  { href: "/history", label: "History", icon: Clock },
  { href: "/defaults", label: "Defaults", icon: Bookmark },
  { href: "/calendar", label: "Calendar", icon: Calendar },
  { href: "/settings", label: "Settings", icon: Settings },
] as const;

const LEFT_MOBILE = NAV_ITEMS.slice(0, 2); // Active, History
const RIGHT_MOBILE = [NAV_ITEMS[2], NAV_ITEMS[4]]; // Defaults, Settings

export function AppShell({ children }: { children: ReactNode }) {
  const pathname = usePathname();
  const router = useRouter();
  const [collapsed, setCollapsed] = useState(false);

  const isActive = (href: string) =>
    href === "/" ? pathname === "/" : pathname.startsWith(href);

  return (
    <div className="min-h-dvh bg-[var(--bg-canvas)] text-[var(--ink)]">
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
          {NAV_ITEMS.map(({ href, label, icon: Icon }) => {
            const active = isActive(href);
            return (
              <Link
                key={href}
                href={href}
                aria-label={label}
                className={cn(
                  "relative flex h-11 w-11 items-center justify-center rounded-[14px] transition-colors",
                  active
                    ? "text-[var(--accent-ink)]"
                    : "text-[var(--ink-muted)] hover:bg-[var(--bg-subtle)] hover:text-[var(--ink)]",
                )}
              >
                {active && (
                  <motion.span
                    layoutId="rail-pill"
                    className="absolute inset-0 rounded-[14px] bg-[var(--accent)]"
                    transition={{ type: "spring", stiffness: 420, damping: 34 }}
                  />
                )}
                <Icon className="relative z-10 h-[19px] w-[19px]" strokeWidth={1.9} />
              </Link>
            );
          })}
        </nav>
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
          {NAV_ITEMS.map(({ href, label, icon: Icon }) => {
            const active = isActive(href);
            return (
              <Link
                key={href}
                href={href}
                className={cn(
                  "relative flex items-center rounded-[13px] px-3 py-2.5 text-[14px] font-medium transition-colors",
                  collapsed ? "justify-center" : "gap-2.5",
                  active
                    ? "font-semibold text-[var(--accent-ink)]"
                    : "text-[var(--ink-muted)] hover:bg-[var(--bg-subtle)] hover:text-[var(--ink)]",
                )}
              >
                {active && (
                  <motion.span
                    layoutId="sidebar-pill"
                    className="absolute inset-0 rounded-[13px] bg-[var(--accent)]"
                    transition={{ type: "spring", stiffness: 420, damping: 34 }}
                  />
                )}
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
        <main className="mx-auto w-full max-w-[840px] px-4 pt-5 pb-28 sm:px-6 md:pt-8 md:pb-12">
          <PullToRefresh />
          {children}
        </main>
      </div>

      {/* Soft fade scrim under mobile floating dock */}
      <div
        aria-hidden="true"
        className="pointer-events-none fixed inset-x-0 bottom-0 z-20 h-24 bg-gradient-to-t from-[var(--bg-canvas)] via-[var(--bg-canvas)]/85 to-transparent md:hidden"
      />

      {/* mintday-style floating pill dock with centered + button (< 768px) */}
      <nav
        aria-label="Mobile navigation"
        className="surface-dock fixed bottom-[max(14px,env(safe-area-inset-bottom))] left-1/2 z-30 flex -translate-x-1/2 items-center gap-1 px-2 py-1.5 md:hidden"
      >
        {LEFT_MOBILE.map(({ href, label, icon: Icon }) => {
          const active = isActive(href);
          return (
            <Link
              key={href}
              href={href}
              className={cn(
                "relative flex flex-col items-center justify-center rounded-full px-3.5 py-1.5 text-[11px] font-medium transition-all active:scale-95",
                active ? "font-semibold text-[var(--ink)]" : "text-[var(--ink-muted)]",
              )}
            >
              {active && (
                <motion.span
                  layoutId="mobile-pill"
                  className="absolute inset-0 rounded-full bg-[var(--bg-subtle)]"
                  transition={{ type: "spring", stiffness: 460, damping: 36 }}
                />
              )}
              <Icon className="relative z-10 h-[18px] w-[18px]" strokeWidth={active ? 2.2 : 1.85} />
              <span className="relative z-10 mt-0.5">{label}</span>
            </Link>
          );
        })}

        <button
          type="button"
          aria-label="Quick add item"
          onClick={() => {
            if (pathname === "/") {
              window.dispatchEvent(new CustomEvent("kinsena:quick-add"));
            } else {
              router.push("/?add=1");
            }
          }}
          className="mx-1.5 -my-1 flex h-[52px] w-[52px] shrink-0 items-center justify-center rounded-full bg-[var(--brand-mint)] text-[var(--brand-accent-ink)] ring-[3px] ring-[var(--bg-surface)] shadow-[0_8px_20px_-4px_rgba(17,34,27,0.34)] transition-transform hover:brightness-95 active:scale-90"
        >
          <Plus className="h-6 w-6" strokeWidth={2.6} />
        </button>

        {RIGHT_MOBILE.map(({ href, label, icon: Icon }) => {
          const active = isActive(href);
          return (
            <Link
              key={href}
              href={href}
              className={cn(
                "relative flex flex-col items-center justify-center rounded-full px-3.5 py-1.5 text-[11px] font-medium transition-all active:scale-95",
                active ? "font-semibold text-[var(--ink)]" : "text-[var(--ink-muted)]",
              )}
            >
              {active && (
                <motion.span
                  layoutId="mobile-pill"
                  className="absolute inset-0 rounded-full bg-[var(--bg-subtle)]"
                  transition={{ type: "spring", stiffness: 460, damping: 36 }}
                />
              )}
              <Icon className="relative z-10 h-[18px] w-[18px]" strokeWidth={active ? 2.2 : 1.85} />
              <span className="relative z-10 mt-0.5">{label}</span>
            </Link>
          );
        })}
      </nav>
    </div>
  );
}
