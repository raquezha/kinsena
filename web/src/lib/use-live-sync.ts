"use client";

import { useEffect, useRef } from "react";

export function useLiveSync(
  onChanged: () => void,
  onStatusChange?: (status: "online" | "offline") => void,
) {
  const cbRef = useRef(onChanged);
  const statusRef = useRef(onStatusChange);

  useEffect(() => {
    cbRef.current = onChanged;
  }, [onChanged]);

  useEffect(() => {
    statusRef.current = onStatusChange;
  }, [onStatusChange]);

  useEffect(() => {
    const onManualRefresh = () => cbRef.current();
    const onOnline = () => statusRef.current?.("online");
    const onOffline = () => statusRef.current?.("offline");
    window.addEventListener("kinsena:refresh", onManualRefresh);
    window.addEventListener("online", onOnline);
    window.addEventListener("offline", onOffline);

    if (typeof navigator !== "undefined" && !navigator.onLine) {
      statusRef.current?.("offline");
    }

    if (typeof EventSource === "undefined") {
      return () => {
        window.removeEventListener("kinsena:refresh", onManualRefresh);
        window.removeEventListener("online", onOnline);
        window.removeEventListener("offline", onOffline);
      };
    }
    const clientId =
      typeof crypto !== "undefined" && "randomUUID" in crypto
        ? crypto.randomUUID()
        : `web-${Math.random().toString(36).slice(2)}`;
    const es = new EventSource(`/api/v1/sync/events?client=${encodeURIComponent(clientId)}`, {
      withCredentials: true,
    });
    const handler = () => {
      window.dispatchEvent(new Event("kinsena:workspace-changed"));
      cbRef.current();
    };
    es.addEventListener("changed", handler);
    es.onopen = () => statusRef.current?.("online");
    es.onerror = () => statusRef.current?.("offline");
    return () => {
      window.removeEventListener("kinsena:refresh", onManualRefresh);
      window.removeEventListener("online", onOnline);
      window.removeEventListener("offline", onOffline);
      es.removeEventListener("changed", handler);
      es.close();
    };
  }, []);
}
