"use client";

import { useEffect, useRef } from "react";

export function useLiveSync(onChanged: () => void) {
  const cbRef = useRef(onChanged);

  useEffect(() => {
    cbRef.current = onChanged;
  }, [onChanged]);

  useEffect(() => {
    const onManualRefresh = () => cbRef.current();
    window.addEventListener("kinsena:refresh", onManualRefresh);

    if (typeof EventSource === "undefined") {
      return () => {
        window.removeEventListener("kinsena:refresh", onManualRefresh);
      };
    }
    const clientId =
      typeof crypto !== "undefined" && "randomUUID" in crypto
        ? crypto.randomUUID()
        : `web-${Math.random().toString(36).slice(2)}`;
    const es = new EventSource(`/api/v1/sync/events?client=${encodeURIComponent(clientId)}`, {
      withCredentials: true,
    });
    const handler = () => cbRef.current();
    es.addEventListener("changed", handler);
    return () => {
      window.removeEventListener("kinsena:refresh", onManualRefresh);
      es.removeEventListener("changed", handler);
      es.close();
    };
  }, []);
}
