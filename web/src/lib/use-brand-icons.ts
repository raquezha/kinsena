"use client";

import { useEffect, useMemo, useState } from "react";
import { api } from "@/lib/api";
import type { ResolvedBrandIcon } from "@/lib/types";

const cache = new Map<string, ResolvedBrandIcon | null>();

export function useBrandIcons(names: string[]): Record<string, ResolvedBrandIcon> {
  const key = useMemo(
    () =>
      Array.from(new Set(names.map((n) => n.trim()).filter(Boolean)))
        .sort()
        .join("\n"),
    [names],
  );
  const [icons, setIcons] = useState<Record<string, ResolvedBrandIcon>>({});

  useEffect(() => {
    if (!key) return;
    const list = key.split("\n");
    const missing = list.filter((n) => !cache.has(n));
    let alive = true;

    const applyFromCache = () => {
      const next: Record<string, ResolvedBrandIcon> = {};
      for (const name of list) {
        const val = cache.get(name);
        if (val) next[name] = val;
      }
      if (alive) setIcons(next);
    };

    if (missing.length === 0) {
      queueMicrotask(applyFromCache);
      return () => {
        alive = false;
      };
    }

    api
      .post<{ icons: Record<string, ResolvedBrandIcon> }>("/api/v1/icons/resolve", {
        names: missing,
      })
      .then((res) => {
        for (const name of missing) {
          cache.set(name, res.icons[name] ?? null);
        }
        applyFromCache();
      })
      .catch(() => {
        // leave fallback category icons
      });

    return () => {
      alive = false;
    };
  }, [key]);

  return icons;
}
