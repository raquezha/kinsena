"use client";

import { useRouter } from "next/navigation";
import { type ReactNode, useEffect, useState } from "react";
import { AppShell } from "@/components/app-shell";
import { ApiError, api } from "@/lib/api";

export default function AppLayout({ children }: { children: ReactNode }) {
  const router = useRouter();
  const [checked, setChecked] = useState(false);

  useEffect(() => {
    let active = true;
    api
      .get("/api/v1/auth/session")
      .then(() => {
        if (active) setChecked(true);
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

  return <AppShell>{children}</AppShell>;
}
