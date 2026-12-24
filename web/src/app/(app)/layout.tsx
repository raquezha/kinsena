"use client";

import { useRouter } from "next/navigation";
import { type ReactNode, useEffect, useState } from "react";
import { AppShell } from "@/components/app-shell";
import { ApiError, api } from "@/lib/api";

export default function AppLayout({ children }: { children: ReactNode }) {
  const router = useRouter();
  const [checked, setChecked] = useState(false);
  const [role, setRole] = useState("");

  useEffect(() => {
    let active = true;
    api
      .get<{ role: string }>("/api/v1/auth/session")
      .then((session) => {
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
    };
  }, [router]);

  if (!checked) {
    return (
      <div className="flex min-h-dvh items-center justify-center bg-[var(--bg-canvas)]">
        <div className="h-6 w-6 animate-spin rounded-full border-2 border-[var(--line-strong)] border-t-[var(--ink)]" />
      </div>
    );
  }

  return (
    <AppShell>
      {role === "demo" && (
        <div
          role="status"
          className="mb-5 flex flex-wrap items-center justify-between gap-x-3 gap-y-1 rounded-xl bg-[var(--bg-subtle)] px-4 py-2 text-sm text-[var(--ink)]"
        >
          <span>Demo account · Fictional data</span>
          <button
            type="button"
            className="min-h-11 shrink-0 font-medium underline underline-offset-2"
            onClick={() => {
              if (window.confirm("Reset this demo session?")) {
                void api.post("/api/v1/auth/demo/reset").then(() => window.location.reload());
              }
            }}
          >
            Reset demo
          </button>
        </div>
      )}
      {children}
    </AppShell>
  );
}
