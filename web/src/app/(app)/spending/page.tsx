"use client";

import { useCallback, useEffect, useMemo, useState, type FormEvent } from "react";
import { Plus, Pencil, Trash2, Wallet } from "lucide-react";
import { api, formatMoney } from "@/lib/api";
import { useLiveSync } from "@/lib/use-live-sync";

import { cents } from "@/lib/spending";

type Budget = { paydayTitle: string | null; id: number; name: string; amount: number; startDate: string; endDate: string; netSpent: number };
type Entry = { id: number; kind: "EXPENSE" | "REFUND"; amount: number; category: string; merchant: string; paymentMethod: string; note: string; occurredOn: string };
type EntryForm = Omit<Entry, "id" | "amount"> & { amount: string };
type BudgetForm = Omit<Budget, "id" | "amount" | "netSpent" | "paydayTitle"> & { amount: string };
const categories = ["Food", "Groceries", "Transport", "Shopping", "Entertainment", "Health", "Home", "Other"];

function localDate() {
  const now = new Date();
  return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}-${String(now.getDate()).padStart(2, "0")}`;
}
function amountText(amount: number) { return (amount / 100).toFixed(2); }
function defaultEntry(): EntryForm {
  return { kind: "EXPENSE", amount: "", category: "Food", merchant: "", paymentMethod: "", note: "", occurredOn: localDate() };
}
function defaultBudget(): BudgetForm {
  const date = new Date();
  date.setDate(date.getDate() + 14);
  const end = `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
  return { name: "Everyday spending", amount: "", startDate: localDate(), endDate: end };
}
function daysRemaining(end: string): number {
  const today = localDate();
  if (end < today) return 0;
  return Math.round((Date.parse(`${end}T00:00:00Z`) - Date.parse(`${today}T00:00:00Z`)) / 86400000) + 1;
}

export default function SpendingPage() {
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

  const load = useCallback(async () => {
    const [nextBudgets, nextEntries] = await Promise.all([
      api.get<Budget[]>("/api/v1/spending/budgets"), api.get<Entry[]>("/api/v1/spending/entries"),
    ]);
    setBudgets(nextBudgets);
    setEntries(nextEntries);
    setSelected(current => {
      if (current === "all" || (current !== null && nextBudgets.some(b => b.id === current))) return current;
      return nextBudgets.find(b => b.startDate <= localDate() && b.endDate >= localDate())?.id ?? nextBudgets[0]?.id ?? "all";
    });
  }, []);

  useEffect(() => {
    let active = true;
    Promise.all([
      api.get<Budget[]>("/api/v1/spending/budgets"), api.get<Entry[]>("/api/v1/spending/entries"),
      api.get<{ currency: string }>("/api/v1/settings"),
    ]).then(([nextBudgets, nextEntries, settings]) => {
      if (!active) return;
      setBudgets(nextBudgets); setEntries(nextEntries); setCurrency(settings.currency);
      const requested = Number(new URLSearchParams(window.location.search).get("budget"));
      const linked = nextBudgets.find(b => b.id === requested);
      setSelected(linked?.id ?? nextBudgets.find(b => b.startDate <= localDate() && b.endDate >= localDate())?.id ?? nextBudgets[0]?.id ?? "all");
    }).catch(() => { if (active) setError("Could not load spending. Try refreshing."); })
      .finally(() => { if (active) setLoading(false); });
    return () => { active = false; };
  }, []);
  useLiveSync(() => { void load().catch(() => setError("Could not refresh spending.")); });
  useEffect(() => {
    function open() { setEntryId(null); setEntry(defaultEntry()); setEntryOpen(true); setBudgetOpen(false); setError(""); }
    window.addEventListener("kinsena:add-expense", open);
    return () => window.removeEventListener("kinsena:add-expense", open);
  }, []);

  const current = budgets.find(b => b.id === selected);
  const visible = useMemo(() => current ? entries.filter(e => e.occurredOn >= current.startDate && e.occurredOn <= current.endDate) : entries, [current, entries]);
  const categoriesTotal = useMemo(() => {
    const totals = new Map<string, number>();
    for (const e of visible) totals.set(e.category, (totals.get(e.category) ?? 0) + (e.kind === "REFUND" ? -e.amount : e.amount));
    return [...totals.entries()].sort((a, b) => b[1] - a[1]);
  }, [visible]);
  const remaining = current ? current.amount - current.netSpent : 0;
  const days = current ? daysRemaining(current.endDate) : 0;
  const hasStarted = current ? current.startDate <= localDate() : false;
  const inputClass = "mt-1 w-full rounded-xl border border-[var(--line)] bg-[var(--bg-canvas)] px-3 py-2.5 text-[15px] text-[var(--ink)]";
  const secondary = "rounded-full border border-[var(--line)] px-4 py-2 text-sm font-semibold text-[var(--ink)]";
  const primary = "rounded-full bg-[var(--ink)] px-4 py-2.5 text-sm font-semibold text-[var(--bg-canvas)] disabled:opacity-50";

  function addEntry() { setEntryId(null); setEntry(defaultEntry()); setEntryOpen(true); setBudgetOpen(false); setError(""); }
  function editEntry(e: Entry) { setEntryId(e.id); setEntry({ kind: e.kind, amount: amountText(e.amount), category: e.category, merchant: e.merchant, paymentMethod: e.paymentMethod, note: e.note, occurredOn: e.occurredOn }); setEntryOpen(true); setBudgetOpen(false); setError(""); }
  function editBudget(b?: Budget) {
    setBudgetId(b?.id ?? null);
    setBudget(b ? { name: b.name, amount: amountText(b.amount), startDate: b.startDate, endDate: b.endDate } : defaultBudget());
    setBudgetOpen(true); setEntryOpen(false); setError("");
  }
  async function saveEntry(event: FormEvent) {
    event.preventDefault();
    const amount = cents(entry.amount);
    if (amount === null || amount === 0) { setError("Enter an amount greater than zero with up to two decimal places."); return; }
    setSaving(true); setError("");
    try {
      if (entryId === null) await api.post("/api/v1/spending/entries", { ...entry, amount });
      else await api.put(`/api/v1/spending/entries/${entryId}`, { ...entry, amount });
      setEntryOpen(false); await load();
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
  async function removeEntry(e: Entry) {
    if (!window.confirm("Delete this entry?")) return;
    setError("");
    try { await api.del(`/api/v1/spending/entries/${e.id}`); await load(); }
    catch { setError("Could not delete entry."); }
  }
  async function removeBudget(b: Budget) {
    if (!window.confirm("Delete this budget? Your spending entries will be kept.")) return;
    setError("");
    try { await api.del(`/api/v1/spending/budgets/${b.id}`); await load(); }
    catch { setError("Could not delete budget."); }
  }

  return (
    <div className="mx-auto max-w-[840px] space-y-5 pb-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div><h1 className="text-[32px] font-bold tracking-tight">Spending</h1><p className="text-sm text-[var(--ink-muted)]">Track what you spend between paydays.</p></div>
        <button className={primary} onClick={addEntry}><Plus className="mr-1 inline h-4 w-4" /> Add expense</button>
      </div>
      {error && <p role="alert" className="rounded-xl bg-[var(--danger-soft)] p-3 text-sm text-[var(--danger)]">{error}</p>}
      {loading ? <p className="text-sm text-[var(--ink-muted)]">Loading spending…</p> : <>
        <div className="flex flex-wrap items-end gap-3">
          <label className="min-w-[180px] flex-1 text-sm font-medium">Period
            <select className={inputClass} value={selected ?? "all"} onChange={e => setSelected(e.target.value === "all" ? "all" : Number(e.target.value))}>
              {budgets.map(b => <option key={b.id} value={b.id}>{b.name} · {b.startDate} – {b.endDate}</option>)}
              <option value="all">All entries</option>
            </select>
          </label>
          <button className={secondary} onClick={() => editBudget()}>+ Budget</button>
        </div>

        {current ? <section className="surface-card space-y-4 p-5 sm:p-6">
          <div className="flex flex-wrap items-start justify-between gap-3">
            <div><p className="text-xs text-[var(--ink-muted)]">{current.startDate} – {current.endDate}</p><p className="mt-1 text-xs font-bold uppercase tracking-wider text-[var(--ink-muted)]">{remaining < 0 ? "Over budget" : "Remaining budget"}</p>
              <p className="tabular mt-1 text-3xl font-bold tracking-tight">{formatMoney(Math.abs(remaining), currency)}</p>
              <p className="mt-1 text-sm text-[var(--ink-muted)]">{formatMoney(current.netSpent, currency)} spent of {formatMoney(current.amount, currency)}</p>
            </div>
            <div className="flex gap-2"><button className={secondary} onClick={() => editBudget(current)}>Edit</button><button className={secondary} onClick={() => void removeBudget(current)}>Delete</button></div>
          </div>
          <div className="h-2 overflow-hidden rounded-full bg-[var(--bg-subtle)]"><div className="h-full rounded-full bg-[var(--brand-mint)]" style={{ width: `${current.amount ? Math.min(100, Math.max(0, current.netSpent / current.amount * 100)) : 0}%` }} /></div>
          <p className="text-sm text-[var(--ink-muted)]">{!hasStarted ? "This budget has not started yet." : days ? `${formatMoney(Math.floor(Math.max(0, remaining) / days), currency)} per day · ${days} days left including today` : "This budget period has ended."}</p>
          {current.paydayTitle && (
            <p className="rounded-2xl bg-[var(--bg-subtle)] px-4 py-3 text-sm">
              <strong>From {current.paydayTitle}</strong> · Paying a reserved bill leaves this budget unchanged.
            </p>
          )}
          <p className="text-xs text-[var(--ink-muted)]">Based on entries dated in this period. This is a budget, not an account balance.</p>
        </section> : <section className="surface-card flex flex-wrap items-center justify-between gap-4 p-5"><div><h2 className="font-semibold">Plan a spending period</h2><p className="text-sm text-[var(--ink-muted)]">Set an optional budget or start logging expenses.</p></div><button className={secondary} onClick={() => editBudget()}>Create budget</button></section>}

        {budgetOpen && <form onSubmit={saveBudget} className="surface-card space-y-3 p-5">
          <h2 className="text-lg font-semibold">{budgetId === null ? "Create budget" : "Edit budget"}</h2>
          <label className="block text-sm">Name<input required maxLength={80} className={inputClass} value={budget.name} onChange={e => setBudget({ ...budget, name: e.target.value })} /></label>
          <label className="block text-sm">Budget amount<input required inputMode="decimal" className={inputClass} placeholder="12000.00" value={budget.amount} onChange={e => setBudget({ ...budget, amount: e.target.value })} /></label>
          <div className="grid grid-cols-2 gap-3">
            <label className="block min-w-0 text-sm">Start<input required type="date" className={inputClass} value={budget.startDate} onChange={e => setBudget({ ...budget, startDate: e.target.value })} /></label>
            <label className="block min-w-0 text-sm">End<input required type="date" className={inputClass} value={budget.endDate} onChange={e => setBudget({ ...budget, endDate: e.target.value })} /></label>
          </div>
          <div className="flex gap-2"><button disabled={saving} className={primary}>{saving ? "Saving…" : "Save budget"}</button><button type="button" className={secondary} onClick={() => setBudgetOpen(false)}>Cancel</button></div>
        </form>}

        {entryOpen && <form onSubmit={saveEntry} className="surface-card space-y-3 p-5">
          <h2 className="text-lg font-semibold">{entryId === null ? "Add entry" : "Edit entry"}</h2>
          <div className="grid grid-cols-2 gap-3">
            <label className="block text-sm">Type<select className={inputClass} value={entry.kind} onChange={e => setEntry({ ...entry, kind: e.target.value as EntryForm["kind"] })}><option value="EXPENSE">Expense</option><option value="REFUND">Refund</option></select></label>
            <label className="block text-sm">Amount<input autoFocus required inputMode="decimal" className={inputClass} placeholder="0.00" value={entry.amount} onChange={e => setEntry({ ...entry, amount: e.target.value })} /></label>
          </div>
          <label className="block text-sm">Category<input required maxLength={50} list="spending-categories" className={inputClass} value={entry.category} onChange={e => setEntry({ ...entry, category: e.target.value })} /><datalist id="spending-categories">{categories.map(c => <option key={c} value={c} />)}</datalist></label>
          <label className="block text-sm">Date<input required type="date" className={inputClass} value={entry.occurredOn} onChange={e => setEntry({ ...entry, occurredOn: e.target.value })} /></label>
          <label className="block text-sm">Merchant <span className="text-[var(--ink-muted)]">(optional)</span><input maxLength={100} className={inputClass} value={entry.merchant} onChange={e => setEntry({ ...entry, merchant: e.target.value })} /></label>
          <details><summary className="cursor-pointer text-sm text-[var(--ink-muted)]">Payment method and note</summary><div className="space-y-3 pt-3">
            <label className="block text-sm">Payment method<input maxLength={100} className={inputClass} value={entry.paymentMethod} onChange={e => setEntry({ ...entry, paymentMethod: e.target.value })} /></label>
            <label className="block text-sm">Note<input maxLength={500} className={inputClass} value={entry.note} onChange={e => setEntry({ ...entry, note: e.target.value })} /></label>
          </div></details>
          <p className="text-xs text-[var(--ink-muted)]">Refunds reduce spending for the date you enter.</p>
          <div className="flex gap-2"><button disabled={saving} className={primary}>{saving ? "Saving…" : "Save entry"}</button><button type="button" className={secondary} onClick={() => setEntryOpen(false)}>Cancel</button></div>
        </form>}

        {visible.length > 0 && <section className="surface-card space-y-3 p-5">
          <h2 className="font-semibold">By category</h2>
          {categoriesTotal.map(([name, total]) => <div key={name} className="flex justify-between gap-3 text-sm"><span>{name}</span><span className="tabular font-semibold">{formatMoney(total, currency)}</span></div>)}
        </section>}
        <section className="surface-card p-5">
          <div className="mb-2 flex items-center gap-2"><Wallet className="h-4 w-4" /><h2 className="font-semibold">Entries</h2></div>
          {visible.length === 0 ? <p className="py-4 text-sm text-[var(--ink-muted)]">No entries in this view yet.</p> : <ul>
            {visible.map(e => <li key={e.id} className="flex flex-wrap items-center gap-2 border-t border-[var(--line)] py-3">
              <div className="min-w-0 flex-1"><p className="break-words text-sm font-semibold">{e.merchant || e.category}</p><p className="text-xs text-[var(--ink-muted)]">{e.category} · {e.occurredOn}{e.paymentMethod ? ` · ${e.paymentMethod}` : ""}{e.kind === "REFUND" ? " · Refund" : ""}</p>{e.note && <p className="break-words text-xs text-[var(--ink-muted)]">{e.note}</p>}</div>
              <span className="tabular text-sm font-semibold">{e.kind === "REFUND" ? "+" : "−"}{formatMoney(e.amount, currency)}</span>
              <button aria-label={`Edit ${e.merchant || e.category}`} className="rounded-full p-2" onClick={() => editEntry(e)}><Pencil className="h-4 w-4" /></button>
              <button aria-label={`Delete ${e.merchant || e.category}`} className="rounded-full p-2 text-[var(--danger)]" onClick={() => void removeEntry(e)}><Trash2 className="h-4 w-4" /></button>
            </li>)}
          </ul>}
        </section>
      </>}
    </div>
  );
}
