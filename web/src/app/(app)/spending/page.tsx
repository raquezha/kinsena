"use client";

import { useCallback, useEffect, useMemo, useRef, useState, type FormEvent } from "react";
import { ResponsiveSheet } from "@/components/responsive-sheet";
import { Select } from "@/components/ui-select";
import { CategoryIcon } from "@/components/category-icon";
import { spendingCategories as categories } from "@/lib/icon-catalog";
import { Plus, Pencil, ChevronDown, ChevronRight, ArrowUpRight, ArrowDownLeft,
  Tag, CalendarDays, Store, Wallet, CreditCard, NotebookPen, Trash2, ListPlus, Ruler } from "lucide-react";
import { api, currencySymbol, formatMoney, formatShortDate } from "@/lib/api";
import { useLiveSync } from "@/lib/use-live-sync";
import { dashboardClass, dashboardSkeleton, summaryAmount, summaryClass, summaryLabelClass } from "@/lib/dashboard";
import { cents, previewExpenses, isVisibleSpending, spendingProvenanceLabel, MEASUREMENT_UNITS, formatMeasurementLabel, formatBillingPeriodLabel } from "@/lib/spending";
import { serializeBudgetChoice, type BudgetMode } from "@/lib/phase1-rules";
import type { SpendingReview } from "@/lib/types";

type CurrencyTotal = { currency: string; totalExpenses: number; totalRefunds: number; netSpent: number };
type BudgetCurrencyStatus = "CONFIRMED" | "LEGACY_UNKNOWN";
type Budget = {
  paydayTitle: string | null; id: number; name: string; amount: number;
  currency: string | null; currencyStatus: BudgetCurrencyStatus;
  startDate: string; endDate: string;
  netSpent: number | null; remaining: number | null;
  mismatchedCurrencyCount: number; recordedByCurrency: CurrencyTotal[];
};
type Entry = {
  id: number; revision?: number; kind: "EXPENSE" | "REFUND"; amount: number; currency: string; category: string; merchant: string;
  paymentMethod: string; note: string; occurredOn: string; budgetId: number | null; budgetMode: BudgetMode;
  routeItemId: number | null; detachedFromRouteItemId?: number | null; source?: string | null;
  destinationId?: number | null; toDestinationId?: number | null;
  quantity: string; unit: string; billingPeriodStart: string; billingPeriodEnd: string;
};
type EntryForm = Omit<Entry, "id" | "amount"> & { amount: string };
type BudgetForm = Omit<Budget, "id" | "amount" | "netSpent" | "remaining" | "paydayTitle" | "currencyStatus" | "mismatchedCurrencyCount" | "recordedByCurrency"> & { amount: string };
const BUDGET_CURRENCIES = ["PHP", "USD", "EUR", "GBP", "JPY", "SGD", "AUD", "CAD", "HKD", "KRW", "MYR", "THB", "TWD", "VND", "IDR", "INR", "CNY", "NZD", "CHF"];

function localDate() {
  const now = new Date();
  return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}-${String(now.getDate()).padStart(2, "0")}`;
}
function amountText(amount: number) { return (amount / 100).toFixed(2); }
function defaultEntry(currency = "PHP"): EntryForm {
  return {
    kind: "EXPENSE", amount: "", currency, category: "Food", merchant: "", paymentMethod: "", note: "",
    occurredOn: localDate(), budgetId: null, budgetMode: "auto", routeItemId: null,
    quantity: "", unit: "", billingPeriodStart: "", billingPeriodEnd: "",
  };
}
function defaultBudget(currency = "PHP"): BudgetForm {
  const date = new Date();
  date.setDate(date.getDate() + 14);
  const end = `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
  return { name: "Everyday spending", amount: "", currency, startDate: localDate(), endDate: end };
}
function daysRemaining(end: string): number {
  const today = localDate();
  if (end < today) return 0;
  return Math.round((Date.parse(`${end}T00:00:00Z`) - Date.parse(`${today}T00:00:00Z`)) / 86400000) + 1;
}

type TxWire = {
  id: number; revision?: number; type: "EXPENSE" | "REFUND" | "INCOME" | "TRANSFER"; amount: number; currency: string; category: string; merchant: string;
  paymentMethod?: string | null; note: string; occurredOn: string; budgetId: number | null; routeItemId: number | null;
  detachedFromRouteItemId?: number | null; source?: string | null; destinationId?: number | null; toDestinationId?: number | null;
  quantity?: string | null; unit?: string | null; billingPeriodStart?: string | null; billingPeriodEnd?: string | null;
};
function fromTx(t: TxWire): Entry {
  const budgetId = t.budgetId ?? null;
  const budgetMode: BudgetMode = budgetId !== null ? "budget" : "excluded";
  return {
    id: t.id, revision: t.revision, destinationId: t.destinationId, toDestinationId: t.toDestinationId,
    kind: t.type === "REFUND" ? "REFUND" : "EXPENSE", amount: t.amount, currency: t.currency || "PHP", category: t.category,
    merchant: t.merchant, paymentMethod: t.paymentMethod ?? "", note: t.note, occurredOn: t.occurredOn,
    budgetId, budgetMode, routeItemId: t.routeItemId ?? null,
    detachedFromRouteItemId: t.detachedFromRouteItemId ?? null, source: t.source ?? null,
    quantity: t.quantity ?? "", unit: t.unit ?? "",
    billingPeriodStart: t.billingPeriodStart ?? "", billingPeriodEnd: t.billingPeriodEnd ?? "",
  };
}
function toTx(e: EntryForm, amount: number, isEdit = false) {
  return {
    type: e.kind,
    destinationId: e.destinationId,
    toDestinationId: e.toDestinationId,
    routeItemId: e.routeItemId,
    amount,
    category: e.category,
    merchant: e.merchant,
    paymentMethod: e.paymentMethod.trim() || null,
    quantity: e.quantity.trim() === "" ? null : e.quantity.trim(),
    unit: e.unit.trim() === "" ? null : e.unit.trim(),
    billingPeriodStart: e.billingPeriodStart.trim() === "" ? null : e.billingPeriodStart.trim(),
    billingPeriodEnd: e.billingPeriodEnd.trim() === "" ? null : e.billingPeriodEnd.trim(),
    note: e.note,
    occurredOn: e.occurredOn,
    ...(isEdit && e.revision !== undefined ? { expectedRevision: e.revision } : {}),
    ...serializeBudgetChoice(e.budgetMode, e.budgetId, e.kind, isEdit),
  };
}

export default function SpendingPage() {
  const [demo, setDemo] = useState(false);
  const amountRef = useRef<HTMLInputElement>(null);
  const [invalidAmount, setInvalidAmount] = useState(false);
  const [custom, setCustom] = useState(false);
  const [quick, setQuick] = useState(false);
  const [phrase, setPhrase] = useState("");
  const [reviewing, setReviewing] = useState<number | null>(null);
  const drafts = demo ? previewExpenses(phrase) : null;
  const [viewMode, setViewMode] = useState<"entries" | "categories" | "review">("entries");
  const byCategory = viewMode === "categories";
  const [reviewRaw, setReviewRaw] = useState<SpendingReview | null>(null);
  const [reviewLoadedKey, setReviewLoadedKey] = useState<string | null>(null);
  const [reviewError, setReviewError] = useState("");
  const [reviewCategory, setReviewCategory] = useState<string>("");
  const [reviewStart, setReviewStart] = useState<string>("");
  const [reviewEnd, setReviewEnd] = useState<string>("");
  const [reviewCurrency, setReviewCurrency] = useState<string>("");
  const [reviewRefreshKey, setReviewRefreshKey] = useState(0);
  const [reviewSheetOpen, setReviewSheetOpen] = useState(false);
  const reviewReqSeq = useRef(0);
  const reviewQueryKey = `${reviewCategory}|${reviewStart}|${reviewEnd}|${reviewCurrency}|${reviewRefreshKey}`;
  const review = reviewLoadedKey === reviewQueryKey ? reviewRaw : null;
  const reviewLoading = (viewMode === "review" || reviewSheetOpen) && !reviewError && reviewLoadedKey !== reviewQueryKey;
  const [budgets, setBudgets] = useState<Budget[]>([]);
  const [entries, setEntries] = useState<Entry[]>([]);
  const [selected, setSelected] = useState<number | "all" | null>(null);
  const [currency, setCurrency] = useState("PHP");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);
  const [entryOpen, setEntryOpen] = useState(false);
  const [entryId, setEntryId] = useState<number | null>(null);
  const [entry, setEntry] = useState<EntryForm>(defaultEntry);
  const [budgetOpen, setBudgetOpen] = useState(false);
  const [budgetId, setBudgetId] = useState<number | null>(null);
  const [budget, setBudget] = useState<BudgetForm>(defaultBudget);
  const [confirmCurrencyChoice, setConfirmCurrencyChoice] = useState("PHP");
  const [confirmingCurrency, setConfirmingCurrency] = useState(false);
  const [recap, setRecap] = useState<{
    budgetId: number;
    name: string;
    startDate: string;
    endDate: string;
    budgetAmount: number;
    currency: string | null;
    currencyStatus: BudgetCurrencyStatus;
    totalExpenses: number | null;
    totalRefunds: number | null;
    netSpent: number | null;
    remaining: number | null;
    percentUsed: number | null;
    isOverspent: boolean | null;
    mismatchedCurrencyCount: number;
    recordedByCurrency: CurrencyTotal[];
    topCategories: { category: string; amount: number }[];
    paydayVariance: {
      paydayId: number;
      paydayTitle: string;
      paydayCurrency?: string | null;
      plannedTotal: number | null;
      actualTotal: number | null;
      variance: number | null;
      mismatchedCurrencyCount: number;
      bills: {
        routeItemId: number;
        name: string;
        plannedAmount: number;
        actualAmount: number;
        actualCurrency: string;
        isCurrencyMismatch: boolean;
        variance: number | null;
      }[];
    } | null;
  } | null>(null);
  const [recapOpen, setRecapOpen] = useState(false);
  const [recapTargetId, setRecapTargetId] = useState<string>("");
  const [recapError, setRecapError] = useState("");
  const [carryingOver, setCarryingOver] = useState(false);

  async function openRecap(id: number) {
    setRecapError("");
    try {
      const data = await api.get<NonNullable<typeof recap>>(`/api/v1/spending/budgets/${id}/recap`);
      setRecap(data);
      const other = budgets.find(b => b.id !== id);
      setRecapTargetId(other ? other.id.toString() : "");
      setRecapOpen(true);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not load recap.");
    }
  }

  async function applyCarryover() {
    if (!recap || !recapTargetId || carryingOver) return;
    setCarryingOver(true);
    setRecapError("");
    try {
      await api.post(`/api/v1/spending/budgets/${recap.budgetId}/carryover`, {
        targetBudgetId: Number(recapTargetId),
      });
      await load();
      setRecapOpen(false);
    } catch (err) {
      setRecapError(err instanceof Error ? err.message : "Could not carry over remaining balance.");
    } finally {
      setCarryingOver(false);
    }
  }

  const load = useCallback(async () => {
    const [nextBudgets, nextEntries] = await Promise.all([
      api.get<Budget[]>("/api/v1/spending/budgets"), api.get<TxWire[]>("/api/v1/transactions"),
    ]);
    setBudgets(nextBudgets);
    setEntries(nextEntries.filter(isVisibleSpending).map(fromTx));
    setSelected(current => {
      if (current === "all" || (current !== null && nextBudgets.some(b => b.id === current))) return current;
      return nextBudgets.find(b => b.startDate <= localDate() && b.endDate >= localDate())?.id ?? nextBudgets[0]?.id ?? "all";
    });
    setReviewRefreshKey(k => k + 1);
  }, [setReviewRefreshKey]);

  useEffect(() => {
    if (viewMode !== "review" && !reviewSheetOpen) return;
    let alive = true;
    const params = new URLSearchParams();
    if (reviewCategory.trim()) params.set("category", reviewCategory.trim());
    if (reviewStart.trim()) params.set("startDate", reviewStart.trim());
    if (reviewEnd.trim()) params.set("endDate", reviewEnd.trim());
    if (reviewCurrency.trim()) params.set("currency", reviewCurrency.trim());
    const qs = params.toString();
    const seq = ++reviewReqSeq.current;
    api.get<SpendingReview>(`/api/v1/spending/review${qs ? `?${qs}` : ""}`)
      .then(data => {
        if (alive && seq === reviewReqSeq.current) {
          setReviewRaw(data);
          setReviewLoadedKey(reviewQueryKey);
          setReviewError("");
        }
      })
      .catch(err => {
        if (alive && seq === reviewReqSeq.current) {
          setReviewRaw(null);
          setReviewLoadedKey(null);
          setReviewError(err instanceof Error ? err.message : "Could not load recorded-expense review.");
        }
      });
    return () => { alive = false; };
  }, [viewMode, reviewSheetOpen, reviewCategory, reviewStart, reviewEnd, reviewCurrency, reviewRefreshKey, reviewQueryKey]);

  useEffect(() => {
    let active = true;
    api.get<{ role: string }>("/api/v1/auth/session")
      .then(session => { if (active) setDemo(session.role === "demo"); })
      .catch(() => {});
    Promise.all([
      api.get<Budget[]>("/api/v1/spending/budgets"), api.get<TxWire[]>("/api/v1/transactions"),
      api.get<{ currency: string }>("/api/v1/settings"),
    ]).then(([nextBudgets, nextEntries, settings]) => {
      if (!active) return;
      const visibleEntries = nextEntries.filter(isVisibleSpending).map(fromTx);
      setBudgets(nextBudgets); setEntries(visibleEntries); setCurrency(settings.currency); setConfirmCurrencyChoice(settings.currency);
      const params = new URLSearchParams(window.location.search);
      const requested = Number(params.get("budget"));
      const editReq = Number(params.get("edit"));
      const linked = nextBudgets.find(b => b.id === requested);
      const targetEntry = editReq > 0 ? visibleEntries.find(e => e.id === editReq) : undefined;
      if (targetEntry) {
        const { revision, kind, amount, currency: entryCurrency, category, merchant, paymentMethod, note, occurredOn, budgetId, budgetMode, routeItemId, detachedFromRouteItemId, source, destinationId, toDestinationId, quantity, unit, billingPeriodStart, billingPeriodEnd } = targetEntry;
        setEntryId(targetEntry.id);
        setEntry({ revision, kind, amount: amountText(amount), currency: entryCurrency, category, merchant, paymentMethod, note, occurredOn, budgetId, budgetMode, routeItemId, detachedFromRouteItemId, source, destinationId, toDestinationId, quantity, unit, billingPeriodStart, billingPeriodEnd });
        setEntryOpen(true);
      }
      setSelected(linked?.id ?? (targetEntry ? "all" : undefined) ?? nextBudgets.find(b => b.startDate <= localDate() && b.endDate >= localDate())?.id ?? nextBudgets[0]?.id ?? "all");
    }).catch(() => { if (active) setError("Could not load spending. Try refreshing."); })
      .finally(() => { if (active) setLoading(false); });
    return () => { active = false; };
  }, []);
  useLiveSync(() => { void load().catch(() => setError("Could not refresh spending.")); });
  const addEntry = useCallback(() => {
    setInvalidAmount(false); setCustom(false);
    setQuick(false); setPhrase(""); setReviewing(null);
    setEntryId(null); setEntry(defaultEntry(currency)); setEntryOpen(true); setBudgetOpen(false); setError("");
  }, [currency]);
  useEffect(() => {
    window.addEventListener("kinsena:add-expense", addEntry);
    return () => window.removeEventListener("kinsena:add-expense", addEntry);
  }, [addEntry]);

  const current = budgets.find(b => b.id === selected);
  const visible = useMemo(
    () =>
      current
        ? entries.filter(
            (e) =>
              e.budgetId === current.id ||
              (e.budgetId === null &&
                (e.routeItemId !== null || e.detachedFromRouteItemId != null || e.source === "PAYDAY") &&
                e.occurredOn >= current.startDate &&
                e.occurredOn <= current.endDate),
          )
        : entries,
    [current, entries],
  );
  const categoriesTotal = useMemo(() => {
    const totals = new Map<string, number>();
    if (current && current.currency === null) return [];
    const targetCurrency = current?.currency ?? currency;
    const scoped = (current ? entries.filter((e) => e.budgetId === current.id) : entries)
      .filter((e) => e.currency.toUpperCase() === targetCurrency.toUpperCase());
    for (const e of scoped) totals.set(e.category, (totals.get(e.category) ?? 0) + (e.kind === "REFUND" ? -e.amount : e.amount));
    return [...totals.entries()].sort((a, b) => b[1] - a[1]);
  }, [current, entries, currency]);
  const budgetCurrencyKnown = current ? current.currency !== null && current.netSpent !== null && current.remaining !== null : true;
  const budgetCurrency = current?.currency ?? currency;
  const remaining = current && current.remaining !== null ? current.remaining : 0;
  const days = current ? daysRemaining(current.endDate) : 0;
  const hasStarted = current ? current.startDate <= localDate() : false;
  const previewDate = quick ? localDate() : entry.occurredOn;
  const previewAmount = quick ? drafts?.reduce((sum, d) => sum + d.amount, 0) : cents(entry.amount);
  const projected = demo && entryId === null && entry.kind === "EXPENSE" && previewAmount &&
    current && budgetCurrencyKnown && hasStarted && days > 0 && previewDate >= current.startDate && previewDate <= current.endDate
    ? remaining - previewAmount : null;
  const inputClass = "mt-1 w-full rounded-xl border border-[var(--line)] bg-[var(--bg-canvas)] px-3 py-2.5 text-[15px] text-[var(--ink)]";
  const secondary = "min-h-11 rounded-full border border-[var(--line)] px-4 py-2 text-sm font-semibold text-[var(--ink)]";
  const primary = "min-h-11 rounded-full bg-[var(--ink)] px-4 py-2.5 text-sm font-semibold text-[var(--bg-canvas)] transition-transform active:scale-[0.98] focus-visible:ring-2 focus-visible:ring-[var(--accent)] focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--bg-canvas)] focus-visible:outline-none disabled:opacity-50";

  function closeBudget() {
    setError("");
    setBudgetOpen(false);
  }
  function closeEntry() {
    setQuick(false); setReviewing(null); setInvalidAmount(false); setError("");
    setPhrase(""); setEntryOpen(false);
  }
  function editEntry(e: Entry) {
    setCustom(!categories.includes(e.category)); setInvalidAmount(false);
    setQuick(false); setReviewing(null); setEntryId(e.id);
    const { revision, kind, amount, currency: entryCurrency, category, merchant, paymentMethod, note, occurredOn, budgetId, budgetMode, routeItemId, detachedFromRouteItemId, source, destinationId, toDestinationId, quantity, unit, billingPeriodStart, billingPeriodEnd } = e;
    setEntry({ revision, kind, amount: amountText(amount), currency: entryCurrency, category, merchant, paymentMethod, note, occurredOn, budgetId, budgetMode, routeItemId, detachedFromRouteItemId, source, destinationId, toDestinationId, quantity, unit, billingPeriodStart, billingPeriodEnd });
    setEntryOpen(true); setBudgetOpen(false); setError("");
  }
  function editBudget(b?: Budget) {
    setReviewing(null);
    setBudgetId(b?.id ?? null);
    setBudget(b ? { name: b.name, amount: amountText(b.amount), currency: b.currency, startDate: b.startDate, endDate: b.endDate } : defaultBudget(currency));
    setConfirmCurrencyChoice(b?.currency ?? currency);
    setBudgetOpen(true); setEntryOpen(false); setError("");
  }
  async function confirmBudgetCurrency(id: number, code: string) {
    if (confirmingCurrency) return;
    setConfirmingCurrency(true);
    setError("");
    try {
      await api.post(`/api/v1/spending/budgets/${id}/confirm-currency`, { currency: code });
      await load();
      setBudget(prev => ({ ...prev, currency: code }));
    } catch (e) {
      setError(e instanceof Error ? e.message : "Could not confirm budget currency.");
    } finally {
      setConfirmingCurrency(false);
    }
  }
  async function saveEntry(event: FormEvent) {
    event.preventDefault();
    if (quick || saving) return;
    const amount = cents(entry.amount);
    if (!amount) {
      setInvalidAmount(true);
      amountRef.current?.focus();
      return;
    }
    setSaving(true); setError("");
    try {
      if (entryId === null) await api.post("/api/v1/transactions", toTx(entry, amount, false));
      else await api.put(`/api/v1/transactions/${entryId}`, toTx(entry, amount, true));
      const pending = reviewing !== null && drafts ? drafts.filter((_, i) => i !== reviewing) : [];
      setReviewing(null);
      if (pending.length) {
        setPhrase(pending.map(d => [amountText(d.amount), d.merchant, d.paymentMethod].join(" ").trim()).join(", "));
        setEntry(defaultEntry());
        setCustom(false);
        setQuick(true);
      } else {
        setEntryOpen(false);
        setPhrase("");
      }
      await load();
    } catch (e) { setError(e instanceof Error ? e.message : "Could not save entry."); }
    finally { setSaving(false); }
  }
  async function saveBudget(event: FormEvent) {
    event.preventDefault();
    const amount = cents(budget.amount);
    if (amount === null) { setError("Enter a valid budget with up to two decimal places."); return; }
    setSaving(true); setError("");
    try {
      if (budgetId === null) {
        const created = await api.post<{ id: number }>("/api/v1/spending/budgets", { ...budget, amount });
        await load(); setSelected(created.id);
      } else { await api.put(`/api/v1/spending/budgets/${budgetId}`, { ...budget, amount }); await load(); }
      setBudgetOpen(false);
    } catch (e) { setError(e instanceof Error ? e.message : "Could not save budget."); }
    finally { setSaving(false); }
  }
  async function removeEntry(id: number) {
    if (!window.confirm("Delete this entry?")) return;
    setSaving(true); setError("");
    try { await api.del(`/api/v1/transactions/${id}`); setEntryOpen(false); await load(); }
    catch { setError("Could not delete entry."); }
    finally { setSaving(false); }
  }
  async function removeBudget(b: Budget) {
    if (saving || !window.confirm("Delete this budget? Your spending entries will be kept.")) return;
    setSaving(true); setError("");
    try { await api.del(`/api/v1/spending/budgets/${b.id}`); setBudgetOpen(false); await load(); }
    catch { setError("Could not delete budget."); }
    finally { setSaving(false); }
  }

  if (loading) return dashboardSkeleton;

  return (
    <div className={dashboardClass}>
      <div className="flex items-center justify-between gap-2">
        <h1 className="page-title">Spending</h1>
        <button className={primary + " inline-flex shrink-0 items-center gap-1 max-[360px]:px-3"} onClick={addEntry}>
          <Plus className="size-4" />Add expense
        </button>
      </div>
      {!entryOpen && !budgetOpen && error && <p role="alert" className="rounded-xl bg-[var(--danger-soft)] p-3 text-sm text-[var(--danger)]">{error}</p>}
      <div className="flex items-center gap-3">
        {budgets.length > 0 && (
          <div className="relative min-w-0 flex-1">
            <select aria-label="Period" className="surface-card h-12 w-full appearance-none rounded-full pl-4 pr-11 text-sm font-semibold forced-colors:appearance-auto"
              value={selected ?? "all"} onChange={e => setSelected(e.target.value === "all" ? "all" : Number(e.target.value))}>
              {budgets.map(b => (
                <option key={b.id} value={b.id}>{formatShortDate(b.startDate)} – {formatShortDate(b.endDate)}{b.endDate.slice(0,4) !== localDate().slice(0,4) ? " " + b.endDate.slice(0,4) : ""}</option>
              ))}
              <option value="all">All entries</option>
            </select>
            <ChevronDown aria-hidden="true" className="pointer-events-none absolute top-1/2 right-4 size-4 -translate-y-1/2 text-[var(--ink-muted)] forced-colors:hidden" />
          </div>
        )}
        <button className={secondary + " inline-flex min-h-12 min-w-12 items-center justify-center gap-2"} onClick={() => editBudget()} aria-label="Create budget">
          <Plus className="size-4" /><span className={budgets.length ? "max-[380px]:sr-only" : ""}>Budget</span>
        </button>
      </div>

      {current && (
        <section className={summaryClass}>
          <div className="flex items-center justify-between gap-2">
            <h2 className={summaryLabelClass}>
              {!budgetCurrencyKnown ? "Budget left" : remaining < 0 ? "Over budget" : "Budget left"}
            </h2>
            <button aria-label="Edit budget" className="-my-3 flex min-h-11 min-w-11 items-center justify-end gap-1 text-xs font-semibold text-[var(--ink-muted)]" onClick={() => editBudget(current)}>
              <span className="max-w-[38vw] truncate sm:max-w-60">{current.name}</span><Pencil className="size-3.5" />
            </button>
          </div>
          {!budgetCurrencyKnown ? (
            <div className="mt-1 space-y-3">
              <p className="font-display text-3xl font-bold tracking-tight text-[var(--ink)]">Unavailable</p>
              <p className="text-xs text-[var(--ink-muted)]">
                Confirm your existing budget&apos;s currency to continue. Your current setting is {currency}.
              </p>
              {current.recordedByCurrency.length > 0 && (
                <p className="tabular text-xs text-[var(--ink-muted)]">
                  Recorded separately: {current.recordedByCurrency.map(c => formatMoney(c.netSpent, c.currency)).join(" · ")}
                </p>
              )}
              <div className="flex flex-wrap items-center gap-2">
                <select
                  aria-label="Confirm budget currency"
                  className="h-11 min-w-28 rounded-full border border-[var(--line)] bg-[var(--bg-canvas)] px-4 text-sm font-semibold text-[var(--ink)]"
                  value={confirmCurrencyChoice}
                  onChange={e => setConfirmCurrencyChoice(e.target.value)}
                >
                  {[...new Set([currency, ...BUDGET_CURRENCIES])].map(code => (
                    <option key={code} value={code}>{code}</option>
                  ))}
                </select>
                <button
                  type="button"
                  disabled={confirmingCurrency}
                  onClick={() => void confirmBudgetCurrency(current.id, confirmCurrencyChoice)}
                  className={primary}
                >
                  {confirmingCurrency ? "Confirming..." : "Confirm currency"}
                </button>
              </div>
            </div>
          ) : (
            <>
              {summaryAmount(formatMoney(Math.abs(remaining), budgetCurrency))}
              <p className="tabular mt-1.5 text-xs text-[var(--ink-muted)]">
                {formatMoney(current.netSpent ?? 0, budgetCurrency)} spent of {formatMoney(current.amount, budgetCurrency)}
              </p>
              {current.mismatchedCurrencyCount > 0 && (
                <p className="mt-1 text-xs text-[var(--ink-muted)]">
                  {current.mismatchedCurrencyCount} {current.mismatchedCurrencyCount === 1 ? "entry" : "entries"} in another currency excluded from this budget total.
                </p>
              )}
              <div className="my-4 h-2 overflow-hidden rounded-full bg-[var(--bg-subtle)]">
                <div className="h-full rounded-full bg-[var(--accent)]" style={{ width: `${current.amount ? Math.min(100, Math.max(0, (current.netSpent ?? 0) / current.amount * 100)) : 0}%` }} />
              </div>
              <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
                <span className="flex items-baseline gap-2">
                  {!hasStarted ? "Upcoming" : days === 0 ? "Ended" : <>
                    <strong className="tabular text-xs">{formatMoney(Math.floor(Math.max(0, remaining) / days), budgetCurrency)} / day</strong>
                    <span className="text-[var(--ink-muted)]">{days} {days === 1 ? "day" : "days"} left</span>
                  </>}
                </span>
                <button
                  type="button"
                  className="rounded-full px-3 py-1 text-xs font-semibold text-[var(--accent)] hover:bg-[var(--bg-subtle)]"
                  onClick={() => void openRecap(current.id)}
                >
                  Recap
                </button>
              </div>
            </>
          )}
        </section>
      )}

      <ResponsiveSheet
        open={recapOpen}
        onOpenChange={open => { if (!open && !carryingOver) setRecapOpen(false); }}
        title={recap ? `${recap.name} recap` : "Spending recap"}
        description={recap ? `${formatShortDate(recap.startDate)} to ${formatShortDate(recap.endDate)}` : undefined}
      >
        {recap && (
          <div className="space-y-5">
            {recap.currency === null || recap.netSpent === null || recap.remaining === null || recap.percentUsed === null ? (
              <div className="rounded-[16px] bg-[var(--bg-canvas)] p-4">
                <p className="text-xs text-[var(--ink-muted)]">Remaining</p>
                <p className="mt-0.5 text-2xl font-bold text-[var(--ink)]">Unavailable</p>
                <p className="mt-1 text-xs text-[var(--ink-muted)]">
                  Confirm this budget&apos;s currency before viewing remaining balance or carryover.
                </p>
                {recap.recordedByCurrency.length > 0 && (
                  <p className="tabular mt-2 text-xs text-[var(--ink-muted)]">
                    Recorded separately: {recap.recordedByCurrency.map(c => formatMoney(c.netSpent, c.currency)).join(" · ")}
                  </p>
                )}
              </div>
            ) : (
            <div className="rounded-[16px] bg-[var(--bg-canvas)] p-4">
              <p className="text-xs text-[var(--ink-muted)]">
                {recap.isOverspent ? "Over budget" : "Remaining"}
              </p>
              <p className={`tabular mt-0.5 text-2xl font-bold ${recap.isOverspent ? "text-[var(--danger)]" : "text-[var(--ink)]"}`}>
                {formatMoney(Math.abs(recap.remaining), recap.currency)}
              </p>
              <p className="tabular mt-1 text-xs text-[var(--ink-muted)]">
                {formatMoney(recap.netSpent, recap.currency)} spent of {formatMoney(recap.budgetAmount, recap.currency)} ({recap.percentUsed}%)
              </p>
              <div className="mt-3 h-2 overflow-hidden rounded-full bg-[var(--bg-subtle)]">
                <div
                  className={`h-full rounded-full ${recap.isOverspent ? "bg-[var(--danger)]" : "bg-[var(--accent)]"}`}
                  style={{ width: `${Math.min(100, Math.max(0, recap.percentUsed))}%` }}
                />
              </div>
            </div>
            )}

            {recap.topCategories.length > 0 && recap.currency && (
              <div className="space-y-2">
                <p className="text-xs font-semibold text-[var(--ink-muted)]">Top categories</p>
                <dl className="divide-y divide-[var(--line)] rounded-[14px] bg-[var(--bg-canvas)] px-4">
                  {recap.topCategories.map(cat => (
                    <div key={cat.category} className="flex items-center justify-between py-2.5 text-sm">
                      <dt>{cat.category}</dt>
                      <dd className="tabular font-semibold">{formatMoney(cat.amount, recap.currency ?? currency)}</dd>
                    </div>
                  ))}
                </dl>
              </div>
            )}

            {recap.paydayVariance && recap.paydayVariance.bills.length > 0 && (
              <div className="space-y-2">
                <div className="flex items-baseline justify-between gap-2">
                  <p className="text-xs font-semibold text-[var(--ink-muted)]">
                    Bills ({recap.paydayVariance.paydayTitle})
                  </p>
                  <p className={`tabular text-xs font-semibold ${recap.paydayVariance.variance !== null && recap.paydayVariance.variance > 0 ? "text-[var(--danger)]" : "text-[var(--ink-muted)]"}`}>
                    {recap.paydayVariance.variance === null
                      ? recap.paydayVariance.mismatchedCurrencyCount > 0
                        ? "Currency mismatch"
                        : "Variance unavailable"
                      : recap.paydayVariance.variance === 0
                        ? "On plan"
                        : recap.paydayVariance.variance < 0
                          ? `${formatMoney(-recap.paydayVariance.variance, recap.currency ?? currency)} saved`
                          : `${formatMoney(recap.paydayVariance.variance, recap.currency ?? currency)} over`}
                  </p>
                </div>
                <dl className="divide-y divide-[var(--line)] rounded-[14px] bg-[var(--bg-canvas)] px-4">
                  {recap.paydayVariance.bills.map(bill => (
                    <div key={bill.routeItemId} className="flex items-center justify-between gap-3 py-2.5 text-sm">
                      <dt className="min-w-0 truncate">{bill.name}</dt>
                      <dd className="tabular shrink-0 text-right text-xs">
                        <span className="font-semibold text-[var(--ink)]">{formatMoney(bill.actualAmount, bill.actualCurrency || recap.currency || currency)}</span>
                        <span className="ml-1.5 text-[var(--ink-muted)]">
                          {bill.isCurrencyMismatch
                            ? recap.paydayVariance?.paydayCurrency
                              ? `plan ${formatMoney(bill.plannedAmount, recap.paydayVariance.paydayCurrency)} (different currency)`
                              : "different currency"
                            : recap.paydayVariance?.paydayCurrency
                              ? `plan ${formatMoney(bill.plannedAmount, recap.paydayVariance.paydayCurrency)}`
                              : "plan unavailable"}
                        </span>
                      </dd>
                    </div>
                  ))}
                </dl>
              </div>
            )}

            {recap.currency !== null && recap.remaining !== null && recap.remaining > 0 && budgets.filter(b => b.id !== recap.budgetId && b.currency === recap.currency).length > 0 && (
              <div className="space-y-3 rounded-[14px] bg-[var(--bg-canvas)] p-4">
                <p className="text-xs font-semibold text-[var(--ink)]">Carry over remaining balance</p>
                <select
                  value={recapTargetId}
                  onChange={e => setRecapTargetId(e.target.value)}
                  className={inputClass}
                >
                  {budgets.filter(b => b.id !== recap.budgetId && b.currency === recap.currency).map(b => (
                    <option key={b.id} value={b.id.toString()}>{b.name}</option>
                  ))}
                </select>
                {recapError && <p role="alert" className="text-xs font-medium text-[var(--danger)]">{recapError}</p>}
                <button
                  type="button"
                  disabled={carryingOver || !recapTargetId}
                  onClick={() => void applyCarryover()}
                  className="min-h-11 w-full rounded-full bg-[var(--ink)] px-4 text-sm font-semibold text-[var(--bg-canvas)] disabled:opacity-50"
                >
                  {carryingOver ? "Applying..." : `Carry over ${formatMoney(recap.remaining, recap.currency)}`}
                </button>
              </div>
            )}
          </div>
        )}
      </ResponsiveSheet>

      <ResponsiveSheet
        open={budgetOpen}
        onOpenChange={open => { if (!open && !saving) closeBudget(); }}
        title={budgetId === null ? "Create budget" : "Edit budget"}
        description={
          current && current.id === budgetId && current.paydayTitle
            ? `From ${current.paydayTitle}`
            : undefined
        }
        footer={
          <div className="space-y-2">
            {error && <p role="alert" className="text-sm font-medium text-[var(--danger)]">{error}</p>}
            <div className="flex items-center gap-3">
              <button
                type="button"
                disabled={saving}
                className="min-h-12 rounded-full px-3 text-sm font-semibold hover:bg-[var(--bg-hover)]"
                onClick={closeBudget}
              >
                Cancel
              </button>
              <button
                type="submit"
                form="budget-form"
                disabled={saving}
                className="min-h-12 flex-1 rounded-full bg-[var(--accent)] px-4 text-sm font-semibold text-[var(--accent-ink)] transition-transform active:scale-[0.98] focus-visible:ring-2 focus-visible:ring-[var(--accent)] focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--bg-surface)] focus-visible:outline-none disabled:opacity-60"
              >
                {saving ? "Saving…" : "Save budget"}
              </button>
            </div>
          </div>
        }
      >
        <form id="budget-form" onSubmit={saveBudget} className="space-y-4">
          <label className="block text-sm font-medium text-[var(--ink-secondary)]">
            Name
            <input
              required
              maxLength={80}
              className={inputClass}
              value={budget.name}
              onChange={e => setBudget({ ...budget, name: e.target.value })}
            />
          </label>
          <label className="block text-sm font-medium text-[var(--ink-secondary)]">
            Budget currency
            {budgetId !== null && budget.currency !== null ? (
              <p className="mt-1 rounded-xl border border-[var(--line)] bg-[var(--bg-subtle)] px-3 py-2.5 text-[15px] text-[var(--ink)]">
                {budget.currency} <span className="text-xs text-[var(--ink-muted)]">(confirmed)</span>
              </p>
            ) : (
              <>
                <select
                  className={inputClass}
                  value={budget.currency ?? ""}
                  onChange={e => setBudget({ ...budget, currency: e.target.value || null })}
                >
                  {budgetId !== null && <option value="">Not confirmed</option>}
                  {[...new Set([currency, ...BUDGET_CURRENCIES])].map(code => (
                    <option key={code} value={code}>{code}</option>
                  ))}
                </select>
                {budgetId !== null && budget.currency === null && (
                  <p className="mt-1 text-xs text-[var(--ink-muted)]">
                    Current preference is {currency}. Confirm the original currency for this budget to restore balance calculations.
                  </p>
                )}
              </>
            )}
          </label>
          <label className="block text-sm font-medium text-[var(--ink-secondary)]">
            Budget amount
            <input
              required
              inputMode="decimal"
              className={inputClass}
              placeholder="12000.00"
              value={budget.amount}
              onChange={e => setBudget({ ...budget, amount: e.target.value })}
            />
          </label>
          <div className="grid grid-cols-2 gap-3">
            <label className="block min-w-0 text-sm font-medium text-[var(--ink-secondary)]">
              Start
              <input
                required
                type="date"
                className={inputClass}
                value={budget.startDate}
                onChange={e => {
                  const startDate = e.target.value;
                  setBudget({
                    ...budget,
                    startDate,
                    endDate: startDate && budget.endDate < startDate ? startDate : budget.endDate,
                  });
                }}
              />
            </label>
            <label className="block min-w-0 text-sm font-medium text-[var(--ink-secondary)]">
              End
              <input
                required
                type="date"
                min={budget.startDate}
                className={inputClass}
                value={budget.endDate}
                onChange={e => setBudget({ ...budget, endDate: e.target.value })}
              />
            </label>
          </div>
          {current && current.id === budgetId && (
            <button
              type="button"
              className="flex min-h-11 items-center gap-2 text-sm font-semibold text-[var(--danger)]"
              disabled={saving}
              onClick={() => void removeBudget(current)}
            >
              <Trash2 aria-hidden className="size-4" />Delete budget
            </button>
          )}
        </form>
      </ResponsiveSheet>

      <ResponsiveSheet
        open={entryOpen}
        focusOnMobile
        onOpenChange={open => { if (!open && !saving) closeEntry(); }}
        title={entryId !== null ? "Edit entry" : quick ? "Quick entry" : entry.kind === "REFUND" ? "Add refund" : "Add expense"}
        footer={
          <div className="space-y-2">
            {error && <p role="alert" className="text-sm font-medium text-[var(--danger)]">{error}</p>}
            <div className="flex items-center gap-3">
              <button type="button" disabled={saving} className="min-h-12 rounded-full px-3 text-sm font-semibold hover:bg-[var(--bg-hover)]"
                onClick={() => {
                  if (reviewing === null) return closeEntry();
                  setReviewing(null); setCustom(false); setQuick(true); setEntry(defaultEntry()); setError(""); setInvalidAmount(false);
                }}>{reviewing === null ? "Cancel" : "Back"}</button>
              {quick ? (
                <button type="button" className={secondary + " flex-1"} onClick={() => { setQuick(false); requestAnimationFrame(() => amountRef.current?.focus()); }}>Manual entry</button>
              ) : (
                <button type="submit" form="expense-form" disabled={saving}
                  className="min-h-12 flex-1 rounded-full bg-[var(--accent)] px-4 text-sm font-semibold text-[var(--accent-ink)] transition-transform active:scale-[0.98] focus-visible:ring-2 focus-visible:ring-[var(--accent)] focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--bg-surface)] focus-visible:outline-none disabled:opacity-60">
                  {saving ? "Saving…" : entryId !== null ? "Save changes" : entry.kind === "REFUND" ? "Save refund" : "Save expense"}
                </button>
              )}
            </div>
          </div>
        }
      >
        <form id="expense-form" onSubmit={saveEntry} className="space-y-4">
          {quick ? (
            <label className="block text-sm font-semibold">Amount and item
              <textarea autoFocus name="purchases" rows={3} maxLength={250} className={inputClass + " mt-2 block border border-[var(--ink-muted)] font-normal placeholder:text-[var(--ink-muted)]"}
                value={phrase} placeholder="250 lunch, 180 coffee, 300 Grab lahat GCash"
                onChange={e => setPhrase(e.target.value)} />
            </label>
          ) : (
            <>
              <fieldset className="flex min-w-0 rounded-full bg-[var(--bg-subtle)] p-1">
                <legend className="sr-only">Type</legend>
                {(["EXPENSE", "REFUND"] as const).map(kind => (
                  <label key={kind} className="flex-1 cursor-pointer">
                    <input type="radio" name="kind" value={kind} checked={entry.kind === kind} className="peer sr-only"
                      onChange={() => setEntry({ ...entry, kind })} />
                    <span className="flex min-h-11 items-center justify-center gap-2 rounded-full border border-transparent text-sm font-semibold text-[var(--ink-secondary)] peer-checked:border-[var(--ink-muted)] peer-checked:bg-[var(--bg-surface)] peer-checked:text-[var(--ink)] peer-focus-visible:outline-2 peer-focus-visible:outline-offset-2 forced-colors:peer-checked:border-current">
                      {kind === "EXPENSE" ? <ArrowUpRight aria-hidden className="size-4" /> : <ArrowDownLeft aria-hidden className="size-4" />}
                      {kind === "EXPENSE" ? "Expense" : "Refund"}
                    </span>
                  </label>
                ))}
              </fieldset>
              <label className="block">
                <span className="text-sm font-semibold">Amount</span>
                <span className="mt-1 flex items-baseline gap-2 border-b border-[var(--ink-muted)] pb-2 focus-within:border-[var(--ink)]">
                  <span aria-hidden className="font-display text-2xl font-semibold text-[var(--ink-muted)]">{currencySymbol(currency)}</span>
                  <span className="sr-only"> in {currency}</span>
                  <input name="amount" ref={amountRef} required inputMode="decimal" placeholder="0.00"
                    aria-invalid={invalidAmount} aria-describedby={invalidAmount ? "amount-error" : undefined}
                    className="expense-amount font-display tabular min-w-0 flex-1 rounded-lg bg-transparent font-bold tracking-tight placeholder:text-[var(--ink-muted)]"
                    value={entry.amount} onChange={e => { setInvalidAmount(false); setEntry({ ...entry, amount: e.target.value }); }} />
                </span>
              </label>
              {invalidAmount && <p id="amount-error" className="text-sm font-medium text-[var(--danger)]">Enter a positive amount with up to two decimal places.</p>}
            </>
          )}
          <p role="status" className="tabular text-sm font-semibold empty:hidden">
            {quick && phrase && !drafts ? "Try “180 kape” or up to five items separated by commas." :
              projected !== null && (projected < 0 ? formatMoney(-projected, currency) + " over budget"
                : formatMoney(projected, currency) + " left · " + formatMoney(Math.floor(projected / days), currency) + " / day")}
          </p>
          {quick ? (
            <div className="divide-y divide-[var(--line)] text-sm">
              {drafts?.map((d, i) => (
                <button type="button" key={i} className="flex min-h-16 w-full items-center gap-3 py-3 text-left"
                  onClick={() => {
                    setQuick(false); setReviewing(i); setError(""); setCustom(false);
                    setEntry({ ...defaultEntry(), ...d, amount: amountText(d.amount) });
                    requestAnimationFrame(() => amountRef.current?.focus());
                  }}>
                  <CategoryIcon name={d.category} size={40} fallback="tag" />
                  <span className="min-w-0 flex-1 break-words"><span className="entry-name">{d.merchant}</span> · <span className="entry-amount">{formatMoney(d.amount, currency)}</span>
                    <span className="mt-1 block text-xs text-[var(--ink-muted)]">{[d.category, d.paymentMethod].filter(Boolean).join(" · ")}</span>
                  </span>
                  <span className="font-semibold">Review</span>
                </button>
              ))}
            </div>
          ) : (
            <>
              <div className="divide-y divide-[var(--line-strong)]">
                <label className="expense-row">
                  <CategoryIcon name={entry.category} inline fallback="tag" /> Category
                  <select name="category" className="appearance-none forced-colors:appearance-auto" value={custom ? "" : entry.category}
                    onChange={e => { setCustom(!e.target.value); setEntry({ ...entry, category: e.target.value }); }}>
                    {categories.map(c => <option key={c}>{c}</option>)}
                    <option value="">Custom…</option>
                  </select>
                  <ChevronDown aria-hidden className="pointer-events-none size-4 forced-colors:hidden" />
                </label>
                {custom && <label className="expense-row">
                  <Tag aria-hidden /> Custom category
                  <input name="customCategory" required maxLength={50} value={entry.category} onChange={e => setEntry({ ...entry, category: e.target.value })} />
                </label>}
                <label className="expense-row">
                  <CalendarDays aria-hidden /> Date
                  <input name="date" required type="date" value={entry.occurredOn} onChange={e => setEntry({ ...entry, occurredOn: e.target.value })} />
                </label>
                <label className="expense-row">
                  <Store aria-hidden /> Merchant
                  <input name="merchant" placeholder="Optional" maxLength={100} value={entry.merchant} onChange={e => setEntry({ ...entry, merchant: e.target.value })} />
                </label>
                <details className="group">
                  <summary className="expense-row cursor-pointer list-none [&::-webkit-details-marker]:hidden">
                    <Wallet aria-hidden /> Payment and note
                    <ChevronDown aria-hidden className="ml-auto size-4 group-open:rotate-180" />
                  </summary>
                  <label className="expense-row"><Wallet aria-hidden /> Budget
                    <select
                      name="budgetParticipation"
                      className="appearance-none forced-colors:appearance-auto"
                      value={entry.budgetMode === "budget" && entry.budgetId !== null ? String(entry.budgetId) : entry.budgetMode}
                      onChange={e => {
                        const v = e.target.value;
                        if (v === "auto") setEntry({ ...entry, budgetMode: "auto", budgetId: null });
                        else if (v === "excluded") setEntry({ ...entry, budgetMode: "excluded", budgetId: null });
                        else setEntry({ ...entry, budgetMode: "budget", budgetId: Number(v) });
                      }}
                    >
                      <option value="auto">Automatic</option>
                      <option value="excluded">Excluded</option>
                      {budgets.map(b => <option key={b.id} value={String(b.id)}>{b.name}</option>)}
                    </select>
                    <ChevronDown aria-hidden className="pointer-events-none size-4 forced-colors:hidden" />
                  </label>
                  <label className="expense-row"><CreditCard aria-hidden /> Payment method
                    <input name="payment" placeholder="Optional" maxLength={100} value={entry.paymentMethod} onChange={e => setEntry({ ...entry, paymentMethod: e.target.value })} />
                  </label>
                  <label className="expense-row"><NotebookPen aria-hidden /> Note
                    <input name="note" placeholder="Optional" maxLength={500} value={entry.note} onChange={e => setEntry({ ...entry, note: e.target.value })} />
                  </label>
                </details>
                <details className="group" open={Boolean(entry.quantity || entry.unit || entry.billingPeriodStart || entry.billingPeriodEnd)}>
                  <summary className="expense-row cursor-pointer list-none [&::-webkit-details-marker]:hidden">
                    <Ruler aria-hidden />
                    <span className="min-w-0 flex-1">
                      <span className="block">Additional details</span>
                      <span className="block text-xs font-normal text-[var(--ink-muted)]">Optional quantity and billing period</span>
                    </span>
                    <ChevronDown aria-hidden className="ml-auto size-4 shrink-0 text-[var(--ink-muted)] transition-transform group-open:rotate-180" />
                  </summary>
                  <div className="space-y-3 pb-3">
                    <div className="grid grid-cols-[1fr_7.5rem] gap-2">
                      <label className="block text-xs font-semibold text-[var(--ink-muted)]">
                        Quantity
                        <input
                          name="quantity"
                          inputMode="decimal"
                          placeholder="e.g. 185.5"
                          value={entry.quantity}
                          onChange={e => setEntry({ ...entry, quantity: e.target.value })}
                          className="mt-1 h-11 w-full rounded-xl border border-[var(--line)] bg-[var(--bg-canvas)] px-3 text-[14px] font-normal text-[var(--ink)]"
                        />
                      </label>
                      <label className="block text-xs font-semibold text-[var(--ink-muted)]">
                        Unit
                        <Select
                          name="unit"
                          aria-label="Unit"
                          wrapperClassName="mt-1"
                          value={entry.unit}
                          onChange={e => setEntry({ ...entry, unit: e.target.value })}
                          className="h-11 rounded-xl border border-[var(--line)] bg-[var(--bg-canvas)] pr-9 pl-3 text-[14px] font-normal text-[var(--ink)]"
                        >
                          <option value="">None</option>
                          {MEASUREMENT_UNITS.map(u => <option key={u} value={u}>{u}</option>)}
                        </Select>
                      </label>
                    </div>
                    <div className="grid grid-cols-2 gap-2">
                      <label className="block text-xs font-semibold text-[var(--ink-muted)]">
                        Period start
                        <input
                          name="billingPeriodStart"
                          type="date"
                          value={entry.billingPeriodStart}
                          onChange={e => setEntry({ ...entry, billingPeriodStart: e.target.value })}
                          className="mt-1 h-11 w-full rounded-xl border border-[var(--line)] bg-[var(--bg-canvas)] px-3 text-[14px] font-normal text-[var(--ink)]"
                        />
                      </label>
                      <label className="block text-xs font-semibold text-[var(--ink-muted)]">
                        Period end
                        <input
                          name="billingPeriodEnd"
                          type="date"
                          value={entry.billingPeriodEnd}
                          onChange={e => setEntry({ ...entry, billingPeriodEnd: e.target.value })}
                          className="mt-1 h-11 w-full rounded-xl border border-[var(--line)] bg-[var(--bg-canvas)] px-3 text-[14px] font-normal text-[var(--ink)]"
                        />
                      </label>
                    </div>
                  </div>
                </details>
              </div>
              {demo && entryId === null && reviewing === null && entry.kind === "EXPENSE" && (
                <button type="button" disabled={saving} className="flex min-h-11 items-center gap-2 rounded-full px-2 text-sm font-semibold hover:bg-[var(--bg-hover)]"
                  onClick={() => { setQuick(true); setInvalidAmount(false); setError(""); }}>
                  <ListPlus aria-hidden className="size-5" /> Quick entry
                </button>
              )}
              {entryId !== null && (
                <button type="button" className="flex min-h-11 items-center gap-2 text-sm font-semibold text-[var(--danger)]" disabled={saving}
                  onClick={() => void removeEntry(entryId)}><Trash2 aria-hidden className="size-4" />Delete entry</button>
              )}
            </>
          )}
        </form>
      </ResponsiveSheet>

      <section className="space-y-2">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-1" role="group" aria-label="View">
            {([
              ["entries", "Entries"],
              ["categories", "Categories"],
              ["review", "Review"],
            ] as const).map(([mode, label]) => (
              <button key={mode} aria-pressed={viewMode === mode}
                className="min-h-11 rounded-full px-4 text-sm font-semibold text-[var(--ink-muted)] aria-pressed:bg-[var(--bg-subtle)] aria-pressed:text-[var(--ink)]"
                onClick={() => setViewMode(mode)}>{label}</button>
            ))}
          </div>
          {current && viewMode !== "review" && (
            <p className="text-xs text-[var(--ink-muted)]">
              {viewMode === "categories" ? "Budget-included items only" : "Includes linked Payday items"}
            </p>
          )}
        </div>
        {viewMode === "review" ? (
          <div className="space-y-3">
            {current && review && (
              <div className="surface-card grid grid-cols-2 gap-3 p-4 sm:p-5">
                <div className="min-w-0">
                  <p className="text-xs font-medium text-[var(--ink-muted)]">Budget spending</p>
                  <p className="font-display tabular mt-1 text-xl font-bold text-[var(--ink)]">
                    {current.currency !== null && current.netSpent !== null
                      ? formatMoney(current.netSpent, current.currency)
                      : "Unavailable"}
                  </p>
                  <p className="mt-0.5 text-[11px] text-[var(--ink-muted)]">
                    {current.name} · {formatShortDate(current.startDate)} to {formatShortDate(current.endDate)}
                  </p>
                </div>
                <div className="min-w-0 border-l border-[var(--line)] pl-3">
                  <p className="text-xs font-medium text-[var(--ink-muted)]">Recorded expenses</p>
                  <p className="font-display tabular mt-1 text-xl font-bold text-[var(--ink)]">
                    {formatMoney(review.netRecorded, review.currency)}
                  </p>
                  <p className="mt-0.5 text-[11px] text-[var(--ink-muted)]">
                    {reviewStart || reviewEnd
                      ? `${reviewStart || "Any"} to ${reviewEnd || "Any"}`
                      : "All recorded dates"}
                    {reviewCategory ? ` · ${reviewCategory}` : ""}
                  </p>
                </div>
                <p className="col-span-2 text-xs text-[var(--ink-muted)]">
                  These totals answer different questions and can cover different date ranges. Budget spending counts only items in this budget. Recorded review includes excluded and Payday-linked expenses.
                </p>
              </div>
            )}

            <div className="surface-card space-y-4 p-5 sm:p-6">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <h2 className="text-base font-semibold text-[var(--ink)]">Spending review</h2>
                {(reviewStart || reviewEnd) && (
                  <p className="text-xs text-[var(--ink-muted)]">
                    {reviewStart || "Any"} to {reviewEnd || "Any"}
                  </p>
                )}
              </div>

              <div className="flex gap-1.5 overflow-x-auto pb-1" role="group" aria-label="Category filter">
                <button
                  type="button"
                  aria-pressed={reviewCategory === ""}
                  onClick={() => {
                    if (reviewCategory === "") return;
                    setReviewError("");
                    setReviewCategory("");
                  }}
                  className="shrink-0 rounded-full px-3 py-1.5 text-xs font-semibold text-[var(--ink-secondary)] ring-1 ring-inset ring-[var(--line)] aria-pressed:bg-[var(--bg-subtle)] aria-pressed:text-[var(--ink)] aria-pressed:ring-transparent"
                >
                  All
                </button>
                {(review?.availableCategories ?? []).map(cat => (
                  <button
                    key={cat}
                    type="button"
                    aria-pressed={reviewCategory === cat}
                    onClick={() => {
                      if (reviewCategory === cat) return;
                      setReviewError("");
                      setReviewCategory(cat);
                    }}
                    className="shrink-0 rounded-full px-3 py-1.5 text-xs font-semibold text-[var(--ink-secondary)] ring-1 ring-inset ring-[var(--line)] aria-pressed:bg-[var(--bg-subtle)] aria-pressed:text-[var(--ink)] aria-pressed:ring-transparent"
                  >
                    {cat}
                  </button>
                ))}
              </div>

              <div className="grid grid-cols-2 gap-2">
                <label className="block min-w-0 text-[11px] font-semibold text-[var(--ink-muted)]">
                  From
                  <input
                    type="date"
                    aria-label="Review start date"
                    value={reviewStart}
                    onChange={e => {
                      setReviewError("");
                      setReviewStart(e.target.value);
                    }}
                    className="mt-1 h-10 w-full rounded-xl border border-[var(--line)] bg-[var(--bg-canvas)] px-2.5 text-xs font-normal text-[var(--ink)]"
                  />
                </label>
                <label className="block min-w-0 text-[11px] font-semibold text-[var(--ink-muted)]">
                  To
                  <input
                    type="date"
                    aria-label="Review end date"
                    value={reviewEnd}
                    onChange={e => {
                      setReviewError("");
                      setReviewEnd(e.target.value);
                    }}
                    className="mt-1 h-10 w-full rounded-xl border border-[var(--line)] bg-[var(--bg-canvas)] px-2.5 text-xs font-normal text-[var(--ink)]"
                  />
                </label>
              </div>
              <p className="text-[11px] text-[var(--ink-muted)]">
                Date filter uses entry date. Monthly grouping uses single-month billing period when set, otherwise entry date.
              </p>

              {reviewError && (
                <div role="alert" className="flex items-center justify-between gap-3 rounded-xl bg-[var(--danger-soft)] p-3 text-xs text-[var(--danger)]">
                  <span>{reviewError}</span>
                  <button
                    type="button"
                    onClick={() => {
                      setReviewError("");
                      setReviewRefreshKey(k => k + 1);
                    }}
                    className="shrink-0 rounded-full border border-[var(--danger)] px-3 py-1 font-semibold"
                  >
                    Retry
                  </button>
                </div>
              )}
              {reviewLoading && !review && (
                <p className="text-xs text-[var(--ink-muted)]">Loading review...</p>
              )}

              {review && (
                <>
                  {review.hasMixedCurrencies && (
                    <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl bg-[var(--bg-canvas)] px-3 py-2 text-xs text-[var(--ink-muted)]">
                      <span>Currencies are kept separate.</span>
                      <select
                        aria-label="Review currency"
                        value={reviewCurrency || review.currency}
                        onChange={e => {
                          setReviewError("");
                          setReviewCurrency(e.target.value);
                        }}
                        className="rounded-lg border border-[var(--line)] bg-[var(--bg-surface)] px-2 py-1 text-xs font-semibold text-[var(--ink)]"
                      >
                        {review.availableCurrencies.map(c => (
                          <option key={c} value={c}>{c}</option>
                        ))}
                      </select>
                    </div>
                  )}
                  <div className="grid grid-cols-2 gap-3 rounded-[16px] bg-[var(--bg-canvas)] p-4">
                    <div className="min-w-0">
                      <p className="text-xs text-[var(--ink-muted)]">Recorded cost</p>
                      <p className="font-display tabular mt-1 text-2xl font-bold text-[var(--ink)]">
                        {formatMoney(review.netRecorded, review.currency)}
                      </p>
                      <p className="mt-1 text-xs text-[var(--ink-muted)]">
                        {review.recordCount} {review.recordCount === 1 ? "record" : "records"}
                        {review.totalRefunds > 0 ? ` · ${formatMoney(review.totalRefunds, review.currency)} refunded` : ""}
                      </p>
                    </div>
                    <div className="min-w-0 border-l border-[var(--line)] pl-3">
                      <p className="text-xs text-[var(--ink-muted)]">
                        {review.measurementKind === "USAGE"
                          ? "Recorded usage"
                          : review.measurementKind === "PURCHASED"
                            ? "Recorded purchases"
                            : "Recorded quantities"}
                      </p>
                      {review.unitTotals.length === 1 ? (
                        <p className="font-display tabular mt-1 text-2xl font-bold text-[var(--ink)]">
                          {review.unitTotals[0].netQuantity} {review.unitTotals[0].unit}
                        </p>
                      ) : review.unitTotals.length > 1 ? (
                        <div className="mt-1 space-y-0.5 text-sm font-semibold text-[var(--ink)]">
                          {review.unitTotals.map(u => (
                            <p key={u.unit} className="tabular">{u.netQuantity} {u.unit}</p>
                          ))}
                        </div>
                      ) : (
                        <p className="font-display mt-1 text-lg font-semibold text-[var(--ink-muted)]">Not recorded</p>
                      )}
                      <p className="mt-1 text-xs text-[var(--ink-muted)]">
                        {review.measuredCount} of {review.recordCount} measured
                        {review.costOnlyCount > 0 ? ` · ${review.costOnlyCount} cost-only` : ""}
                      </p>
                    </div>
                  </div>

                  {review.multiMonthExcludedCount > 0 && (
                    <p className="text-xs text-[var(--ink-muted)]">
                      {review.multiMonthExcludedCount} multi-month {review.multiMonthExcludedCount === 1 ? "period is" : "periods are"} included in totals and records, not assigned to one month.
                    </p>
                  )}

                  {review.trendEligible && review.trendUnit && (
                    <div className="space-y-2.5">
                      <p className="text-xs font-semibold text-[var(--ink-muted)]">
                        {review.measurementKind === "USAGE"
                          ? "Recorded usage by month"
                          : "Recorded purchases by month"}
                      </p>
                      {(() => {
                        const maxAbs = Math.max(
                          ...review.monthlySeries.map(m => (m.netQuantity !== null ? Math.abs(Number(m.netQuantity)) : 0)),
                          0.001,
                        );
                        return (
                          <div className="space-y-2">
                            {review.monthlySeries.map(m => {
                              const qtyNum = m.netQuantity !== null ? Number(m.netQuantity) : null;
                              const isPartial = m.measuredCount > 0 && m.costOnlyCount > 0;
                              const frac = qtyNum !== null ? Math.min(100, (Math.abs(qtyNum) / maxAbs) * 100) : 0;
                              return (
                                <div key={m.key} className="flex items-center gap-3 text-xs">
                                  <span className="w-14 shrink-0">
                                    <span className="block text-[var(--ink-muted)]">{m.label}</span>
                                    {isPartial && (
                                      <span className="block text-[10px] text-[var(--ink-muted)]">
                                        {m.measuredCount}/{m.recordCount} meas.
                                      </span>
                                    )}
                                  </span>
                                  {qtyNum === null ? (
                                    <div className="flex h-6 flex-1 items-center justify-center rounded-md border border-dashed border-[var(--line-strong)] bg-[var(--bg-canvas)] px-2 text-[11px] text-[var(--ink-muted)]">
                                      Not recorded
                                    </div>
                                  ) : (
                                    <div className="relative flex h-6 flex-1 items-center">
                                      <div className="flex h-full w-1/2 justify-end pr-0.5">
                                        {qtyNum < 0 && (
                                          <div
                                            className="h-full rounded-l-md bg-[var(--danger)]"
                                            style={{ width: `${Math.max(4, frac)}%` }}
                                          />
                                        )}
                                      </div>
                                      <div className="relative h-full w-px shrink-0 bg-[var(--line-strong)]">
                                        {qtyNum === 0 && (
                                          <span
                                            aria-label="Zero"
                                            className="absolute top-1/2 left-1/2 size-2.5 -translate-x-1/2 -translate-y-1/2 rounded-full bg-[var(--ink)]"
                                          />
                                        )}
                                      </div>
                                      <div className="flex h-full w-1/2 justify-start pl-0.5">
                                        {qtyNum > 0 && (
                                          <div
                                            className="h-full rounded-r-md bg-[var(--accent)]"
                                            style={{ width: `${Math.max(4, frac)}%` }}
                                          />
                                        )}
                                      </div>
                                    </div>
                                  )}
                                  <span className="tabular w-24 shrink-0 whitespace-nowrap text-right font-semibold text-[var(--ink)]">
                                    {qtyNum === null ? "Unknown" : `${m.netQuantity} ${review.trendUnit}`}
                                  </span>
                                </div>
                              );
                            })}
                          </div>
                        );
                      })()}
                      <p className="text-[11px] text-[var(--ink-muted)]">
                        Zero stays on the center line. Returns extend left. Missing months are gaps, not zero.
                        {review.seriesTruncated ? " Showing the latest 36 months." : ""}
                      </p>
                    </div>
                  )}

                  {!reviewCategory && review.categories.length > 0 && (
                    <div className="space-y-1.5">
                      <p className="text-xs font-semibold text-[var(--ink-muted)]">By category</p>
                      <ul className="divide-y divide-[var(--line)]">
                        {review.categories.map(cat => (
                          <li key={cat.category}>
                            <button
                              type="button"
                              onClick={() => {
                                setReviewError("");
                                setReviewCategory(cat.category);
                                setReviewSheetOpen(true);
                              }}
                              className="flex min-h-14 w-full items-center gap-3 py-3 text-left"
                            >
                              <CategoryIcon name={cat.category} size={36} fallback="tag" />
                              <span className="min-w-0 flex-1">
                                <span className="entry-name block">{cat.category}</span>
                                <span className="block text-xs text-[var(--ink-muted)]">
                                  {cat.recordCount} {cat.recordCount === 1 ? "record" : "records"}
                                  {cat.measuredCount > 0 ? ` · ${cat.measuredCount} measured` : " · cost-only"}
                                  {cat.unitTotals.length === 1 ? ` · ${cat.unitTotals[0].netQuantity} ${cat.unitTotals[0].unit}` : ""}
                                </span>
                              </span>
                              <span className="entry-amount text-right">{formatMoney(cat.netRecorded, review.currency)}</span>
                              <ChevronRight className="size-4 shrink-0 text-[var(--ink-muted)]" />
                            </button>
                          </li>
                        ))}
                      </ul>
                    </div>
                  )}

                  <div className="space-y-1.5">
                    <p className="text-xs font-semibold text-[var(--ink-muted)]">Records</p>
                    {review.entries.length === 0 ? (
                      <p className="py-4 text-center text-xs text-[var(--ink-muted)]">No recorded expenses match these filters.</p>
                    ) : (
                      <ul className="divide-y divide-[var(--line)]">
                        {review.entries.map(re => {
                          const qtyLabel = formatMeasurementLabel(re);
                          const periodLabel = formatBillingPeriodLabel(re);
                          return (
                            <li key={re.id}>
                              <button
                                type="button"
                                onClick={() => {
                                  const match = entries.find(e => e.id === re.id);
                                  if (match) editEntry(match);
                                }}
                                className="flex min-h-14 w-full items-center gap-3 py-3 text-left"
                              >
                                <CategoryIcon name={re.category} size={36} fallback="tag" />
                                <span className="min-w-0 flex-1 space-y-0.5 break-words">
                                  <span className="entry-name block">{re.merchant || re.category}</span>
                                  <span className="block text-xs text-[var(--ink-muted)]">
                                    {[
                                      formatShortDate(re.occurredOn),
                                      qtyLabel ?? "Quantity not recorded",
                                      periodLabel,
                                      re.paymentMethod,
                                      re.budgetId !== null ? "In budget" : "Not in budget",
                                      re.type === "REFUND" ? "Refund" : null,
                                    ].filter(Boolean).join(" · ")}
                                  </span>
                                </span>
                                <span className="entry-amount text-right">
                                  {re.type === "REFUND" ? "+" : "−"}{formatMoney(re.amount, re.currency)}
                                </span>
                              </button>
                            </li>
                          );
                        })}
                      </ul>
                    )}
                  </div>
                </>
              )}
            </div>
          </div>
        ) : (
        <div className="surface-card px-5 sm:px-6">
          {visible.length === 0 ? (
            <div className="flex flex-col items-center gap-2 px-5 py-9 text-center">
              <div className="mb-1 flex h-11 w-11 items-center justify-center rounded-full bg-[var(--bg-subtle)] text-[var(--ink-muted)]">
                <Wallet className="h-5 w-5" strokeWidth={1.9} />
              </div>
              <p className="text-[14px] font-semibold text-[var(--ink)]">No entries yet</p>
              <p className="text-[13px] text-[var(--ink-muted)]">
                Add an expense or refund to track this period.
              </p>
            </div>
          ) : byCategory ? (
            <dl className="divide-y divide-[var(--line)]">
              {categoriesTotal.map(([name, total]) => (
                <div key={name} className="flex items-center justify-between gap-3 py-4 text-sm">
                  <dt className="entry-name flex items-center gap-3 break-all"><CategoryIcon name={name} size={40} fallback="tag" />{name}</dt><dd className="entry-amount">{formatMoney(total, currency)}</dd>
                </div>
              ))}
            </dl>
          ) : <ul className="divide-y divide-[var(--line)]">
            {visible.map(e => (
              <li key={e.id}>
                <button type="button" onClick={() => editEntry(e)}
                  className="flex min-h-16 w-full items-center gap-3 py-4 text-left max-[360px]:gap-2">
                  <span className="sr-only">Edit </span>
                  <CategoryIcon name={e.category} size={40} fallback="tag" />
                  <span className="min-w-0 flex-1 space-y-1 break-words leading-snug">
                    <span className="entry-name block">{e.merchant || e.category}</span>
                    <span className="block text-xs leading-snug text-[var(--ink-muted)]">
                      {[e.merchant && e.category, formatShortDate(e.occurredOn), e.paymentMethod, formatMeasurementLabel(e), formatBillingPeriodLabel(e), spendingProvenanceLabel(e), e.kind === "REFUND" && "Refund"].filter(Boolean).join(" · ")}
                    </span>
                    {e.note && <span className="block text-xs leading-snug text-[var(--ink-muted)]">{e.note}</span>}
                  </span>
                  <span className="entry-amount max-w-[55%] break-words text-right">
                    {e.kind === "REFUND" ? "+" : "−"}{formatMoney(e.amount, e.currency)}
                  </span>
                  <ChevronRight className="size-4 shrink-0 text-[var(--ink-muted)]" />
                </button>
              </li>
            ))}
          </ul>}
        </div>
        )}
      </section>

      <ResponsiveSheet
        open={reviewSheetOpen}
        onOpenChange={open => { if (!open) setReviewSheetOpen(false); }}
        title={reviewCategory || "Category review"}
        description={review ? `${review.recordCount} ${review.recordCount === 1 ? "record" : "records"} · ${review.measuredCount} measured` : undefined}
      >
        {review && (
          <div className="space-y-4">
            <div className="grid grid-cols-2 gap-3 rounded-[14px] bg-[var(--bg-canvas)] p-4">
              <div>
                <p className="text-xs text-[var(--ink-muted)]">Recorded cost</p>
                <p className="tabular mt-1 text-lg font-bold text-[var(--ink)]">{formatMoney(review.netRecorded, review.currency)}</p>
              </div>
              <div className="border-l border-[var(--line)] pl-3">
                <p className="text-xs text-[var(--ink-muted)]">Measured</p>
                <p className="tabular mt-1 text-sm font-semibold text-[var(--ink)]">
                  {review.unitTotals.length > 0
                    ? review.unitTotals.map(u => `${u.netQuantity} ${u.unit}`).join(", ")
                    : "None"}
                </p>
              </div>
            </div>
            <ul className="divide-y divide-[var(--line)]">
              {review.entries.map(re => (
                <li key={re.id}>
                  <button
                    type="button"
                    onClick={() => {
                      const match = entries.find(e => e.id === re.id);
                      if (match) {
                        setReviewSheetOpen(false);
                        editEntry(match);
                      }
                    }}
                    className="flex min-h-14 w-full items-center justify-between gap-3 py-3 text-left text-sm"
                  >
                    <div className="min-w-0 flex-1">
                      <p className="font-medium text-[var(--ink)]">{re.merchant || re.category}</p>
                      <p className="text-xs text-[var(--ink-muted)]">
                        {[formatShortDate(re.occurredOn), formatMeasurementLabel(re) ?? "Quantity not recorded", formatBillingPeriodLabel(re), re.paymentMethod].filter(Boolean).join(" · ")}
                      </p>
                    </div>
                    <span className="tabular shrink-0 font-semibold text-[var(--ink)]">
                      {re.type === "REFUND" ? "+" : "−"}{formatMoney(re.amount, re.currency)}
                    </span>
                    <ChevronRight className="size-4 shrink-0 text-[var(--ink-muted)]" />
                  </button>
                </li>
              ))}
            </ul>
          </div>
        )}
      </ResponsiveSheet>
    </div>
  );
}
