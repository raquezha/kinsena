"use client";

import { usePathname, useRouter } from "next/navigation";
import { type ReactNode, useEffect, useState } from "react";
import { AppShell } from "@/components/app-shell";
import { SpendingPreference } from "@/lib/spending-pref";
import { dashboardSkeleton } from "@/lib/dashboard";
import type { Settings } from "@/lib/types";
import { ApiError, api } from "@/lib/api";

export default function AppLayout({ children }: { children: ReactNode }) {
  const router = useRouter();
  const pathname = usePathname();
  const [enabled, setEnabled] = useState(false);
  const [checked, setChecked] = useState(false);
  const [role, setRole] = useState("");

  useEffect(() => {
    let active = true;
    let latest = 0;
    const refresh = async () => {
      const request = ++latest;
      const prefs = await api.get<Settings>("/api/v1/settings");
      if (active && request === latest) setEnabled(prefs.spendingEnabled);
    };
    const sync = () => { void refresh().catch(() => {}); };
    window.addEventListener("focus", sync);
    window.addEventListener("kinsena:workspace-changed", sync);
    Promise.all([api.get<{ role: string }>("/api/v1/auth/session"), refresh().catch(() => {})])
      .then(([session]) => {
        if (active) { setRole(session.role); setChecked(true); }
      })
      .catch((err) => {
        if (active && err instanceof ApiError && err.status === 401) {
          router.replace("/login");
        } else if (active) {
          setChecked(true);
        }
      });
    return () => {
      active = false;
      window.removeEventListener("focus", sync);
      window.removeEventListener("kinsena:workspace-changed", sync);
    };
  }, [router]);

  const blocked = checked && !enabled && pathname.replace(/\/+$/, "") === "/spending";
  useEffect(() => {
    if (blocked) router.replace("/");
  }, [blocked, router]);

  if (!checked || blocked) return <main className="mx-auto max-w-[840px] p-5">{dashboardSkeleton}</main>;

  return (
    <SpendingPreference.Provider value={{ enabled, setEnabled }}>
      <AppShell>
        {role === "demo" && (
          <div
            role="status"
            className="mb-2 flex items-center justify-between px-1 text-xs text-[var(--ink-muted)]"
          >
            <span>Demo · Sample data</span>
            <button
              type="button"
              aria-label="Reset demo"
              className="min-h-11 min-w-11 shrink-0 font-medium underline underline-offset-2"
              onClick={() => {
                if (window.confirm("Reset this demo session?")) {
                  void api.post("/api/v1/auth/demo/reset").then(() => window.location.reload());
                }
              }}
            >
              Reset
            </button>
          </div>
        )}
        {children}
      </AppShell>
    </SpendingPreference.Provider>
  );
}
