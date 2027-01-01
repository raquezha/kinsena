import { api } from "@/lib/api";
import type {
  ActivityEvent,
  Destination,
  HistorySummary,
  Payday,
  Settings,
  TemplateItem,
} from "@/lib/types";

export interface HistoryBootstrapResult {
  closed: Payday[] | null;
  historySummary: HistorySummary | null;
  activity: ActivityEvent[] | null;
  settings: Settings | null;
  destinations: Destination[] | null;
  templates: TemplateItem[] | null;
  loadError: string | null;
}

/**
 * Fetches all six History bootstrap endpoints once in parallel using
 * `Promise.allSettled`, so a partial failure never hides the rest of the page.
 */
export async function fetchHistoryBootstrap(): Promise<HistoryBootstrapResult> {
  const [pRes, hsRes, aRes, sRes, dRes, tRes] = await Promise.allSettled([
    api.get<Payday[]>("/api/v1/paydays?closed=true"),
    api.get<HistorySummary>("/api/v1/history/summary"),
    api.get<ActivityEvent[]>("/api/v1/feed"),
    api.get<Settings>("/api/v1/settings"),
    api.get<Destination[]>("/api/v1/destinations"),
    api.get<TemplateItem[]>("/api/v1/defaults"),
  ]);

  const failed: string[] = [];
  let closed: Payday[] | null = null;
  if (pRes.status === "fulfilled") {
    closed = pRes.value;
  } else {
    const msg = pRes.reason instanceof Error ? pRes.reason.message : "unknown error";
    failed.push(`paydays (${msg})`);
  }

  let activity: ActivityEvent[] | null = null;
  if (aRes.status === "fulfilled") {
    activity = aRes.value;
  } else {
    const msg = aRes.reason instanceof Error ? aRes.reason.message : "unknown error";
    failed.push(`activity (${msg})`);
  }

  return {
    closed,
    historySummary: hsRes.status === "fulfilled" ? hsRes.value : null,
    activity,
    settings: sRes.status === "fulfilled" ? sRes.value : null,
    destinations: dRes.status === "fulfilled" ? dRes.value : null,
    templates: tRes.status === "fulfilled" ? tRes.value : null,
    loadError: failed.length > 0 ? `Could not load ${failed.join(" and ")}.` : null,
  };
}
