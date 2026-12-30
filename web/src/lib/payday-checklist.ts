import { effectiveItemAmount } from "./item-amount.ts";
import type { PaydayIncome, RouteItem } from "./types.ts";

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
  let ready = false;
  return {
    begin() { ready = false; return ++revision; },
    isCurrent(request: number) { return request === revision; },
    select(id: number | null) {
      if (currentId !== id) ready = false;
      currentId = id;
    },
    finish(request: number, accepted: boolean) {
      if (request === revision) ready = accepted;
    },
    canWrite(id: number | null | undefined) { return ready && id != null && id === currentId; },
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

export function sameOpenItemIds(items: readonly Pick<RouteItem, "id" | "decision" | "isDone">[], ids: readonly number[]) {
  const openIds = items.filter(item => !item.isDone && item.decision !== "SKIPPED").map(item => item.id);
  return ids.length === openIds.length && new Set(ids).size === ids.length
    && openIds.every(id => ids.includes(id));
}

export function findNewMatchingIncomes<T extends Pick<PaydayIncome, "id" | "source" | "amount" | "note">>(
  incomes: readonly T[], priorIds: readonly number[],
  expected: Pick<PaydayIncome, "source" | "amount" | "note">,
) {
  const existing = new Set(priorIds);
  return incomes.filter(income => !existing.has(income.id) && income.source === expected.source
    && income.amount === expected.amount && (income.note ?? "") === (expected.note ?? ""));
}

/** Per-item toggle lock: allows rapid checks on distinct items while blocking duplicates on the same item. */
export function canStartItemToggle(pendingIds: ReadonlySet<number>, itemId: number): boolean {
  return !pendingIds.has(itemId);
}
