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

  return <AppShell>{role === "demo" && <div className="rounded-xl bg-[var(--bg-subtle)] p-3 text-sm" role="status">Demo account · Fictional data. <button className="underline" onClick={() => { if (window.confirm("Reset this demo session?")) void api.post("/api/v1/auth/demo/reset").then(() => window.location.reload()); }}>Reset demo</button></div>}{children}</AppShell>;
}
