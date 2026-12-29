"use client";

import { useCallback, useEffect, useState } from "react";
import { build, releases, serverUpdate, webUpdate } from "@/lib/updates";

const CACHE_KEY = "kinsena-update-cache-v1";
const CACHE_TTL_MS = 24 * 60 * 60 * 1000;

export interface UpdateRelease {
  installed: string;
  tag: string;
  order: number;
}

interface CachedUpdateState {
  checkedAtMs: number;
  build?: string;
  webChanged: boolean | null;
  release: UpdateRelease | null;
}

function readCache(): CachedUpdateState | null {
  if (typeof window === "undefined") return null;
  try {
    const raw = window.localStorage.getItem(CACHE_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as CachedUpdateState;
    if (typeof parsed?.checkedAtMs !== "number") return null;
    const age = Date.now() - parsed.checkedAtMs;
    if (age < 0 || age > CACHE_TTL_MS) return null;
    // Invalidate cache immediately if the running web bundle changed (e.g. after updating).
    if (build && parsed.build !== build) return null;
    return parsed;
  } catch {
    return null;
  }
}

function writeCache(state: CachedUpdateState) {
  if (typeof window === "undefined") return;
  try {
    window.localStorage.setItem(CACHE_KEY, JSON.stringify(state));
  } catch {
    // Ignore storage quota or privacy mode errors.
  }
}

export function useUpdateStatus({ checkServer }: { checkServer: boolean }) {
  const [checking, setChecking] = useState(false);
  const [webChanged, setWebChanged] = useState<boolean | null | undefined>(undefined);
  const [release, setRelease] = useState<UpdateRelease | null | undefined>(undefined);
  const [checkedAt, setCheckedAt] = useState<string>("");

  const check = useCallback(async (force = false) => {
    if (!force) {
      const cached = readCache();
      if (cached) {
        setWebChanged(cached.webChanged);
        if (checkServer) setRelease(cached.release);
        setCheckedAt(
          new Date(cached.checkedAtMs).toLocaleTimeString([], {
            hour: "numeric",
            minute: "2-digit",
          }),
        );
        return;
      }
    }

    setChecking(true);
    try {
      const [nextWeb, nextServer] = await Promise.all([
        webUpdate().catch(() => null),
        checkServer ? serverUpdate().catch(() => null) : Promise.resolve(undefined),
      ]);
      const now = Date.now();
      const cachedBefore = readCache();
      const mergedWeb =
        nextWeb === null ? (cachedBefore?.webChanged === true ? true : null) : nextWeb;
      const mergedRelease =
        nextServer === null || nextServer === undefined
          ? cachedBefore?.release && cachedBefore.release.order > 0
            ? cachedBefore.release
            : null
          : nextServer;

      setWebChanged((prev) => (nextWeb === null ? (prev === true ? true : null) : nextWeb));
      if (checkServer) {
        setRelease((prev) =>
          nextServer === null || nextServer === undefined
            ? prev && prev.order > 0
              ? prev
              : null
            : nextServer,
        );
      }
      setCheckedAt(
        new Date(now).toLocaleTimeString([], {
          hour: "numeric",
          minute: "2-digit",
        }),
      );
      if (checkServer && (nextWeb !== null || (nextServer !== null && nextServer !== undefined))) {
        writeCache({
          checkedAtMs: now,
          build: build || undefined,
          webChanged: mergedWeb,
          release: mergedRelease,
        });
      }
    } finally {
      setChecking(false);
    }
  }, [checkServer]);

  useEffect(() => {
    let active = true;
    void Promise.resolve().then(() => {
      if (active) return check(false);
    });
    return () => {
      active = false;
    };
  }, [check]);

  const serverUpdateAvailable = Boolean(checkServer && release && release.order > 0);
  const hasUpdate = webChanged === true || serverUpdateAvailable;
  const releaseUrl = serverUpdateAvailable && release ? `${releases}/tag/${release.tag}` : null;

  return {
    checking,
    webChanged,
    release,
    checkedAt,
    hasUpdate,
    serverUpdateAvailable,
    releaseUrl,
    check,
  };
}
