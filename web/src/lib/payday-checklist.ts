import { effectiveItemAmount } from "./item-amount.ts";
import type { RouteItem } from "./types.ts";

type ChecklistItem = Pick<RouteItem, "decision" | "isDone" | "fullAmount" | "fullAmountExpr" | "chosenAmount">;

/** Missing input differs from an explicit zero or a selected positive amount. */
export function needsItemAmount(item: ChecklistItem) {
  return item.decision !== "SKIPPED" && effectiveItemAmount(item) === 0
    && item.fullAmount === 0 && !item.fullAmountExpr;
}

/** Effective plans and checked amounts are reservations, not evidence of payment. */
export function summarizeChecklist<T extends ChecklistItem>(items: readonly T[]) {
  const open = items.filter(i => !i.isDone && i.decision !== "SKIPPED");
  const checked = items.filter(i => i.isDone && i.decision !== "SKIPPED");
  const skipped = items.filter(i => i.decision === "SKIPPED");
  const checkedAmount = checked.reduce((sum, item) => sum + effectiveItemAmount(item), 0);
  const openAmount = open.reduce((sum, item) => sum + effectiveItemAmount(item), 0);
  const blankCount = [...open, ...checked].filter(needsItemAmount).length;
  return {
    open, checked, skipped, checkedAmount, openAmount, blankCount,
    plannedAmount: checkedAmount + openAmount,
    totalCount: open.length + checked.length,
  };
}

/** A later load or selection invalidates all older asynchronous results. */
export function createPaydayLoadGate() {
  let revision = 0;
  let currentId: number | null = null;
  return {
    begin() { return ++revision; },
    isCurrent(request: number) { return request === revision; },
    select(id: number | null) { currentId = id; },
    selected() { return currentId; },
    matches(id: number | null | undefined) { return id != null && id === currentId; },
  };
}

/** Find newly created candidates after an ambiguous save; never auto-replay the write. */
export function findNewMatchingItems<T extends { id: number; name: string }>(
  items: readonly T[], priorIds: readonly number[], name: string,
) {
  const existing = new Set(priorIds);
  return items.filter(item => !existing.has(item.id) && item.name.toLowerCase() === name.toLowerCase());
}
