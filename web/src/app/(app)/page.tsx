"use client";

import { useMotionTiming } from "@/lib/use-motion-timing";

import {
  ArrowRight,
  Calendar,
  Check,
  CheckCircle2,
  ChevronDown,
  Eye,
  EyeOff,
  GripVertical,
  Pencil,
  Plus,
  RefreshCw,
  Search,
  Trash2,
  X,
} from "lucide-react";
import { AnimatePresence, Reorder, motion, useDragControls } from "motion/react";
import { dashboardClass, dashboardSkeleton, summaryAmount, summaryClass, summaryLabelClass } from "@/lib/dashboard";
import { useSpendingPreference } from "@/lib/spending-pref";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { budgetEnd, cents } from "@/lib/spending";
import { type FormEvent, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { BrandLogo } from "@/components/brand-logo";
import { CategoryIcon } from "@/components/category-icon";
import { EmptyRoutedArt } from "@/components/empty-routed-art";
import { IconPicker } from "@/components/icon-picker";
import { Select } from "@/components/ui-select";
import { ResponsiveSheet } from "@/components/responsive-sheet";
import { ScalingMoneyInput } from "@/components/scaling-money-input";
import { api, ApiError, effectiveItemAmount, formatCentsInput, formatMoney, formatShortDate } from "@/lib/api";
import { dueAttention, localDay } from "@/lib/due-attention";
import type {
  Destination,
  Payday,
  PaydayDetail,
  ResolvedBrandIcon,
  RouteItem,
  Settings,
} from "@/lib/types";
import { useBrandIcons } from "@/lib/use-brand-icons";
import { useLiveSync } from "@/lib/use-live-sync";
import { cn } from "@/lib/utils";

export default function ActivePage() {
  const timing = useMotionTiming();
  const router = useRouter();
  const [today, setToday] = useState(() => localDay(new Date()));
  useEffect(() => {
    let timer: number;
    function refreshDay() {
      window.clearTimeout(timer);
      const now = new Date();
      setToday(localDay(now));
      const midnight = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1);
      timer = window.setTimeout(refreshDay, midnight.getTime() - now.getTime());
    }
    refreshDay();
    window.addEventListener("focus", refreshDay);
    return () => {
      window.clearTimeout(timer);
      window.removeEventListener("focus", refreshDay);
    };
  }, []);
  const { enabled: spendingOn } = useSpendingPreference();
  const [draft, setDraft] = useState<{
    paydayId: number; startDate: string; endDate: string; amount: string;
  } | null>(null);
  const [payDraft, setPayDraft] = useState<{
    item: RouteItem;
    amount: string;
    destinationId: string;
    recordTransaction: boolean;
    error: string;
  } | null>(null);
  const [savingPay, setSavingPay] = useState(false);
  const [budgetError, setBudgetError] = useState("");
  const [savingBudget, setSavingBudget] = useState(false);
  const [paydays, setPaydays] = useState<Payday[]>([]);
  const [selectedId, setSelectedId] = useState<number | null>(null);
  const [detail, setDetail] = useState<PaydayDetail | null>(null);
  const [destinations, setDestinations] = useState<Destination[]>([]);
  const [currency, setCurrency] = useState("PHP");
  const [loading, setLoading] = useState(true);
  const [hideMoney, setHideMoney] = useState(false);

  const [editingItem, setEditingItem] = useState<RouteItem | null>(null);
  const [addOpen, setAddOpen] = useState(false);
  const [moneyInOpen, setMoneyInOpen] = useState(false);
  const [finishOpen, setFinishOpen] = useState(false);
  const [finishStep, setFinishStep] = useState<"confirm" | "resolve">("confirm");
  const [cycleSheetOpen, setCycleSheetOpen] = useState(false);
  const [otherPaydayOpen, setOtherPaydayOpen] = useState(false);
  const [cycleNote, setCycleNote] = useState("");
  const [cycleExpected, setCycleExpected] = useState("");
  const [otherTitle, setOtherTitle] = useState("");
  const [otherDate, setOtherDate] = useState("");
  const [otherExpected, setOtherExpected] = useState("");
  const [otherNote, setOtherNote] = useState("");
  const [customAmount, setCustomAmount] = useState("");
  const [skipExpanded, setSkipExpanded] = useState(false);
  const [skipReason, setSkipReason] = useState("");
  const [editDetailsOpen, setEditDetailsOpen] = useState(false);
  const [editName, setEditName] = useState("");
  const [editAmount, setEditAmount] = useState("");
  const [editMin, setEditMin] = useState("");
  const [editDueDate, setEditDueDate] = useState("");
  const [editDest, setEditDest] = useState("");
  const [editIcon, setEditIcon] = useState("");
  const [editItemError, setEditItemError] = useState<string | null>(null);
  const [itemName, setItemName] = useState("");
  const [itemAmount, setItemAmount] = useState("");
  const [itemMin, setItemMin] = useState("");
  const [itemDueDate, setItemDueDate] = useState("");
  const [itemDest, setItemDest] = useState<string>("");
  const [itemIcon, setItemIcon] = useState("");
  const [addItemError, setAddItemError] = useState<string | null>(null);
  const [moneyAmount, setMoneyAmount] = useState("");
  const [moneyNote, setMoneyNote] = useState("");
  const [moneySource, setMoneySource] = useState<"SALARY" | "OTHER">("SALARY");
  const [moneyError, setMoneyError] = useState<string | null>(null);
  const [moneyShake, setMoneyShake] = useState(0);
  const [busy, setBusy] = useState(false);
  const [toast, setToast] = useState<string | null>(null);
  const [searchQuery, setSearchQuery] = useState("");
  const [syncOffline, setSyncOffline] = useState(false);
  const searchInputRef = useRef<HTMLInputElement | null>(null);

  const showToast = useCallback((msg: string) => {
    setToast(msg);
    window.setTimeout(() => setToast((cur) => (cur === msg ? null : cur)), 2600);
  }, []);

  const loadAll = useCallback(async (preferId?: number | null) => {
    try {
      const [openList, settings, dests] = await Promise.all([
        api.post<Payday[]>("/api/v1/paydays/ensure-upcoming"),
        api.get<Settings>("/api/v1/settings"),
        api.get<Destination[]>("/api/v1/destinations"),
      ]);
      setPaydays(openList);
      setCurrency(settings.currency);
      setDestinations(dests);
      const nextId =
        preferId && openList.some((p) => p.id === preferId)
          ? preferId
          : (openList[0]?.id ?? null);
      setSelectedId(nextId);
      if (nextId !== null) {
        const d = await api.get<PaydayDetail>(`/api/v1/paydays/${nextId}`);
        setDetail(d);
      } else {
        setDetail(null);
      }
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadAll();
  }, [loadAll]);

  useLiveSync(
    () => {
      void loadAll(selectedId);
    },
    useCallback((status: "online" | "offline") => setSyncOffline(status === "offline"), []),
  );

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        searchInputRef.current?.focus();
        return;
      }
      if (e.key === "Escape" && searchQuery && document.activeElement === searchInputRef.current) {
        setSearchQuery("");
        searchInputRef.current?.blur();
        return;
      }
      if (e.metaKey || e.ctrlKey || e.altKey) return;
      const target = e.target as HTMLElement | null;
      if (
        target?.closest("input, select, textarea, [contenteditable='true']") ||
        document.querySelector("[role='dialog'], [data-vaul-drawer]")
      ) {
        return;
      }
      const key = e.key.toLowerCase();
      if (key === "/") {
        e.preventDefault();
        searchInputRef.current?.focus();
      } else if (key === "n") {
        e.preventDefault();
        setAddOpen(true);
      } else if (key === "m") {
        e.preventDefault();
        setMoneyInOpen(true);
      } else if (key === "r") {
        e.preventDefault();
        void loadAll(selectedId);
        showToast("Refreshed");
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [loadAll, selectedId, showToast, searchQuery]);

  const latestOrderRef = useRef<number[]>([]);
  const brandNames = useMemo(
    () => [
      ...(detail?.items ?? []).map((i) => i.name),
      ...destinations.map((d) => d.name),
    ],
    [detail?.items, destinations],
  );
  const brandIcons = useBrandIcons(brandNames);

  useEffect(() => {
    // Next commits the new address after rendering the destination.
    if (loading) return;
    const url = new URL(window.location.href);
    if (url.searchParams.get("add") !== "1") return;
    const frame = window.requestAnimationFrame(() => {
      url.searchParams.delete("add");
      window.history.replaceState(null, "", url);
      setAddOpen(true);
    });
    return () => window.cancelAnimationFrame(frame);
  }, [loading]);

  useEffect(() => {
    const onQuickAdd = () => setAddOpen(true);
    window.addEventListener("kinsena:quick-add", onQuickAdd);
    return () => window.removeEventListener("kinsena:quick-add", onQuickAdd);
  }, []);

  async function selectPayday(id: number) {
    setSelectedId(id);
    const d = await api.get<PaydayDetail>(`/api/v1/paydays/${id}`);
    setDetail(d);
  }

  const pendingConfirmations = useRef(new Set<number>());

  async function toggleDone(item: RouteItem) {
    if (spendingOn && !item.isDone && item.decision !== "SKIPPED") {
      const planned = effectiveItemAmount(item);
      setPayDraft({
        item,
        amount: formatCentsInput(planned > 0 ? planned : item.fullAmount),
        destinationId: item.destinationId?.toString() ?? "",
        recordTransaction: true,
        error: "",
      });
      return;
    }
    const pending = pendingConfirmations.current;
    if (pending.has(item.id)) return;
    pending.add(item.id);
    try {
      let message: string;
      try {
        if (spendingOn && item.isDone) {
          await api.post(`/api/v1/items/${item.id}/undo-pay`, {
            expectedRevision: item.revision,
          });
        } else {
          await api.put(`/api/v1/items/${item.id}/done`, {
            isDone: !item.isDone,
            expectedRevision: item.revision,
          });
        }
        message = item.isDone ? `Unmarked ${item.name}` : `Allocated ${item.name}`;
      } catch (error) {
        message = error instanceof ApiError && error.status === 409
          ? `${item.name} changed. Review its current status.`
          : `Couldn't confirm ${item.name}. Check its status before retrying.`;
      }
      // A lost response can still mean the server committed the change.
      await loadAll(selectedId);
      showToast(message);
    } catch {
      showToast("Couldn't refresh. Check the checklist before retrying.");
    } finally {
      pending.delete(item.id);
    }
  }

  async function confirmBillPayment(event: FormEvent) {
    event.preventDefault();
    if (!payDraft || savingPay) return;
    const actualAmount = cents(payDraft.amount);
    if (!actualAmount) {
      setPayDraft({ ...payDraft, error: "Enter an amount greater than zero." });
      return;
    }
    setSavingPay(true);
    try {
      await api.post(`/api/v1/items/${payDraft.item.id}/pay`, {
        actualAmount,
        expectedRevision: payDraft.item.revision,
        recordTransaction: payDraft.recordTransaction,
        destinationId: payDraft.destinationId ? Number(payDraft.destinationId) : null,
        occurredOn: today,
      });
      const paidName = payDraft.item.name;
      setPayDraft(null);
      await loadAll(selectedId);
      showToast(`Marked ${paidName} paid`);
    } catch (error) {
      if (error instanceof ApiError && error.status === 409) {
        setPayDraft(null);
        await loadAll(selectedId);
        showToast(`${payDraft.item.name} changed. Review its current status.`);
      } else {
        setPayDraft({
          ...payDraft,
          error: error instanceof Error ? error.message : "Could not record payment.",
        });
      }
    } finally {
      setSavingPay(false);
    }
  }

  function openItemSheet(item: RouteItem, amountSeed?: number) {
    setEditingItem(item);
    setCustomAmount(formatCentsInput(amountSeed ?? (item.chosenAmount || item.fullAmount)));
    setSkipExpanded(false);
    setSkipReason(item.decisionReason ?? "");
    setEditDetailsOpen(false);
    setEditItemError(null);
    setEditName(item.name);
    setEditAmount(formatCentsInput(item.fullAmount));
    setEditMin(formatCentsInput(item.minimumAmount));
    setEditDueDate(item.dueDate ?? "");
    setEditDest(item.destinationId?.toString() ?? "");
    setEditIcon(item.icon ?? "");
  }

  async function decide(
    item: RouteItem,
    decision: "FULL" | "MINIMUM" | "CUSTOM" | "SKIPPED",
    amount?: string,
    reason?: string,
  ) {
    setBusy(true);
    try {
      await api.post(`/api/v1/items/${item.id}/decide`, {
        decision,
        ...(decision === "CUSTOM" ? { customAmount: amount } : {}),
        ...(decision === "SKIPPED" && reason?.trim() ? { reason: reason.trim() } : {}),
      });
      await loadAll(selectedId);
      setEditingItem(null);
      showToast(`Updated ${item.name}`);
    } finally {
      setBusy(false);
    }
  }

  async function saveItemDetails(e: FormEvent) {
    e.preventDefault();
    if (!editingItem) return;
    setEditItemError(null);
    setBusy(true);
    try {
      await api.patch(`/api/v1/items/${editingItem.id}`, {
        name: editName.trim(),
        fullAmount: editAmount.trim() || "0",
        minimumAmount: editMin.trim(),
        destinationId: editDest ? Number(editDest) : null,
        dueDate: editDueDate.trim(),
        icon: editIcon.trim(),
      });
      await loadAll(selectedId);
      setEditingItem(null);
      showToast(`Saved ${editName.trim()}`);
    } catch (err) {
      setEditItemError(
        err instanceof Error ? err.message : "Could not save item details.",
      );
    } finally {
      setBusy(false);
    }
  }

  async function deleteIncome(incomeId: number) {
    if (!selectedId) return;
    setBusy(true);
    try {
      await api.del(`/api/v1/paydays/${selectedId}/incomes/${incomeId}`);
      await loadAll(selectedId);
      showToast("Removed money in entry");
    } finally {
      setBusy(false);
    }
  }

  async function deleteItem(item: RouteItem) {
    setBusy(true);
    try {
      await api.del(`/api/v1/items/${item.id}`);
      await loadAll(selectedId);
      setEditingItem(null);
      showToast(`Removed ${item.name}`);
    } finally {
      setBusy(false);
    }
  }

  async function handleAddItem(e: FormEvent) {
    e.preventDefault();
    if (!selectedId) return;
    setAddItemError(null);
    setBusy(true);
    try {
      await api.post(`/api/v1/paydays/${selectedId}/items`, {
        name: itemName.trim(),
        fullAmount: itemAmount.trim() || "0",
        minimumAmount: itemMin.trim() || undefined,
        destinationId: itemDest ? Number(itemDest) : null,
        dueDate: itemDueDate.trim() || undefined,
        icon: itemIcon.trim() || undefined,
      });
      setItemName("");
      setItemAmount("");
      setItemMin("");
      setItemDueDate("");
      setItemDest("");
      setItemIcon("");
      setAddOpen(false);
      await loadAll(selectedId);
      showToast("Added item");
    } catch (err) {
      setAddItemError(err instanceof Error ? err.message : "Could not add item.");
    } finally {
      setBusy(false);
    }
  }

  async function handleAddMoney(e: FormEvent) {
    e.preventDefault();
    if (!selectedId) return;
    const cleaned = moneyAmount.replace(/,/g, "").trim();
    const numeric = Number(cleaned);
    if (!cleaned || Number.isNaN(numeric) || numeric <= 0) {
      setMoneyError("Enter an amount greater than zero.");
      setMoneyShake((k) => k + 1);
      return;
    }
    setMoneyError(null);
    setBusy(true);
    try {
      await api.post(`/api/v1/paydays/${selectedId}/incomes`, {
        amount: cleaned,
        source: moneySource,
        note: moneyNote.trim() || undefined,
      });
      setMoneyAmount("");
      setMoneyNote("");
      setMoneyInOpen(false);
      await loadAll(selectedId);
      showToast("Added money in");
    } finally {
      setBusy(false);
    }
  }

  async function commitReorder(itemIds: number[]) {
    if (!selectedId || itemIds.length < 2) return;
    await api.post(`/api/v1/paydays/${selectedId}/reorder`, { itemIds });
  }

  function handleReorder(nextOpen: RouteItem[]) {
    latestOrderRef.current = nextOpen.map((i) => i.id);
    setDetail((prev) => {
      if (!prev) return prev;
      const doneAndSkipped = prev.items.filter((i) => i.isDone || i.decision === "SKIPPED");
      return { ...prev, items: [...nextOpen, ...doneAndSkipped] };
    });
  }

  async function saveCycleDetails(e: FormEvent) {
    e.preventDefault();
    if (!selectedId) return;
    setBusy(true);
    try {
      await api.patch(`/api/v1/paydays/${selectedId}`, {
        expectedAmount: cycleExpected.trim(),
        note: cycleNote.trim(),
      });
      setCycleSheetOpen(false);
      await loadAll(selectedId);
      showToast("Updated payday");
    } finally {
      setBusy(false);
    }
  }

  async function createOtherPayday(e: FormEvent) {
    e.preventDefault();
    if (!otherTitle.trim() || !otherDate) return;
    setBusy(true);
    try {
      const created = await api.post<Payday>("/api/v1/paydays", {
        title: otherTitle.trim(),
        cadence: "OTHER",
        scheduledDate: otherDate,
        payDate: otherDate,
        expectedAmount: otherExpected.trim() || undefined,
        note: otherNote.trim() || undefined,
      });
      setOtherTitle("");
      setOtherDate("");
      setOtherExpected("");
      setOtherNote("");
      setOtherPaydayOpen(false);
      await loadAll(created.id);
      showToast(`Created ${created.title}`);
    } finally {
      setBusy(false);
    }
  }

  async function finishPayday(skipOpen = false) {
    if (!selectedId || !detail) return;
    setBusy(true);
    try {
      if (skipOpen && openItems.length > 0) {
        await Promise.all(
          openItems.map((item) =>
            api.post(`/api/v1/items/${item.id}/decide`, {
              decision: "SKIPPED",
              reason: "Skipped when finishing payday",
            }),
          ),
        );
      }
      await api.post(`/api/v1/paydays/${selectedId}/finish`);
      setFinishOpen(false);
      setFinishStep("confirm");
      await loadAll(null);
      showToast(`Finished ${detail.payday.title}`);
    } finally {
      setBusy(false);
    }
  }

  const destMap = new Map(destinations.map((d) => [d.id, d.name]));
  const items = detail?.items ?? [];
  const openItems = items.filter((i) => !i.isDone && i.decision !== "SKIPPED");
  const doneItems = items.filter((i) => i.isDone);
  const skippedItems = items.filter((i) => i.decision === "SKIPPED" && !i.isDone);

  const moneyIn = (detail?.incomes ?? []).reduce((sum, inc) => sum + inc.amount, 0);
  const routed = doneItems.reduce((sum, i) => sum + effectiveItemAmount(i), 0);
  const remainingToRoute = openItems.reduce((sum, i) => sum + effectiveItemAmount(i), 0);
  const planned = routed + remainingToRoute;
  const freeAfterPlanned = moneyIn - planned;

  const allocation = draft ? cents(draft.amount) : null;
  const validAllocation = allocation !== null && allocation > 0 && allocation <= freeAfterPlanned;

  function planSpending(payday: Payday) {
    setBudgetError("");
    setDraft({
      paydayId: payday.id,
      startDate: payday.payDate,
      endDate: budgetEnd(payday.payDate, paydays.map(p => p.payDate)),
      amount: formatCentsInput(freeAfterPlanned),
    });
  }

  async function saveSpendingPlan(event: FormEvent) {
    event.preventDefault();
    if (!spendingOn || !draft || draft.paydayId !== detail?.payday.id || !validAllocation || savingBudget) return;
    setSavingBudget(true);
    setBudgetError("");
    try {
      const created = await api.post<{ id: number }>("/api/v1/spending/budgets", {
        ...draft, name: "Everyday spending", amount: allocation,
      });
      setDraft(null);
      router.push(`/spending/?budget=${created.id}`);
    } catch (error) {
      setBudgetError(error instanceof ApiError ? error.message : "Could not confirm the budget. Refresh before retrying.");
    } finally {
      setSavingBudget(false);
    }
  }

  const masked = (value: number) => (hideMoney ? "••••••" : formatMoney(value, currency));

  if (loading) return dashboardSkeleton;

  return (
    <div className={dashboardClass}>
      {/* Top header row matching mintday */}
      <div className="flex items-center justify-between gap-2">
        <div className="flex shrink-0 items-center gap-2.5 md:hidden">
          <BrandLogo size={32} />
          <span className="font-display text-[19px] font-bold tracking-tight text-[var(--ink)]">
            kinsena
          </span>
        </div>

        <div className="hidden min-w-0 items-center gap-1 overflow-x-auto rounded-full bg-[var(--bg-subtle)] p-1 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden md:flex">
          {paydays.map((p) => {
            const active = p.id === selectedId;
            return (
              <button
                key={p.id}
                type="button"
                aria-pressed={active}
                onClick={() => void selectPayday(p.id)}
                className={cn(
                  "relative shrink-0 rounded-full px-3.5 py-1.5 text-[13px] font-medium whitespace-nowrap transition-colors",
                  active ? "text-[var(--ink)]" : "text-[var(--ink-muted)] hover:text-[var(--ink)]",
                )}
              >
                {active && (
                  <motion.span
                    layoutId="payday-pill"
                    className="surface-card absolute inset-0 rounded-full"
                    transition={timing.selection}
                  />
                )}
                <span className="relative z-10">{p.title.replace(/\s+payday$/i, "")}</span>
              </button>
            );
          })}
        </div>

        <div className="flex shrink-0 items-center gap-2">
          <button
            type="button"
            onClick={() => setMoneyInOpen(true)}
            className="hidden h-9 shrink-0 items-center gap-1.5 rounded-full bg-[var(--bg-surface)] px-3.5 text-[13px] font-medium whitespace-nowrap text-[var(--ink)] shadow-[var(--shadow-card)] sm:flex"
          >
            <Plus className="h-3.5 w-3.5 shrink-0" strokeWidth={2.2} />
            Money in
          </button>
          <button
            type="button"
            onClick={() => setAddOpen(true)}
            className="hidden h-9 shrink-0 items-center gap-1.5 rounded-full bg-[var(--brand-mint)] px-4 text-[13px] font-semibold whitespace-nowrap text-[var(--brand-accent-ink)] shadow-xs transition-transform hover:brightness-95 active:scale-95 sm:flex"
          >
            <Plus className="h-3.5 w-3.5 shrink-0" strokeWidth={2.5} />
            Add item
          </button>
          <Link
            href="/calendar"
            aria-label="Pay calendar"
            title="Full-year pay calendar"
            className="flex h-9 w-9 shrink-0 items-center justify-center rounded-full bg-[var(--bg-surface)] text-[var(--ink-secondary)] shadow-[var(--shadow-card)] transition-transform hover:text-[var(--ink)] active:scale-95 md:hidden"
          >
            <Calendar className="h-4 w-4" strokeWidth={1.9} />
          </Link>
          <button
            type="button"
            onClick={() => void loadAll(selectedId)}
            aria-label="Refresh"
            className="flex h-9 w-9 shrink-0 items-center justify-center rounded-full bg-[var(--bg-surface)] text-[var(--ink-secondary)] shadow-[var(--shadow-card)] transition-transform hover:text-[var(--ink)] active:scale-95"
          >
            <RefreshCw className="h-4 w-4" strokeWidth={1.9} />
          </button>
        </div>
      </div>

      {detail && (
        <>
          {/* Mobile payday switcher lives outside the card so nav and status stay separate */}
          <div className="flex items-center justify-between gap-2 md:hidden">
            <div className="surface-card inline-flex min-w-0 items-center gap-1 overflow-x-auto rounded-full p-1 [scrollbar-width:none]">
              {paydays.map((p) => {
                const active = p.id === selectedId;
                return (
                  <button
                    key={p.id}
                    type="button"
                    aria-pressed={active}
                    onClick={() => void selectPayday(p.id)}
                    className={cn(
                      "shrink-0 whitespace-nowrap rounded-full px-3.5 py-1.5 text-[12.5px] font-semibold transition-colors max-[375px]:px-2",
                      active
                        ? "bg-[var(--accent)] text-[var(--accent-ink)]"
                        : "text-[var(--ink-secondary)] hover:text-[var(--ink)]",
                    )}
                  >
                    {p.title.replace(/\s+payday$/i, "")}
                  </button>
                );
              })}
              <button
                type="button"
                onClick={() => {
                  const d = new Date();
                  setOtherDate(
                    `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`,
                  );
                  setOtherPaydayOpen(true);
                }}
                aria-label="New off-cycle payday"
                title="Add off-cycle payday"
                className="flex h-7 w-7 shrink-0 items-center justify-center rounded-full text-[var(--ink-secondary)] transition-colors hover:bg-[var(--bg-subtle)] hover:text-[var(--ink)]"
              >
                <Plus className="h-3.5 w-3.5" strokeWidth={2.4} />
              </button>
            </div>
          </div>

          {/* Self-explanatory calm hero: every label matches one segment of the bar */}
          <section className={summaryClass}>
            <div className="relative">
              <div className="min-w-0">
                <div className="flex items-center gap-1">
                  <span className={summaryLabelClass}>
                    {freeAfterPlanned >= 0 ? "Left after bills" : "Short of bills"}
                  </span>
                  <button
                    type="button"
                    onClick={() => setHideMoney((h) => !h)}
                    aria-label={hideMoney ? "Show amounts" : "Hide amounts"}
                    className="-my-2 inline-flex h-9 w-9 items-center justify-center rounded-full text-[var(--ink-muted)] transition-colors hover:text-[var(--ink)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)]"
                  >
                    {hideMoney ? (
                      <Eye className="h-3.5 w-3.5" strokeWidth={2} />
                    ) : (
                      <EyeOff className="h-3.5 w-3.5" strokeWidth={2} />
                    )}
                  </button>
                </div>
                {summaryAmount(masked(Math.abs(freeAfterPlanned)))}
                <p className="tabular mt-1.5 text-[12px] text-[var(--ink-muted)]">
                  {masked(moneyIn)} in · {masked(routed + remainingToRoute)} bills
                </p>
              </div>

              <button
                type="button"
                onClick={() => {
                  setCycleNote(detail.payday.note ?? "");
                  setCycleExpected(formatCentsInput(detail.payday.expectedAmount));
                  setCycleSheetOpen(true);
                }}
                aria-label="Edit payday details"
                title="Edit payday note or expected amount"
                className="absolute -right-2 -top-2 inline-flex min-h-[36px] shrink-0 items-center gap-1 rounded-full px-2.5 py-1.5 text-right text-[12px] font-semibold text-[var(--ink-muted)] transition-colors hover:bg-[var(--bg-subtle)] hover:text-[var(--ink)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)]"
              >
                <span>{formatShortDate(detail.payday.payDate)}</span>
                <Pencil className="h-3 w-3 opacity-70" />
              </button>
            </div>

            {/* 3-part paycheck bar with 1-to-1 matching labels */}
            {(() => {
              const barTotal = Math.max(moneyIn, routed + remainingToRoute, 1);
              const paidPct = Math.round((routed / barTotal) * 100);
              const unpaidPct = Math.round((remainingToRoute / barTotal) * 100);
              const freePct = Math.max(0, 100 - paidPct - unpaidPct);
              const shortMoney = (v: number) => {
                if (hideMoney) return "••••";
                const abs = Math.abs(v) / 100;
                const sym = currency === "PHP" ? "₱" : "";
                if (abs >= 1000) return `${sym}${(abs / 1000).toFixed(1).replace(/\.0$/, "")}k`;
                return `${sym}${Math.round(abs)}`;
              };

              return (
                <div className="mt-4 space-y-3">
                  <div className="flex h-3 w-full gap-1 overflow-hidden rounded-full bg-[var(--bg-subtle)] p-0.5">
                    {routed > 0 && (
                      <motion.div
                        initial={false}
                        animate={{ width: `${Math.max(4, paidPct)}%` }}
                        transition={timing.progress}
                        className="h-full rounded-full bg-[var(--accent)]"
                      />
                    )}
                    {remainingToRoute > 0 && (
                      <motion.div
                        initial={false}
                        animate={{ width: `${Math.max(4, unpaidPct)}%` }}
                        transition={timing.progress}
                        className="h-full rounded-full bg-[var(--positive-bar)] opacity-55"
                      />
                    )}
                    {freeAfterPlanned > 0 && (
                      <motion.div
                        initial={false}
                        animate={{ width: `${Math.max(4, freePct)}%` }}
                        transition={timing.progress}
                        className="h-full rounded-full bg-[var(--bg-hover)]"
                      />
                    )}
                  </div>

                  <div className="grid grid-cols-3 gap-2 text-[12px]">
                    <div className="min-w-0">
                      <span className="flex items-center gap-1.5 text-[11px] font-medium text-[var(--ink-muted)]">
                        <span className="h-2 w-2 rounded-full bg-[var(--accent)]" />
                        Paid
                      </span>
                      <p className="tabular mt-0.5 font-bold text-[var(--ink)]">
                        {shortMoney(routed)}
                      </p>
                    </div>
                    <div className="min-w-0">
                      <span className="flex items-center gap-1.5 text-[11px] font-medium text-[var(--ink-muted)]">
                        <span className="h-2 w-2 rounded-full bg-[var(--positive-bar)] opacity-70" />
                        Unpaid
                      </span>
                      <p className="tabular mt-0.5 font-bold text-[var(--ink)]">
                        {shortMoney(remainingToRoute)}
                      </p>
                    </div>
                    <div className="min-w-0">
                      <span className="flex items-center gap-1.5 text-[11px] font-medium text-[var(--ink-muted)]">
                        <span className="h-2 w-2 rounded-full bg-[var(--bg-hover)] ring-1 ring-inset ring-[var(--line-strong)]" />
                        Free
                      </span>
                      <p className="tabular mt-0.5 font-bold text-[var(--ink)]">
                        {freeAfterPlanned >= 0 ? shortMoney(freeAfterPlanned) : `-${shortMoney(freeAfterPlanned)}`}
                      </p>
                    </div>
                  </div>

                  {detail.payday.note && <p className="truncate text-xs text-[var(--ink-muted)]">{detail.payday.note}</p>}
                  <div className="flex gap-2 empty:hidden">
                    <button type="button" onClick={() => setMoneyInOpen(true)}
                      className="flex min-h-11 flex-1 items-center justify-center gap-1 rounded-full bg-[var(--bg-subtle)] text-[13px] font-semibold sm:hidden">
                      <Plus className="size-4" /> Money in
                    </button>
                    {spendingOn && (detail.spendingBudgetId ? (
                      <Link href={`/spending/?budget=${detail.spendingBudgetId}`} aria-label="View spending budget"
                        className="flex min-h-11 flex-1 items-center justify-center gap-1 rounded-full bg-[var(--bg-subtle)] text-[13px] font-semibold">
                        Spending <ArrowRight className="size-4" />
                      </Link>
                    ) : freeAfterPlanned > 0 && !hideMoney && (
                      <button type="button" onClick={() => planSpending(detail.payday)} aria-label="Plan daily spending"
                        className="flex min-h-11 flex-1 items-center justify-center gap-1 rounded-full bg-[var(--pastel-mint)] text-[13px] font-semibold text-[var(--pastel-mint-ink)]">
                        Set budget <ArrowRight className="size-4" />
                      </button>
                    ))}
                  </div>
                </div>
              );
            })()}
          </section>

          {syncOffline && (
            <div
              role="status"
              className="rounded-[14px] bg-[var(--warning-soft)] px-4 py-2.5 text-[12.5px] font-medium text-[var(--warning)]"
            >
              Offline, showing last synced data. Changes will retry when reconnected.
            </div>
          )}

          {/* Checklist inside crisp surface card */}
          {(() => {
            const q = searchQuery.trim().toLowerCase();
            const matches = (item: RouteItem) => {
              if (!q) return true;
              const dName = item.destinationId ? (destMap.get(item.destinationId) ?? "") : "";
              return item.name.toLowerCase().includes(q) || dName.toLowerCase().includes(q);
            };
            const visibleOpen = openItems.filter(matches);
            const visibleDone = doneItems.filter(matches);
            const visibleSkipped = skippedItems.filter(matches);

            return (
              <>
                <section className="space-y-2.5 pt-1">
                  <div className="flex flex-wrap items-center justify-between gap-2 px-1">
                    <h2 className="text-[18px] font-bold tracking-tight text-[var(--ink)]">
                      To allocate{" "}
                      <span className="tabular ml-1 text-[13px] font-semibold text-[var(--ink-muted)]">
                        {visibleOpen.length}
                      </span>
                    </h2>

                    <div className="flex items-center gap-2">
                      {(openItems.length > 0 || doneItems.length > 0) && (
                        <div className="relative flex items-center">
                          <Search
                            className="pointer-events-none absolute left-3 h-3.5 w-3.5 text-[var(--ink-muted)]"
                            strokeWidth={2}
                          />
                          <input
                            ref={searchInputRef}
                            type="search"
                            value={searchQuery}
                            onChange={(e) => setSearchQuery(e.target.value)}
                            placeholder="Search"
                            aria-label="Search bills"
                            className="h-9 w-[128px] rounded-full bg-[var(--bg-surface)] pl-8 pr-7 text-[12.5px] text-[var(--ink)] shadow-[var(--shadow-card)] placeholder:text-[var(--ink-muted)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)] sm:w-[190px]"
                          />
                          {searchQuery ? (
                            <button
                              type="button"
                              onClick={() => setSearchQuery("")}
                              aria-label="Clear search"
                              className="absolute right-2 flex h-5 w-5 items-center justify-center rounded-full text-[var(--ink-muted)] hover:bg-[var(--bg-subtle)] hover:text-[var(--ink)]"
                            >
                              <X className="h-3 w-3" />
                            </button>
                          ) : (
                            <kbd className="pointer-events-none absolute right-2.5 hidden rounded border border-[var(--line-strong)] px-1 text-[9.5px] font-semibold text-[var(--ink-muted)] sm:inline-block">
                              /
                            </kbd>
                          )}
                        </div>
                      )}

                      {openItems.length === 0 && doneItems.length > 0 && (
                        <button
                          type="button"
                          onClick={() => setFinishOpen(true)}
                          disabled={busy}
                          className="inline-flex h-9 shrink-0 items-center gap-1.5 whitespace-nowrap rounded-full bg-[var(--positive-soft)] px-3.5 text-[12.5px] font-semibold text-[var(--positive)] transition hover:opacity-90 disabled:opacity-50"
                        >
                          <CheckCircle2 className="h-3.5 w-3.5" strokeWidth={2.2} />
                          Finish payday
                        </button>
                      )}
                    </div>
                  </div>

                  {visibleOpen.length > 0 && (
                    <div className="hidden items-center gap-3 px-4 text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)] lg:flex">
                      <span className="flex-1 pl-[24px]">Item</span>
                      <span className="w-[96px] text-right">Amount</span>
                      <span className="w-[36px]" />
                    </div>
                  )}

                  {visibleOpen.length === 0 ? (
                    <div className="surface-card flex flex-col items-center px-6 py-10 text-center">
                      {q ? (
                        <>
                          <div className="mb-3 flex h-11 w-11 items-center justify-center rounded-full bg-[var(--bg-subtle)] text-[var(--ink-muted)]">
                            <Search className="h-5 w-5" strokeWidth={1.9} />
                          </div>
                          <p className="text-[14px] font-medium text-[var(--ink)]">
                            No items match &ldquo;{searchQuery}&rdquo;.
                          </p>
                        </>
                      ) : (
                        <>
                          <EmptyRoutedArt done={doneItems.length > 0} />
                          <p className="text-[15px] font-semibold text-[var(--ink)]">
                            {doneItems.length > 0
                              ? "Everything is allocated"
                              : "Nothing to allocate yet"}
                          </p>
                          {doneItems.length === 0 && <p className="mt-1 text-sm text-[var(--ink-muted)]">Add a bill or sync your defaults.</p>}
                        </>
                      )}
                    </div>
                  ) : (
                    <Reorder.Group
                      axis="y"
                      values={q ? visibleOpen : openItems}
                      onReorder={q ? () => {} : handleReorder}
                      className="surface-card divide-y divide-[var(--line)] overflow-hidden"
                    >
                      {visibleOpen.map((item) => {
                        const dName = item.destinationId ? destMap.get(item.destinationId) : undefined;
                        const brand =
                          brandIcons[item.name.trim()] ?? (dName ? brandIcons[dName.trim()] : undefined);
                        return (
                          <DraggableItemRow
                            key={item.id}
                            item={item}
                            today={today}
                            showGrip={!q && openItems.length > 1}
                            brand={brand}
                            destName={dName}
                            amountLabel={masked(effectiveItemAmount(item))}
                            onToggle={() => void toggleDone(item)}
                            onOpen={() => openItemSheet(item)}
                            onDragEnd={() => {
                              if (!q && latestOrderRef.current.length > 1) {
                                void commitReorder(latestOrderRef.current);
                              }
                            }}
                          />
                        );
                      })}
                    </Reorder.Group>
                  )}
                </section>

                {visibleDone.length > 0 && (
                  <section className="space-y-2 pt-1">
                    <h2 className="px-1 text-[15px] font-bold tracking-tight text-[var(--ink)]">
                      Allocated{" "}
                      <span className="tabular ml-1 text-[13px] font-medium text-[var(--ink-muted)]">
                        {visibleDone.length}
                      </span>
                    </h2>
                    <div className="surface-card divide-y divide-[var(--line)] overflow-hidden">
                      {visibleDone.map((item) => {
                        const dName = item.destinationId ? destMap.get(item.destinationId) : undefined;
                        const brand =
                          brandIcons[item.name.trim()] ?? (dName ? brandIcons[dName.trim()] : undefined);
                        return (
                          <ItemRow
                            key={item.id}
                            item={item}
                            brand={brand}
                            destName={dName}
                            amountLabel={masked(effectiveItemAmount(item))}
                            onToggle={() => void toggleDone(item)}
                            onOpen={() => openItemSheet(item)}
                          />
                        );
                      })}
                    </div>
                  </section>
                )}

                {visibleSkipped.length > 0 && (
                  <section className="space-y-1.5 pt-2">
                    <h2 className="text-[15px] font-semibold text-[var(--ink-muted)]">
                      Skipped{" "}
                      <span className="tabular ml-1 font-normal">{visibleSkipped.length}</span>
                    </h2>
                    <div className="divide-y divide-[var(--line)] opacity-60">
                      {visibleSkipped.map((item) => (
                        <ItemRow
                          key={item.id}
                          item={item}
                          destName={item.destinationId ? destMap.get(item.destinationId) : undefined}
                          amountLabel={masked(item.fullAmount)}
                          onToggle={() => void toggleDone(item)}
                          onOpen={() => openItemSheet(item, item.fullAmount)}
                        />
                      ))}
                    </div>
                  </section>
                )}
              </>
            );
          })()}
        </>
      )}

      {/* Edit / Route Sheet */}
      <ResponsiveSheet
        open={editingItem !== null}
        onOpenChange={(open) => !open && setEditingItem(null)}
        title={editingItem?.name ?? "Item"}
        description={
          editingItem?.dueDate ? `Due ${formatShortDate(editingItem.dueDate)}` : "Route this item"
        }
        footer={
          editingItem && (
            <button
              type="button"
              onClick={() => void deleteItem(editingItem)}
              disabled={busy}
              className="flex h-11 w-full items-center justify-center gap-1.5 rounded-full bg-[var(--danger-soft)] text-[13px] font-semibold text-[#b91c1c] dark:text-[var(--danger)]"
            >
              <Trash2 className="h-4 w-4" />
              Remove item
            </button>
          )
        }
      >
        {editingItem && (
          <div className="space-y-4">
            <button
              type="button"
              disabled={busy}
              onClick={() => void decide(editingItem, "FULL")}
              className="flex h-12 w-full items-center justify-center gap-2 rounded-full bg-[var(--ink)] px-5 text-[14px] font-semibold text-[var(--bg-canvas)] transition-transform active:scale-[0.98] focus-visible:ring-2 focus-visible:ring-[var(--accent)] focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--bg-surface)] focus-visible:outline-none disabled:opacity-50"
            >
              <span>Route full ({masked(editingItem.fullAmount)})</span>
              <ArrowRight className="h-4 w-4" strokeWidth={2.2} />
            </button>

            {(() => {
              const showMin =
                editingItem.minimumAmount !== null &&
                editingItem.minimumAmount > 0 &&
                editingItem.minimumAmount < editingItem.fullAmount;
              return (
                <div className="grid grid-cols-2 gap-2">
                  {showMin && (
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() => void decide(editingItem, "MINIMUM")}
                      className="h-11 rounded-full bg-[var(--bg-subtle)] text-[13px] font-semibold text-[var(--ink)] hover:bg-[var(--bg-hover)]"
                    >
                      Min ({masked(editingItem.minimumAmount!)})
                    </button>
                  )}
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() => setSkipExpanded((v) => !v)}
                    className={cn(
                      "h-11 rounded-full bg-[var(--bg-subtle)] text-[13px] font-semibold text-[var(--ink)] hover:bg-[var(--bg-hover)]",
                      !showMin && "col-span-2",
                    )}
                  >
                    Skip this payday
                  </button>
                </div>
              );
            })()}

            {skipExpanded && (
              <div className="space-y-2 rounded-[14px] border border-[var(--line)] bg-[var(--bg-subtle)]/60 p-3">
                <input
                  value={skipReason}
                  onChange={(e) => setSkipReason(e.target.value)}
                  placeholder="Optional reason (e.g. paid next cycle)"
                  className="h-10 w-full rounded-[10px] bg-[var(--bg-surface)] px-3 text-[13px] text-[var(--ink)] placeholder:text-[var(--ink-muted)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
                />
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => void decide(editingItem, "SKIPPED", undefined, skipReason)}
                  className="h-9 w-full rounded-full bg-[var(--pastel-butter)] text-[13px] font-semibold text-[var(--pastel-butter-ink)]"
                >
                  Confirm skip
                </button>
              </div>
            )}

            <form
              className="space-y-2 pt-1"
              onSubmit={(e) => {
                e.preventDefault();
                void decide(editingItem, "CUSTOM", customAmount);
              }}
            >
              <label
                htmlFor="custom-amount-input"
                className="block text-[13px] font-medium text-[var(--ink-secondary)]"
              >
                Custom amount
              </label>
              <div className="flex gap-2">
                <input
                  id="custom-amount-input"
                  inputMode="decimal"
                  value={customAmount}
                  onChange={(e) => setCustomAmount(e.target.value)}
                  className="tabular h-11 flex-1 rounded-[14px] bg-[var(--bg-subtle)] px-3.5 text-[15px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
                />
                <button
                  type="submit"
                  disabled={busy}
                  className="h-11 rounded-full bg-[var(--pastel-mint)] px-5 text-[13px] font-semibold text-[var(--pastel-mint-ink)]"
                >
                  Apply
                </button>
              </div>
            </form>

            <div className="rounded-[14px] border border-[var(--line)]">
              <button
                type="button"
                onClick={() => setEditDetailsOpen((v) => !v)}
                aria-expanded={editDetailsOpen}
                className="flex h-10 w-full items-center justify-between px-3.5 text-[13px] font-semibold text-[var(--ink)]"
              >
                <span>Edit item details</span>
                <ChevronDown
                  className={cn(
                    "h-4 w-4 text-[var(--ink-muted)] transition-transform",
                    editDetailsOpen && "rotate-180",
                  )}
                />
              </button>
              {editDetailsOpen && (
                <form
                  onSubmit={saveItemDetails}
                  className="space-y-3 border-t border-[var(--line)] p-3.5"
                >
                  <Field label="Name">
                    <input
                      required
                      value={editName}
                      onChange={(e) => {
                        setEditName(e.target.value);
                        if (editItemError) setEditItemError(null);
                      }}
                      className="h-10 w-full rounded-[10px] bg-[var(--bg-subtle)] px-3 text-[14px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
                    />
                  </Field>
                  <div className="grid grid-cols-2 gap-2.5">
                    <Field label="Full amount">
                      <input
                        inputMode="decimal"
                        value={editAmount}
                        onChange={(e) => {
                          setEditAmount(e.target.value);
                          if (editItemError) setEditItemError(null);
                        }}
                        className="tabular h-10 w-full rounded-[10px] bg-[var(--bg-subtle)] px-3 text-[14px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
                      />
                    </Field>
                    <Field label="Minimum">
                      <input
                        inputMode="decimal"
                        value={editMin}
                        onChange={(e) => {
                          setEditMin(e.target.value);
                          if (editItemError) setEditItemError(null);
                        }}
                        placeholder="Optional"
                        className="tabular h-10 w-full rounded-[10px] bg-[var(--bg-subtle)] px-3 text-[14px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
                      />
                    </Field>
                  </div>
                  <div className="grid grid-cols-2 gap-2.5">
                    <Field label="Due date">
                      <input
                        type="date"
                        value={editDueDate}
                        onChange={(e) => setEditDueDate(e.target.value)}
                        className="h-10 w-full rounded-[10px] bg-[var(--bg-subtle)] px-3 text-[13px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
                      />
                    </Field>
                    <Field label="Destination">
                      <Select
                        value={editDest}
                        onChange={(e) => setEditDest(e.target.value)}
                        className="h-10 rounded-[10px] text-[13px]"
                      >
                        <option value="">None</option>
                        {destinations.map((d) => (
                          <option key={d.id} value={d.id}>
                            {d.name}
                          </option>
                        ))}
                      </Select>
                    </Field>
                  </div>
                  <IconPicker value={editIcon} onChange={setEditIcon} />
                  {editItemError && (
                    <p
                      role="alert"
                      className="text-[13px] font-medium text-[var(--danger)]"
                    >
                      {editItemError}
                    </p>
                  )}
                  <button
                    type="submit"
                    disabled={busy}
                    className="h-10 w-full rounded-full bg-[var(--accent)] text-[13px] font-semibold text-[var(--accent-ink)] transition-transform active:scale-[0.98] focus-visible:ring-2 focus-visible:ring-[var(--accent)] focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--bg-surface)] focus-visible:outline-none disabled:opacity-50"
                  >
                    Save details
                  </button>
                </form>
              )}
            </div>
          </div>
        )}
      </ResponsiveSheet>

      {/* Add Item Sheet */}
      <ResponsiveSheet
        open={addOpen}
        onOpenChange={(open) => {
          setAddOpen(open);
          setAddItemError(null);
        }}
        title="Add an item"
        description="A bill, statement, or transfer for this payday."
      >
        <form onSubmit={handleAddItem} className="space-y-4">
          <Field label="Name">
            <input
              required
              value={itemName}
              onChange={(e) => {
                setItemName(e.target.value);
                if (addItemError) setAddItemError(null);
              }}
              placeholder="e.g. Electric bill"
              className="h-11 w-full rounded-[14px] bg-[var(--bg-subtle)] px-3.5 text-[15px] text-[var(--ink)] placeholder:text-[var(--ink-muted)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
            />
          </Field>
          <Field label="Full amount">
            <input
              inputMode="decimal"
              value={itemAmount}
              onChange={(e) => {
                setItemAmount(e.target.value);
                if (addItemError) setAddItemError(null);
              }}
              placeholder="0.00"
              className="tabular h-11 w-full rounded-[14px] bg-[var(--bg-subtle)] px-3.5 text-[15px] text-[var(--ink)] placeholder:text-[var(--ink-muted)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
            />
          </Field>
          <div className="grid grid-cols-2 gap-3">
            <Field label="Minimum (optional)">
              <input
                inputMode="decimal"
                value={itemMin}
                onChange={(e) => {
                  setItemMin(e.target.value);
                  if (addItemError) setAddItemError(null);
                }}
                placeholder="Optional"
                className="tabular h-11 w-full rounded-[14px] bg-[var(--bg-subtle)] px-3.5 text-[15px] text-[var(--ink)] placeholder:text-[var(--ink-muted)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
              />
            </Field>
            <Field label="Due date">
              <input
                type="date"
                value={itemDueDate}
                onChange={(e) => setItemDueDate(e.target.value)}
                className="h-11 w-full rounded-[14px] bg-[var(--bg-subtle)] px-3 text-[13px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
              />
            </Field>
          </div>
          <Field label="Destination">
            <Select
              value={itemDest}
              onChange={(e) => setItemDest(e.target.value)}
              className="rounded-[14px] text-[15px]"
            >
              <option value="">None</option>
              {destinations.map((d) => (
                <option key={d.id} value={d.id}>
                  {d.name}
                </option>
              ))}
            </Select>
          </Field>
          <IconPicker value={itemIcon} onChange={setItemIcon} />
          {addItemError && (
            <p
              role="alert"
              className="text-[13px] font-medium text-[var(--danger)]"
            >
              {addItemError}
            </p>
          )}
          <button
            type="submit"
            disabled={busy}
            className="flex h-12 w-full items-center justify-center gap-2 rounded-full bg-[var(--ink)] px-5 text-[14px] font-semibold text-[var(--bg-canvas)] transition-transform active:scale-[0.98] focus-visible:ring-2 focus-visible:ring-[var(--accent)] focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--bg-surface)] focus-visible:outline-none disabled:opacity-50"
          >
            <span>Save item</span>
            <ArrowRight className="h-4 w-4" strokeWidth={2.2} />
          </button>
        </form>
      </ResponsiveSheet>

      {spendingOn && draft && detail?.payday.id === draft.paydayId && (
        <ResponsiveSheet
          open
          onOpenChange={open => { if (!open && !savingBudget) setDraft(null); }}
          title="Set budget"
          description={`${masked(freeAfterPlanned)} left after bills`}
        >
          <form onSubmit={saveSpendingPlan} className="space-y-4">
            <Field label="Spending budget">
              <ScalingMoneyInput required currency={currency} value={draft.amount}
                onChange={amount => setDraft({ ...draft, amount })} />
            </Field>
            {validAllocation ? (
              <div className="flex items-center justify-between rounded-2xl bg-[var(--pastel-mint)] px-4 py-3 text-sm text-[var(--pastel-mint-ink)]">
                <span>Buffer</span>
                <strong>{masked(freeAfterPlanned - allocation)}</strong>
              </div>
            ) : <p className="text-sm text-[var(--danger)]">Enter a positive amount up to {masked(freeAfterPlanned)}.</p>}
            <div className="grid grid-cols-2 gap-3">
              {(["startDate", "endDate"] as const).map(key => (
                <Field key={key} label={key === "startDate" ? "Start" : "End"}>
                  <input required type="date" value={draft[key]}
                    min={key === "endDate" ? draft.startDate : undefined}
                    onChange={event => setDraft({ ...draft, [key]: event.target.value })}
                    className="h-11 w-full min-w-0 rounded-xl bg-[var(--bg-subtle)] px-2 text-sm" />
                </Field>
              ))}
            </div>
            {budgetError && <p role="alert" className="text-sm text-[var(--danger)]">{budgetError}</p>}
            <button type="submit" aria-label="Create spending budget" disabled={savingBudget || !validAllocation}
              className="flex h-12 w-full items-center justify-center gap-2 rounded-full bg-[var(--ink)] px-5 text-sm font-semibold text-[var(--bg-canvas)] transition-transform active:scale-[0.98] focus-visible:ring-2 focus-visible:ring-[var(--accent)] focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--bg-surface)] focus-visible:outline-none disabled:opacity-50">
              <span>{savingBudget ? "Saving…" : "Create budget"}</span>
              <ArrowRight className="size-4" />
            </button>
          </form>
        </ResponsiveSheet>
      )}

      {/* Add Money In Sheet */}
      <ResponsiveSheet
        open={moneyInOpen}
        onOpenChange={setMoneyInOpen}
        title="Add money in"
        description={`Salary or extra income for ${detail?.payday.title ?? "this payday"}.`}
      >
        <form onSubmit={handleAddMoney} className="space-y-4">
          <div className="grid grid-cols-2 gap-1.5 rounded-full bg-[var(--bg-subtle)] p-1">
            {(["SALARY", "OTHER"] as const).map((src) => (
              <button
                key={src}
                type="button"
                onClick={() => setMoneySource(src)}
                className={cn(
                  "h-9 rounded-full text-[13px] font-semibold transition-colors",
                  moneySource === src
                    ? "surface-card text-[var(--ink)]"
                    : "text-[var(--ink-muted)]",
                )}
              >
                {src === "SALARY" ? "Salary" : "Other"}
              </button>
            ))}
          </div>
          <Field label="Amount">
            <ScalingMoneyInput
              required
              currency={currency}
              value={moneyAmount}
              error={moneyError}
              shakeKey={moneyShake}
              onChange={(next) => {
                setMoneyAmount(next);
                if (moneyError) setMoneyError(null);
              }}
              placeholder="0.00"
            />
          </Field>
          <Field label="Note (optional)">
            <input
              value={moneyNote}
              onChange={(e) => setMoneyNote(e.target.value)}
              placeholder="e.g. 13th month pay"
              className="h-11 w-full rounded-[14px] bg-[var(--bg-subtle)] px-3.5 text-[15px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
            />
          </Field>
          <button
            type="submit"
            disabled={busy}
            className="flex h-12 w-full items-center justify-center gap-2 rounded-full bg-[var(--ink)] px-5 text-[14px] font-semibold text-[var(--bg-canvas)] transition-transform active:scale-[0.98] focus-visible:ring-2 focus-visible:ring-[var(--accent)] focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--bg-surface)] focus-visible:outline-none disabled:opacity-50"
          >
            <span>Add money in</span>
            <ArrowRight className="h-4 w-4" strokeWidth={2.2} />
          </button>
        </form>
        {(detail?.incomes.length ?? 0) > 0 && (
          <div className="mt-5 space-y-2 border-t border-[var(--line)] pt-4">
            <p className="text-[12px] font-semibold uppercase tracking-wide text-[var(--ink-muted)]">
              Recorded ({detail?.incomes.length})
            </p>
            <div className="divide-y divide-[var(--line)] rounded-[14px] border border-[var(--line)]">
              {detail?.incomes.map((inc) => (
                <div
                  key={inc.id}
                  className="flex items-center justify-between gap-2 px-3 py-2.5"
                >
                  <div className="min-w-0">
                    <p className="truncate text-[13px] font-medium text-[var(--ink)]">
                      {inc.note || (inc.source === "SALARY" ? "Salary" : "Other income")}
                    </p>
                    <p className="text-[11px] text-[var(--ink-muted)]">
                      {formatShortDate(inc.receivedAt)}
                    </p>
                  </div>
                  <div className="flex items-center gap-2">
                    <span className="tabular text-[13px] font-semibold text-[var(--ink)]">
                      {masked(inc.amount)}
                    </span>
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() => void deleteIncome(inc.id)}
                      aria-label={`Remove ${inc.note || inc.source}`}
                      className="flex h-7 w-7 items-center justify-center rounded-full text-[var(--ink-muted)] hover:bg-[var(--danger-soft)] hover:text-[var(--danger)]"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>
              ))}
            </div>
          </div>
        )}
      </ResponsiveSheet>

      {/* Optional Bill Payment Sheet (shown when Spending is enabled) */}
      <ResponsiveSheet
        open={payDraft !== null}
        onOpenChange={(open) => {
          if (!open && !savingPay) setPayDraft(null);
        }}
        title={payDraft ? `Mark ${payDraft.item.name} paid` : "Mark bill paid"}
        description={
          payDraft
            ? `Allocated ${formatMoney(effectiveItemAmount(payDraft.item), currency)}`
            : undefined
        }
      >
        {payDraft && (() => {
          const planned = effectiveItemAmount(payDraft.item);
          const actual = cents(payDraft.amount);
          const diff = actual !== null && planned > 0 ? actual - planned : null;
          return (
            <form onSubmit={(e) => void confirmBillPayment(e)} className="space-y-4">
              <Field label="Actual payment">
                <input
                  inputMode="decimal"
                  autoFocus
                  value={payDraft.amount}
                  onChange={(e) =>
                    setPayDraft({ ...payDraft, amount: e.target.value, error: "" })
                  }
                  placeholder="0.00"
                  className="tabular h-12 w-full rounded-[14px] bg-[var(--bg-canvas)] px-4 text-[16px] font-semibold text-[var(--ink)] outline-none ring-1 ring-[var(--border)] focus:ring-2 focus:ring-[var(--accent)]"
                />
              </Field>
              {diff !== null && diff !== 0 && (
                <p className="text-[13px] text-[var(--ink-muted)]">
                  {diff < 0
                    ? `${formatMoney(-diff, currency)} less than planned`
                    : `${formatMoney(diff, currency)} more than planned`}
                </p>
              )}
              {destinations.length > 0 && (
                <Field label="Paid from">
                  <select
                    value={payDraft.destinationId}
                    onChange={(e) =>
                      setPayDraft({ ...payDraft, destinationId: e.target.value })
                    }
                    className="h-12 w-full rounded-[14px] bg-[var(--bg-canvas)] px-3 text-[14px] text-[var(--ink)] outline-none ring-1 ring-[var(--border)] focus:ring-2 focus:ring-[var(--accent)]"
                  >
                    <option value="">None</option>
                    {destinations.map((d) => (
                      <option key={d.id} value={d.id.toString()}>
                        {d.name}
                      </option>
                    ))}
                  </select>
                </Field>
              )}
              <label className="flex cursor-pointer items-start gap-3 rounded-[14px] bg-[var(--bg-canvas)] px-4 py-3 text-[13px] text-[var(--ink)]">
                <input
                  type="checkbox"
                  checked={payDraft.recordTransaction}
                  onChange={(e) =>
                    setPayDraft({ ...payDraft, recordTransaction: e.target.checked })
                  }
                  className="mt-0.5 h-4 w-4 accent-[var(--accent)]"
                />
                <span>
                  <span className="font-medium">Record payment in transactions</span>
                  <span className="block text-[12px] text-[var(--ink-muted)]">
                    Tracked outside your daily spending budget.
                  </span>
                </span>
              </label>
              {payDraft.error && (
                <p className="text-[13px] text-[var(--danger)]">{payDraft.error}</p>
              )}
              <button
                type="submit"
                disabled={savingPay}
                className="flex h-12 w-full items-center justify-center gap-2 rounded-full bg-[var(--ink)] px-5 text-[14px] font-semibold text-[var(--bg-canvas)] transition-transform active:scale-[0.98] focus-visible:ring-2 focus-visible:ring-[var(--accent)] focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--bg-surface)] focus-visible:outline-none disabled:opacity-50"
              >
                <span>{savingPay ? "Saving..." : "Confirm payment"}</span>
                <Check className="h-4 w-4" strokeWidth={2.5} />
              </button>
            </form>
          );
        })()}
      </ResponsiveSheet>

      {/* Finish Payday Confirmation Sheet */}
      <ResponsiveSheet
        open={finishOpen}
        onOpenChange={(open) => {
          setFinishOpen(open);
          if (!open) setFinishStep("confirm");
        }}
        title={
          openItems.length > 0
            ? finishStep === "confirm"
              ? `You still have ${openItems.length} to allocate`
              : "What to do with remaining items?"
            : "Finish this payday?"
        }
        description={detail?.payday.title}
      >
        {openItems.length > 0 && finishStep === "confirm" ? (
          <div className="space-y-4">
            <div className="grid grid-cols-2 gap-3">
              <div className="rounded-[16px] bg-[var(--pastel-mint)] px-4 py-3 text-[var(--pastel-mint-ink)]">
                <p className="text-[11px] font-semibold uppercase tracking-wide opacity-70">
                  Money in
                </p>
                <p className="tabular mt-0.5 text-[18px] font-bold">{masked(moneyIn)}</p>
              </div>
              <div className="rounded-[16px] bg-[var(--pastel-sky)] px-4 py-3 text-[var(--pastel-sky-ink)]">
                <p className="text-[11px] font-semibold uppercase tracking-wide opacity-70">
                  Allocated
                </p>
                <p className="tabular mt-0.5 text-[18px] font-bold">{masked(routed)}</p>
              </div>
            </div>
            <p className="text-[13px] text-[var(--ink-muted)]">
              {openItems.length} {openItems.length === 1 ? "item is" : "items are"} still open
              ({doneItems.length} routed, {skippedItems.length} skipped). Are you sure you want to
              finish this payday?
            </p>
            <div className="flex gap-2.5">
              <button
                type="button"
                disabled={busy}
                onClick={() => setFinishOpen(false)}
                className="flex h-12 flex-1 items-center justify-center rounded-full border border-[var(--line)] text-[14px] font-semibold text-[var(--ink-secondary)] transition-colors hover:bg-[var(--bg-subtle)] disabled:opacity-50"
              >
                Cancel
              </button>
              <button
                type="button"
                disabled={busy}
                onClick={() => setFinishStep("resolve")}
                className="flex h-12 flex-1 items-center justify-center gap-2 rounded-full bg-[var(--ink)] px-4 text-[14px] font-semibold text-[var(--bg-canvas)] transition-transform active:scale-[0.98] disabled:opacity-50"
              >
                <span>Continue</span>
                <ArrowRight className="h-4 w-4" strokeWidth={2.2} />
              </button>
            </div>
          </div>
        ) : openItems.length > 0 && finishStep === "resolve" ? (
          <div className="space-y-4">
            <p className="text-[13px] text-[var(--ink-muted)]">
              Choose whether to skip these open items before closing or leave them as they are.
            </p>
            <div className="max-h-56 divide-y divide-[var(--line)] overflow-y-auto rounded-[14px] border border-[var(--line)] bg-[var(--bg-subtle)]/50 px-3.5">
              {openItems.map((item) => (
                <div key={item.id} className="flex items-center justify-between gap-3 py-2.5">
                  <span className="truncate text-[13.5px] font-medium text-[var(--ink)]">
                    {item.name}
                  </span>
                  <span className="tabular shrink-0 text-[13px] font-semibold text-[var(--ink-secondary)]">
                    {masked(item.chosenAmount || item.fullAmount)}
                  </span>
                </div>
              ))}
            </div>
            <div className="space-y-2">
              <button
                type="button"
                disabled={busy}
                onClick={() => void finishPayday(true)}
                className="flex h-12 w-full items-center justify-center gap-2 rounded-full bg-[var(--accent)] px-5 text-[14px] font-semibold text-[var(--accent-ink)] transition-transform active:scale-[0.98] disabled:opacity-50"
              >
                <span>{busy ? "Finishing..." : "Skip remaining & finish"}</span>
                <Check className="h-4 w-4" strokeWidth={2.5} />
              </button>
              <button
                type="button"
                disabled={busy}
                onClick={() => void finishPayday(false)}
                className="flex h-11 w-full items-center justify-center rounded-full border border-[var(--line)] text-[14px] font-semibold text-[var(--ink)] transition-colors hover:bg-[var(--bg-subtle)] disabled:opacity-50"
              >
                Finish without skipping
              </button>
              <button
                type="button"
                disabled={busy}
                onClick={() => setFinishStep("confirm")}
                className="flex h-10 w-full items-center justify-center text-[13px] font-medium text-[var(--ink-muted)] hover:text-[var(--ink)]"
              >
                Back
              </button>
            </div>
          </div>
        ) : (
          <div className="space-y-4">
            <div className="grid grid-cols-2 gap-3">
              <div className="rounded-[16px] bg-[var(--pastel-mint)] px-4 py-3 text-[var(--pastel-mint-ink)]">
                <p className="text-[11px] font-semibold uppercase tracking-wide opacity-70">
                  Money in
                </p>
                <p className="tabular mt-0.5 text-[18px] font-bold">{masked(moneyIn)}</p>
              </div>
              <div className="rounded-[16px] bg-[var(--pastel-sky)] px-4 py-3 text-[var(--pastel-sky-ink)]">
                <p className="text-[11px] font-semibold uppercase tracking-wide opacity-70">
                  Allocated
                </p>
                <p className="tabular mt-0.5 text-[18px] font-bold">{masked(routed)}</p>
              </div>
            </div>
            <p className="text-[13px] text-[var(--ink-muted)]">
              {doneItems.length} routed, {skippedItems.length} skipped. Closing moves this payday to
              History and updates installment progress on your Defaults.
            </p>
            <button
              type="button"
              disabled={busy}
              onClick={() => void finishPayday(false)}
              className="flex h-12 w-full items-center justify-center gap-2 rounded-full bg-[var(--ink)] px-5 text-[14px] font-semibold text-[var(--bg-canvas)] transition-transform active:scale-[0.98] focus-visible:ring-2 focus-visible:ring-[var(--accent)] focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--bg-surface)] focus-visible:outline-none disabled:opacity-50"
            >
              <span>Confirm and finish</span>
              <Check className="h-4 w-4" strokeWidth={2.5} />
            </button>
          </div>
        )}
      </ResponsiveSheet>

      <ResponsiveSheet
        open={cycleSheetOpen}
        onOpenChange={setCycleSheetOpen}
        title={detail?.payday.title ?? "Payday details"}
        description="Update expected amount or a short note."
      >
        <form onSubmit={saveCycleDetails} className="space-y-4">
          <Field label="Expected amount (optional)">
            <input
              inputMode="decimal"
              value={cycleExpected}
              onChange={(e) => setCycleExpected(e.target.value)}
              placeholder="0.00"
              className="tabular h-11 w-full rounded-[14px] bg-[var(--bg-subtle)] px-3.5 text-[15px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
            />
          </Field>
          <Field label="Note (optional)">
            <textarea
              rows={3}
              value={cycleNote}
              onChange={(e) => setCycleNote(e.target.value)}
              placeholder="e.g. Includes 13th month pay"
              className="w-full rounded-[14px] bg-[var(--bg-subtle)] px-3.5 py-2.5 text-[14px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
            />
          </Field>
          <button
            type="submit"
            disabled={busy}
            className="flex h-11 w-full items-center justify-center rounded-full bg-[var(--accent)] text-[14px] font-semibold text-[var(--accent-ink)] transition-transform active:scale-[0.98] focus-visible:ring-2 focus-visible:ring-[var(--accent)] focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--bg-surface)] focus-visible:outline-none disabled:opacity-50"
          >
            Save payday
          </button>
          <div className="border-t border-[var(--line)] pt-3">
            <button
              type="button"
              disabled={busy}
              onClick={() => {
                setCycleSheetOpen(false);
                setFinishStep("confirm");
                setFinishOpen(true);
              }}
              className="flex h-11 w-full items-center justify-center gap-2 rounded-full border border-[var(--line)] text-[14px] font-semibold text-[var(--ink)] transition-colors hover:bg-[var(--bg-subtle)] disabled:opacity-50"
            >
              <CheckCircle2 className="h-4 w-4" strokeWidth={2.1} />
              <span>Finish payday</span>
            </button>
          </div>
        </form>
      </ResponsiveSheet>

      <ResponsiveSheet
        open={otherPaydayOpen}
        onOpenChange={setOtherPaydayOpen}
        title="New off-cycle payday"
        description="Track a bonus, 13th month pay, or extra payout."
      >
        <form onSubmit={createOtherPayday} className="space-y-4">
          <Field label="Title">
            <input
              required
              value={otherTitle}
              onChange={(e) => setOtherTitle(e.target.value)}
              placeholder="e.g. Year-end bonus"
              className="h-11 w-full rounded-[14px] bg-[var(--bg-subtle)] px-3.5 text-[15px] text-[var(--ink)] placeholder:text-[var(--ink-muted)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
            />
          </Field>
          <div className="grid grid-cols-2 gap-3">
            <Field label="Pay date">
              <input
                type="date"
                required
                value={otherDate}
                onChange={(e) => setOtherDate(e.target.value)}
                className="h-11 w-full rounded-[14px] bg-[var(--bg-subtle)] px-3 text-[13px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
              />
            </Field>
            <Field label="Expected (optional)">
              <input
                inputMode="decimal"
                value={otherExpected}
                onChange={(e) => setOtherExpected(e.target.value)}
                placeholder="0.00"
                className="tabular h-11 w-full rounded-[14px] bg-[var(--bg-subtle)] px-3.5 text-[14px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
              />
            </Field>
          </div>
          <Field label="Note (optional)">
            <input
              value={otherNote}
              onChange={(e) => setOtherNote(e.target.value)}
              placeholder="Optional note"
              className="h-11 w-full rounded-[14px] bg-[var(--bg-subtle)] px-3.5 text-[14px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
            />
          </Field>
          <button
            type="submit"
            disabled={busy}
            className="flex h-12 w-full items-center justify-center gap-2 rounded-full bg-[var(--ink)] px-5 text-[14px] font-semibold text-[var(--bg-canvas)] transition-transform active:scale-[0.98] focus-visible:ring-2 focus-visible:ring-[var(--accent)] focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--bg-surface)] focus-visible:outline-none disabled:opacity-50"
          >
            <span>Create payday</span>
            <ArrowRight className="h-4 w-4" strokeWidth={2.2} />
          </button>
        </form>
      </ResponsiveSheet>

      {/* Toast */}
      <AnimatePresence>
        {toast && (
          <motion.div
            role="status"
            transition={timing.fade}
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            className="fixed bottom-24 left-1/2 z-50 w-max max-w-[90vw] -translate-x-1/2 rounded-2xl bg-[var(--ink)] px-4 py-2 text-[13px] font-semibold text-[var(--bg-canvas)] shadow-[var(--shadow-popover)] md:bottom-6"
          >
            {toast}
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}

function Field({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <label className="block">
      <span className="mb-1.5 block text-[13px] font-medium text-[var(--ink-secondary)]">
        {label}
      </span>
      {children}
    </label>
  );
}

function itemDetails(item: RouteItem, destination?: string, showDue = true) {
  const choice = item.decision === "MINIMUM" ? "Minimum" : item.decision === "CUSTOM" ? "Custom" : null;
  return [choice, showDue && item.dueDate ? `Due ${formatShortDate(item.dueDate)}` : null, destination]
    .filter(Boolean).join(" · ");
}

function DraggableItemRow({
  item,
  today,
  showGrip,
  brand,
  destName,
  amountLabel,
  onToggle,
  onOpen,
  onDragEnd,
}: {
  item: RouteItem;
  today: string;
  showGrip: boolean;
  brand?: ResolvedBrandIcon;
  destName?: string;
  amountLabel: string;
  onToggle: () => void;
  onOpen: () => void;
  onDragEnd: () => void;
}) {
  const controls = useDragControls();
  const attention = dueAttention(item, today);
  return (
    <Reorder.Item
      value={item}
      dragListener={false}
      dragControls={controls}
      onDragEnd={onDragEnd}
      className="flex items-center gap-2 bg-[var(--bg-surface)] px-3.5 py-3 transition-colors hover:bg-[var(--bg-subtle)]/45 sm:gap-3 sm:px-4 sm:py-3.5"
    >
      {showGrip && (
        <button
          type="button"
          aria-label={`Reorder ${item.name}`}
          onPointerDown={(e) => controls.start(e)}
          className="flex h-8 w-4 shrink-0 cursor-grab touch-none items-center justify-center text-[var(--ink-muted)]/55 hover:text-[var(--ink)] active:cursor-grabbing"
        >
          <GripVertical className="h-4 w-4" strokeWidth={1.9} />
        </button>
      )}
      <button
        type="button"
        onClick={onOpen}
        className="flex min-w-0 flex-1 items-center gap-3 text-left"
      >
        <CategoryIcon name={item.name} iconKey={item.icon} brand={brand} size={40} />
        <div className="min-w-0 flex-1">
          <p className="truncate entry-name text-[var(--ink)]">
            {item.name}
          </p>
          {attention && (
            <span className={cn("mt-0.5 block text-xs font-semibold", attention === "Past due" ? "text-[var(--danger)]" : "text-[var(--warning)]")}>
              {attention}
            </span>
          )}
          <p className="truncate text-xs text-[var(--ink-muted)] empty:hidden">
            {itemDetails(item, destName, !attention)}
          </p>
        </div>
        <span className="entry-amount shrink-0 text-[var(--ink)] lg:w-[96px] lg:text-right">
          {amountLabel}
        </span>
      </button>
      <button
        type="button"
        onClick={onToggle}
        aria-label={`Mark ${item.name} routed`}
        className="group -mr-2 flex h-11 w-11 shrink-0 items-center justify-center rounded-full focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)]"
      >
        <span className="flex h-7 w-7 items-center justify-center rounded-full border-2 border-[var(--line-strong)] bg-transparent transition-colors group-hover:border-[var(--positive-bar)]" />
      </button>
    </Reorder.Item>
  );
}

function ItemRow({
  item,
  brand,
  destName,
  amountLabel,
  onToggle,
  onOpen,
}: {
  item: RouteItem;
  brand?: ResolvedBrandIcon;
  destName?: string;
  amountLabel: string;
  onToggle: () => void;
  onOpen: () => void;
}) {
  return (
    <div
      className="flex items-center gap-2 px-3.5 py-3 transition-colors sm:gap-3 sm:px-4 sm:py-3.5"
    >
      <button
        type="button"
        onClick={onOpen}
        className="flex min-w-0 flex-1 items-center gap-3 text-left"
      >
        <CategoryIcon name={item.name} iconKey={item.icon} brand={brand} size={40} />
        <div className="min-w-0 flex-1">
          <p
            className={cn(
              "truncate entry-name text-[var(--ink)]",
              item.isDone && "text-[var(--ink-muted)] line-through",
            )}
          >
            {item.name}
          </p>
          <p className="truncate text-xs text-[var(--ink-muted)] empty:hidden">
            {itemDetails(item, destName)}
          </p>
        </div>
        <span
          className={cn(
            "entry-amount shrink-0 lg:w-[96px] lg:text-right",
            item.isDone ? "text-[var(--positive)]" : "text-[var(--ink)]",
          )}
        >
          {amountLabel}
        </span>
      </button>

      <button
        type="button"
        onClick={onToggle}
        aria-label={item.isDone ? `Unmark ${item.name}` : `Mark ${item.name} routed`}
        className="group -mr-2 flex h-11 w-11 shrink-0 items-center justify-center rounded-full focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)]"
      >
        <span
          className={cn(
            "flex h-7 w-7 items-center justify-center rounded-full border-2 transition-colors",
            item.isDone
              ? "border-[var(--positive-bar)] bg-[var(--positive-bar)] text-white"
              : "border-[var(--line-strong)] bg-transparent group-hover:border-[var(--positive-bar)]",
          )}
        >
          {item.isDone && <Check className="h-3.5 w-3.5" strokeWidth={3} />}
        </span>
      </button>
    </div>
  );
}
