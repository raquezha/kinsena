import type { RouteItem } from "./types.ts";

export function localDay(date: Date) {
  return [date.getFullYear(), String(date.getMonth() + 1).padStart(2, "0"), String(date.getDate()).padStart(2, "0")].join("-");
}

// Only an explicit, valid calendar date on an outstanding item warrants a flag.
export function dueAttention(item: Pick<RouteItem, "dueDate" | "isDone" | "decision">, today: string) {
  const due = item.dueDate;
  if (!due || item.isDone || item.decision === "SKIPPED" || due > today) return null;
  const day = new Date(due + "T00:00:00Z");
  if (!Number.isFinite(day.getTime()) || day.toISOString().slice(0, 10) !== due) return null;
  return due === today ? "Due today" : "Past due";
}
