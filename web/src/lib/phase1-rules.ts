/** Pure Phase 1 financial rules shared by Web pages and unit tests. */

export type BudgetMode = "auto" | "excluded" | "budget";
export type TxKind = "EXPENSE" | "REFUND";

export interface MinimalDestination {
  id: number;
  kind: "ACCOUNT" | "BILLER";
}

export interface MinimalRouteItem {
  destinationId: number | null;
  hasKeptExpense?: boolean;
}

/**
 * Serializes the three-state budget participation choice for transaction requests.
 * - "auto": on create, omit budgetId on EXPENSE so the server auto-matches; on edit,
 *   send `autoBudget: true` so switching an excluded expense back to Automatic actually
 *   re-resolves the active budget instead of preserving NULL.
 *   Refunds default to explicit exclusion (`budgetId: null`) so unrelated budgets are
 *   never credited silently.
 * - "excluded": send explicit `budgetId: null`.
 * - "budget": send explicit `budgetId: <id>`.
 */
export function serializeBudgetChoice(
  mode: BudgetMode,
  budgetId: number | null,
  kind: TxKind,
  isEdit = false,
): { budgetId?: number | null; autoBudget?: boolean } {
  if (mode === "excluded") return { budgetId: null, autoBudget: false };
  if (mode === "budget" && budgetId !== null) return { budgetId, autoBudget: false };
  if (kind === "REFUND") return { budgetId: null, autoBudget: false };
  return isEdit ? { autoBudget: true } : {};
}

/**
 * Decides whether checking off a Payday item with Spending enabled should default
 * to recording a new purchase expense.
 * - Never guesses from destination names.
 * - Returns false when a kept expense already exists (prevents accidental duplicates).
 * - Returns false when routing to an ACCOUNT destination (transfers/savings/repayments
 *   are routing moves, not new purchases).
 */
export function shouldDefaultRecordTransaction(
  item: MinimalRouteItem,
  destinations: readonly MinimalDestination[],
): boolean {
  if (item.hasKeptExpense) return false;
  if (item.destinationId !== null) {
    const dest = destinations.find((d) => d.id === item.destinationId);
    if (dest?.kind === "ACCOUNT") return false;
  }
  return true;
}
