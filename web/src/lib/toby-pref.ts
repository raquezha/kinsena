import { useSyncExternalStore } from "react";

/** Whether Toby (the sidebar companion and the empty-state sprites) is shown. OFF unless the user opts in. */
export const TOBY_PREF_KEY = "kinsena.toby.enabled";
export const TOBY_PREF_EVENT = "kinsena:toby-pref";

type ReadableStorage = Pick<Storage, "getItem">;

/** Only an explicit "1"/"true" turns Toby on; a missing, malformed or unreadable value means off. */
export function parseTobyPref(raw: string | null | undefined): boolean {
  return raw === "1" || raw === "true";
}

export function readTobyPref(storage?: ReadableStorage | null): boolean {
  try {
    const s = storage ?? (typeof window === "undefined" ? null : window.localStorage);
    return s ? parseTobyPref(s.getItem(TOBY_PREF_KEY)) : false;
  } catch {
    return false;
  }
}

/** Save the preference and tell every mounted listener in this tab (other tabs get the storage event). */
export function setTobyPref(enabled: boolean): void {
  if (typeof window === "undefined") return;
  try {
    window.localStorage.setItem(TOBY_PREF_KEY, enabled ? "1" : "0");
  } catch {}
  window.dispatchEvent(new Event(TOBY_PREF_EVENT));
}

function subscribe(cb: () => void) {
  const onStorage = (e: StorageEvent) => {
    if (e.key === null || e.key === TOBY_PREF_KEY) cb();
  };
  window.addEventListener(TOBY_PREF_EVENT, cb);
  window.addEventListener("storage", onStorage);
  return () => {
    window.removeEventListener(TOBY_PREF_EVENT, cb);
    window.removeEventListener("storage", onStorage);
  };
}

/** Live preference. Always false on the server and during hydration, so Toby never flashes in. */
export function useTobyEnabled(): boolean {
  return useSyncExternalStore(subscribe, () => readTobyPref(), () => false);
}
