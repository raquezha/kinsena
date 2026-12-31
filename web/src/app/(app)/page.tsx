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
import { budgetEnd, cents, MEASUREMENT_UNITS } from "@/lib/spending";
import { type FormEvent, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { BrandLogo } from "@/components/brand-logo";
import { CategoryIcon } from "@/components/category-icon";
import { EmptyRoutedArt } from "@/components/empty-routed-art";
import { IconPicker } from "@/components/icon-picker";
import { Select } from "@/components/ui-select";
import { ResponsiveSheet } from "@/components/responsive-sheet";
import { ScalingMoneyInput } from "@/components/scaling-money-input";
import { api, ApiError, effectiveItemAmount, formatCentsInput, formatMoney, formatShortDate } from "@/lib/api";
import { canStartItemToggle, createPaydayLoadGate, findNewMatchingIncomes, findNewMatchingItems, needsItemAmount, sameOpenItemIds, summarizeChecklist } from "@/lib/payday-checklist";
import { shouldDefaultRecordTransaction } from "@/lib/phase1-rules";
import { dueAttention, localDay } from "@/lib/due-attention";
import type {
  Destination,
  Payday,
  PaydayDetail,
  PaydayIncome,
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
    quantity: string;
    unit: string;
    billingPeriodStart: string;
    billingPeriodEnd: string;
    error: string;
  } | null>(null);
  const [linkCandidates, setLinkCandidates] = useState<{
    id: number;
    amount: number;
    merchant: string;
    category: string;
    occurredOn: string;
    budgetId: number | null;
    detachedFromRouteItemId: number | null;
    revision: number;
  }[]>([]);
  const [linkExcludeBudget, setLinkExcludeBudget] = useState(false);
  const [undoDraft, setUndoDraft] = useState<{
    item: RouteItem;
    error: string;
  } | null>(null);
  const [savingPay, setSavingPay] = useState(false);
  const [budgetError, setBudgetError] = useState("");
  const [savingBudget, setSavingBudget] = useState(false);
  const [paydays, setPaydays] = useState<Payday[]>([]);
  const [selectedId, setSelectedId] = useState<number | null>(null);
  const [loadedDetail, setDetail] = useState<PaydayDetail | null>(null);
  const detail = loadedDetail?.payday.id === selectedId ? loadedDetail : null;
  const loadGate = useRef(createPaydayLoadGate());
  const [refreshError, setRefreshError] = useState<string | null>(null);
  const [switching, setSwitching] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const [uncertainAdd, setUncertainAdd] = useState<{
    paydayId: number; priorIds: number[]; name: string;
  } | null>(null);
  const addLock = useRef(false);
  const moneyLock = useRef(false);
  const [uncertainIncome, setUncertainIncome] = useState<{
    paydayId: number; priorIds: number[]; amount: number; source: PaydayIncome["source"]; note: string | null;
  } | null>(null);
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
  const [decisionError, setDecisionError] = useState<string | null>(null);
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

  const loadAll = useCallback(async (preferId?: number | null): Promise<PaydayDetail | null> => {
    const gate = loadGate.current;
    if (preferId !== undefined) gate.select(preferId);
    const ticket = gate.begin();
    setRefreshing(true);
    let accepted = false;
    try {
      const [openList, settings, dests] = await Promise.all([
        api.post<Payday[]>("/api/v1/paydays/ensure-upcoming"),
        api.get<Settings>("/api/v1/settings"),
        api.get<Destination[]>("/api/v1/destinations"),
      ]);
      if (!gate.isCurrent(ticket)) return null;
      setPaydays(openList);
      setCurrency(settings.currency);
      setDestinations(dests);
      const desiredId = gate.selected();
      const nextId = desiredId !== null && openList.some(p => p.id === desiredId)
        ? desiredId : (openList[0]?.id ?? null);
      if (desiredId !== null && desiredId !== nextId) {
        setEditingItem(null);
        setPayDraft(null);
        setDraft(null);
        setFinishOpen(false);
        setCycleSheetOpen(false);
        setAddOpen(false);
        setMoneyInOpen(false);
      }
      gate.select(nextId);
      setSelectedId(nextId);
      if (nextId === null) {
        setDetail(null);
        setRefreshError(null);
        accepted = true;
        return null;
      }
      const d = await api.get<PaydayDetail>(`/api/v1/paydays/${nextId}`);
      if (!gate.isCurrent(ticket)) return null;
      if (!gate.matches(d.payday.id)) throw new Error("Mismatched payday");
      accepted = true;
      setDetail(d);
      setRefreshError(null);
      return d;
    } catch {
      if (gate.isCurrent(ticket)) setRefreshError("Couldn't refresh this payday. Retry before making changes.");
      return null;
    } finally {
      if (gate.isCurrent(ticket)) {
        gate.finish(ticket, accepted);
        setRefreshing(false);
        setLoading(false);
        setSwitching(false);
      }
    }
  }, []);

  const canWrite = detail !== null && !detail.payday.isClosed && !switching && !refreshing && !refreshError;
  function writeTarget(item?: RouteItem | null) {
    const id = loadGate.current.selected();
    if (!canWrite || !loadGate.current.canWrite(id) || detail?.payday.id !== id) return false;
    if (!item) return true;
    if (item.paydayId !== id || !detail.items.some(current => current.id === item.id && current.revision === item.revision)) {
      setEditingItem(null);
      setPayDraft(null);
      showToast(`${item.name} changed. Review the checklist before trying again.`);
      return false;
    }
    return true;
  }

  useEffect(() => {
    const timer = window.setTimeout(() => void loadAll(), 0);
    return () => window.clearTimeout(timer);
  }, [loadAll]);

  useLiveSync(
    () => {
      void loadAll();
    },
    useCallback((status: "online" | "offline") => setSyncOffline(status === "offline"), []),
  );

  const openMoneySheet = useCallback(() => {
    if (!canWrite || !detail) return;
    if (uncertainIncome) {
      setMoneyInOpen(true);
      return;
    }
    const hasSalary = detail.incomes.some(i => i.source === "SALARY");
    setMoneySource(hasSalary ? "OTHER" : "SALARY");
    setMoneyAmount(hasSalary ? "" : formatCentsInput(detail.payday.expectedAmount));
    setMoneyNote("");
    setMoneyError(null);
    setMoneyInOpen(true);
  }, [canWrite, detail, uncertainIncome]);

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
        if (canWrite) setAddOpen(true);
      } else if (key === "m") {
        e.preventDefault();
        if (canWrite) openMoneySheet();
      } else if (key === "r") {
        e.preventDefault();
        void loadAll().then(d => { if (d) showToast("Refreshed"); });
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [loadAll, showToast, searchQuery, canWrite, openMoneySheet]);

  const latestOrderRef = useRef<{paydayId: number; ids: number[]} | null>(null);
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
    if (loading || !canWrite) return;
    const url = new URL(window.location.href);
    if (url.searchParams.get("add") !== "1") return;
    const frame = window.requestAnimationFrame(() => {
      url.searchParams.delete("add");
      window.history.replaceState(null, "", url);
      setAddOpen(true);
    });
    return () => window.cancelAnimationFrame(frame);
  }, [loading, canWrite]);

  useEffect(() => {
    const onQuickAdd = () => { if (canWrite) setAddOpen(true); };
    window.addEventListener("kinsena:quick-add", onQuickAdd);
    return () => window.removeEventListener("kinsena:quick-add", onQuickAdd);
  }, [canWrite]);

  async function selectPayday(id: number) {
    if (busy || savingPay || savingBudget || addLock.current || moneyLock.current || uncertainAdd || uncertainIncome || pendingConfirmations.current.size) return;
    const gate = loadGate.current;
    const ticket = gate.begin();
    gate.select(id);
    setSelectedId(id);
    setSwitching(true);
    setRefreshError(null);
    setEditingItem(null);
    setPayDraft(null);
    setDraft(null);
    setFinishOpen(false);
    setCycleSheetOpen(false);
    setAddOpen(false);
    setMoneyInOpen(false);
    latestOrderRef.current = null;
    let accepted = false;
    try {
      const d = await api.get<PaydayDetail>(`/api/v1/paydays/${id}`);
      if (!gate.isCurrent(ticket)) return;
      if (!gate.matches(d.payday.id)) throw new Error("Mismatched payday");
      accepted = true;
      setDetail(d);
    } catch {
      if (gate.isCurrent(ticket)) setRefreshError("Couldn't load this payday. Try again.");
    } finally {
      if (gate.isCurrent(ticket)) {
        gate.finish(ticket, accepted);
        setRefreshing(false);
        setSwitching(false);
        setLoading(false);
      }
    }
  }

  const pendingConfirmations = useRef(new Set<number>());
  const [pendingToggleIds, setPendingToggleIds] = useState<ReadonlySet<number>>(() => new Set());
  const toggleMessages = useRef<string[]>([]);

  async function toggleDone(item: RouteItem) {
    if (!writeTarget(item) || savingPay || addLock.current) return;
    if (item.decision === "SKIPPED") return;
    if (item.isDone && item.linkedTransactionId != null) {
      if (busy) return;
      setUndoDraft({ item, error: "" });
      return;
    }
    const pending = pendingConfirmations.current;
    // Block other busy operations (reorder, finish, edit) while allowing distinct rapid item toggles.
    if (busy && pending.size === 0) return;
    if (!canStartItemToggle(pending, item.id)) return;
    pending.add(item.id);
    setPendingToggleIds(new Set(pending));
    setBusy(true);
    let message: string;
    try {
      try {
        await api.put(`/api/v1/items/${item.id}/done`, {
          isDone: !item.isDone,
          expectedRevision: item.revision,
        });
        message = item.isDone ? `Unmarked ${item.name}` : `Checked off ${item.name}`;
      } catch (error) {
        message = error instanceof ApiError && error.status === 409
          ? `${item.name} changed. Review its current status.`
          : `Couldn't confirm ${item.name}. Check its status before retrying.`;
      }
      toggleMessages.current.push(message);
    } finally {
      pending.delete(item.id);
      if (pending.size === 0) {
        const msgs = toggleMessages.current.splice(0);
        try {
          // Refresh once after the last in-flight toggle settles so earlier reads cannot overwrite newer clicks.
          const refreshed = await loadAll();
          const summary = msgs.length === 1 ? msgs[0] : `${msgs.length} items updated`;
          showToast(refreshed ? summary : `${summary.replace(/\.$/, "")}. Refresh before retrying.`);
        } catch {
          showToast("Couldn't refresh. Check the checklist before retrying.");
        } finally {
          setPendingToggleIds(new Set());
          setBusy(false);
        }
      } else {
        setPendingToggleIds(new Set(pending));
      }
    }
  }

  async function confirmUndoLinkedExpense(removeTransaction: boolean) {
    if (!undoDraft || savingPay || !writeTarget(undoDraft.item)) return;
    setSavingPay(true);
    setUndoDraft({ ...undoDraft, error: "" });
    try {
      await api.post(`/api/v1/items/${undoDraft.item.id}/undo-pay`, {
        expectedRevision: undoDraft.item.revision,
        removeTransaction,
      });
      const name = undoDraft.item.name;
      setUndoDraft(null);
      await loadAll();
      showToast(
        removeTransaction
          ? `Unchecked ${name} and removed linked expense`
          : `Unchecked ${name} and kept expense`,
      );
    } catch (error) {
      if (error instanceof ApiError && error.status === 409) {
        setUndoDraft(null);
        await loadAll();
        showToast(`${undoDraft.item.name} changed. Review its current status.`);
      } else {
        setUndoDraft({
          ...undoDraft,
          error: error instanceof Error ? error.message : "Could not update item.",
        });
      }
    } finally {
      setSavingPay(false);
    }
  }

  function openPayDraftForItem(item: RouteItem, forceRecord?: boolean) {
    const planned = effectiveItemAmount(item);
    setLinkExcludeBudget(false);
    setLinkCandidates([]);
    setPayDraft({
      item,
      amount: formatCentsInput(planned > 0 ? planned : item.fullAmount),
      destinationId: item.destinationId?.toString() ?? "",
      recordTransaction: forceRecord ?? shouldDefaultRecordTransaction(item, destinations),
      quantity: "",
      unit: "",
      billingPeriodStart: "",
      billingPeriodEnd: "",
      error: "",
    });
    if (spendingOn) {
      void api
        .get<{
          id: number;
          type: string;
          amount: number;
          merchant: string;
          category: string;
          occurredOn: string;
          budgetId: number | null;
          routeItemId: number | null;
          detachedFromRouteItemId?: number | null;
          revision: number;
        }[]>("/api/v1/transactions")
        .then((rows) => {
          const candidates = rows
            .filter((r) => r.type === "EXPENSE" && r.routeItemId == null)
            .map((r) => ({
              id: r.id,
              amount: r.amount,
              merchant: r.merchant,
              category: r.category,
              occurredOn: r.occurredOn,
              budgetId: r.budgetId ?? null,
              detachedFromRouteItemId: r.detachedFromRouteItemId ?? null,
              revision: r.revision,
            }))
            .sort((a, b) => {
              const aKept = a.detachedFromRouteItemId === item.id ? 0 : 1;
              const bKept = b.detachedFromRouteItemId === item.id ? 0 : 1;
              if (aKept !== bKept) return aKept - bKept;
              return b.occurredOn.localeCompare(a.occurredOn) || b.id - a.id;
            })
            .slice(0, 6);
          setLinkCandidates(candidates);
        })
        .catch(() => setLinkCandidates([]));
    }
    setEditingItem(null);
  }

  async function confirmBillPayment(event: FormEvent) {
    event.preventDefault();
    if (!payDraft || savingPay || !writeTarget(payDraft.item)) return;
    const actualAmount = cents(payDraft.amount);
    if (payDraft.recordTransaction && !actualAmount) {
      setPayDraft({ ...payDraft, error: "Enter an amount greater than zero." });
      return;
    }
    setSavingPay(true);
    try {
      if (payDraft.recordTransaction) {
        await api.post(`/api/v1/items/${payDraft.item.id}/pay`, {
          actualAmount,
          expectedRevision: payDraft.item.revision,
          recordTransaction: true,
          txType: "EXPENSE",
          destinationId: payDraft.destinationId ? Number(payDraft.destinationId) : null,
          quantity: payDraft.quantity.trim() || undefined,
          unit: payDraft.unit.trim() || undefined,
          billingPeriodStart: payDraft.billingPeriodStart.trim() || undefined,
          billingPeriodEnd: payDraft.billingPeriodEnd.trim() || undefined,
          occurredOn: today,
        });
      } else {
        await api.put(`/api/v1/items/${payDraft.item.id}/done`, {
          isDone: true,
          expectedRevision: payDraft.item.revision,
        });
      }
      const paidName = payDraft.item.name;
      setPayDraft(null);
      await loadAll();
      showToast(payDraft.recordTransaction ? `Recorded payment for ${paidName}` : `Checked off ${paidName}`);
    } catch (error) {
      if (error instanceof ApiError && error.status === 409) {
        setPayDraft(null);
        await loadAll();
        showToast(`${payDraft.item.name} changed. Review its current status.`);
      } else if (!(error instanceof ApiError) || error.status >= 500) {
        setPayDraft(null);
        await loadAll();
        showToast("Couldn't confirm the payment. Review the checklist and transactions before retrying.");
      } else {
        setPayDraft({ ...payDraft, error: error.message });
      }
    } finally {
      setSavingPay(false);
    }
  }

  function openItemSheet(item: RouteItem, amountSeed?: number) {
    if (!writeTarget(item)) return;
    setEditingItem(item);
    setCustomAmount(formatCentsInput(amountSeed ?? effectiveItemAmount(item)));
    setSkipExpanded(false);
    setSkipReason(item.decisionReason ?? "");
    setDecisionError(null);
    setEditDetailsOpen(false);
    setEditItemError(null);
    setEditName(item.name);
    setEditAmount(item.fullAmountExpr ?? (needsItemAmount(item) ? "" : formatCentsInput(item.fullAmount)));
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
    if (!writeTarget(item) || busy) return;
    if (item.isDone && decision === "SKIPPED") {
      setDecisionError("Unmark this item before skipping it.");
      return;
    }
    setDecisionError(null);
    setBusy(true);
    try {
      await api.post(`/api/v1/items/${item.id}/decide`, {
        decision,
        ...(decision === "CUSTOM" ? { customAmount: amount } : {}),
        ...(decision === "SKIPPED" && reason?.trim() ? { reason: reason.trim() } : {}),
      });
      await loadAll();
      setEditingItem(null);
      showToast(`Updated ${item.name}`);
    } catch (error) {
      setDecisionError(error instanceof ApiError ? error.message : "Couldn't confirm the choice. Review the checklist before trying again.");
      await loadAll();
    } finally {
      setBusy(false);
    }
  }

  async function saveItemDetails(e: FormEvent) {
    e.preventDefault();
    if (!editingItem || !writeTarget(editingItem) || busy) return;
    setEditItemError(null);
    setBusy(true);
    try {
      await api.patch(`/api/v1/items/${editingItem.id}`, {
        name: editName.trim(),
        fullAmount: editAmount.trim(),
        minimumAmount: editMin.trim(),
        destinationId: editDest ? Number(editDest) : null,
        dueDate: editDueDate.trim(),
        icon: editIcon.trim(),
      });
      await loadAll();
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
    if (!selectedId || !writeTarget() || busy) return;
    setBusy(true);
    try {
      await api.del(`/api/v1/paydays/${selectedId}/incomes/${incomeId}`);
      await loadAll();
      showToast("Removed money in entry");
    } finally {
      setBusy(false);
    }
  }

  async function deleteItem(item: RouteItem) {
    if (!writeTarget(item) || busy) return;
    setBusy(true);
    try {
      await api.del(`/api/v1/items/${item.id}`);
      await loadAll();
      setEditingItem(null);
      showToast(`Removed ${item.name}`);
    } finally {
      setBusy(false);
    }
  }

  function clearAddDraft() {
    setItemName("");
    setItemAmount("");
    setItemMin("");
    setItemDueDate("");
    setItemDest("");
    setItemIcon("");
    setAddOpen(false);
    setAddItemError(null);
  }

  async function reconcileAdd(attempt: NonNullable<typeof uncertainAdd>) {
    let refreshed: PaydayDetail;
    try {
      refreshed = await api.get<PaydayDetail>(`/api/v1/paydays/${attempt.paydayId}`);
      if (refreshed.payday.id !== attempt.paydayId) throw new Error("Mismatched payday");
      await loadAll();
    } catch {
      setAddItemError("Save outcome unknown. Refresh this payday before trying again.");
      return;
    }
    setUncertainAdd(null);
    if (findNewMatchingItems(refreshed.items, attempt.priorIds, attempt.name).length) {
      clearAddDraft();
      showToast(`A new item named ${attempt.name} is in the checklist. Review before adding again.`);
    } else {
      setAddItemError(refreshed.payday.isClosed
        ? "No new matching item was found in the finished payday. Review your draft and selected payday before saving again."
        : "No new matching item was found. Review your draft before saving again.");
    }
  }

  async function handleAddItem(e: FormEvent) {
    e.preventDefault();
    if (!selectedId || !detail || !writeTarget() || busy || addLock.current || uncertainAdd) return;
    const attempt = { paydayId: selectedId, priorIds: detail.items.map(i => i.id), name: itemName.trim() };
    setAddItemError(null);
    setBusy(true);
    addLock.current = true;
    try {
      const created = await api.post<RouteItem>(`/api/v1/paydays/${selectedId}/items`, {
        name: attempt.name,
        fullAmount: itemAmount.trim() || undefined,
        minimumAmount: itemMin.trim() || undefined,
        destinationId: itemDest ? Number(itemDest) : null,
        dueDate: itemDueDate.trim() || undefined,
        icon: itemIcon.trim() || undefined,
      });
      // Invalidate reads that started before this confirmed write.
      loadGate.current.begin();
      setDetail(prev => {
        if (!prev || prev.payday.id !== attempt.paydayId || prev.items.some(i => i.id === created.id)) return prev;
        return { ...prev, items: [...prev.items, created] };
      });
      clearAddDraft();
      const refreshed = await loadAll();
      const count = refreshed?.payday.id === attempt.paydayId
        ? summarizeChecklist(refreshed.items).totalCount : null;
      showToast(count === null
        ? `Added ${created.name}. Refresh to sync your checklist.`
        : `Added ${created.name} · ${count} planned ${count === 1 ? "item" : "items"}`);
    } catch (err) {
      if (err instanceof ApiError && err.status >= 400 && err.status < 500) {
        setAddItemError(err.message);
      } else {
        setUncertainAdd(attempt);
        await reconcileAdd(attempt);
      }
    } finally {
      addLock.current = false;
      setBusy(false);
    }
  }

  async function reconcileIncome(attempt: NonNullable<typeof uncertainIncome>) {
    try {
      const refreshed = await api.get<PaydayDetail>(`/api/v1/paydays/${attempt.paydayId}`);
      if (refreshed.payday.id !== attempt.paydayId) throw new Error("Mismatched payday");
      await loadAll();
      setUncertainIncome(null);
      if (findNewMatchingIncomes(refreshed.incomes, attempt.priorIds, attempt).length > 0) {
        setMoneyAmount("");
        setMoneyNote("");
        setMoneyError(null);
        setMoneyInOpen(false);
        showToast("A matching new income entry is recorded. Review before adding another.");
      } else {
        setMoneyError("No new matching income was found. Review your draft and selected payday before saving again.");
      }
    } catch {
      setMoneyError("Save outcome unknown. Refresh recorded income before trying again.");
    }
  }

  async function handleAddMoney(e: FormEvent) {
    e.preventDefault();
    if (!selectedId || !detail || !writeTarget() || busy || moneyLock.current || uncertainIncome) return;
    const cleaned = moneyAmount.replace(/,/g, "").trim();
    const amount = cents(cleaned);
    if (!amount) {
      setMoneyError("Enter an amount greater than zero, with up to two decimal places.");
      setMoneyShake((k) => k + 1);
      return;
    }
    if (moneySource === "OTHER" && !moneyNote.trim()) {
      setMoneyError("Enter a note for other income.");
      return;
    }
    const attempt = {
      paydayId: selectedId, priorIds: detail.incomes.map(i => i.id),
      amount, source: moneySource, note: moneyNote.trim() || null,
    };
    setMoneyError(null);
    setBusy(true);
    moneyLock.current = true;
    try {
      const saved = await api.post<PaydayDetail>(`/api/v1/paydays/${selectedId}/incomes`, {
        amount: cleaned,
        source: attempt.source,
        note: attempt.note ?? undefined,
      });
      if (saved?.payday.id === selectedId && loadGate.current.matches(selectedId)) {
        loadGate.current.begin();
        setDetail(saved);
      }
      setMoneyAmount("");
      setMoneyNote("");
      setMoneyInOpen(false);
      await loadAll();
      showToast("Added money in");
    } catch (error) {
      if (error instanceof ApiError && error.status >= 400 && error.status < 500) {
        setMoneyError(error.message);
      } else {
        setUncertainIncome(attempt);
        await reconcileIncome(attempt);
      }
    } finally {
      moneyLock.current = false;
      setBusy(false);
    }
  }

  async function commitReorder(attempt: NonNullable<typeof latestOrderRef.current>) {
    if (!detail || !writeTarget() || busy || attempt.paydayId !== detail.payday.id
      || attempt.ids.length < 2 || !sameOpenItemIds(detail.items, attempt.ids)) {
      await loadAll();
      return;
    }
    latestOrderRef.current = null;
    setBusy(true);
    try {
      await api.post(`/api/v1/paydays/${attempt.paydayId}/reorder`, { itemIds: attempt.ids });
    } catch {
      showToast("Couldn't confirm the new order. Refreshing the checklist.");
    } finally {
      await loadAll();
      setBusy(false);
    }
  }

  function handleReorder(nextOpen: RouteItem[]) {
    if (!writeTarget() || !detail || busy) return;
    const ids = nextOpen.map(i => i.id);
    if (!sameOpenItemIds(detail.items, ids)) return;
    const paydayId = detail.payday.id;
    latestOrderRef.current = { paydayId, ids };
    setDetail((prev) => {
      if (!prev || prev.payday.id !== paydayId || !sameOpenItemIds(prev.items, ids)) return prev;
      const byId = new Map(prev.items.map(item => [item.id, item]));
      const doneAndSkipped = prev.items.filter((i) => i.isDone || i.decision === "SKIPPED");
      return { ...prev, items: [...ids.map(id => byId.get(id)!), ...doneAndSkipped] };
    });
  }

  async function saveCycleDetails(e: FormEvent) {
    e.preventDefault();
    if (!selectedId || !writeTarget() || busy) return;
    setBusy(true);
    try {
      await api.patch(`/api/v1/paydays/${selectedId}`, {
        expectedAmount: cycleExpected.trim(),
        note: cycleNote.trim(),
      });
      setCycleSheetOpen(false);
      await loadAll();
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
    if (!selectedId || !detail || !writeTarget() || busy) return;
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
  const {
    open: openItems, checked: doneItems, skipped: skippedItems,
    checkedAmount: routed, openAmount: remainingToRoute,
    plannedAmount: planned, totalCount, blankCount,
  } = summarizeChecklist(items);
  const moneyIn = (detail?.incomes ?? []).reduce((sum, inc) => sum + inc.amount, 0);
  const hasMoney = (detail?.incomes.length ?? 0) > 0;
  const freeAfterPlanned = moneyIn - planned;
  const checklistComplete = totalCount > 0 && openItems.length === 0;
  const allSkipped = items.length > 0 && totalCount === 0;

  const allocation = draft ? cents(draft.amount) : null;
  const validAllocation = blankCount === 0 && allocation !== null && allocation > 0 && allocation <= freeAfterPlanned;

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
    if (!spendingOn || !draft || !writeTarget() || draft.paydayId !== detail?.payday.id || !validAllocation || savingBudget) return;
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
                disabled={busy || savingPay || savingBudget || uncertainAdd !== null || uncertainIncome !== null || pendingConfirmations.current.size > 0}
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
            onClick={openMoneySheet}
            disabled={!canWrite || busy}
            className="hidden h-9 shrink-0 items-center gap-1.5 rounded-full bg-[var(--bg-surface)] px-3.5 text-[13px] font-medium whitespace-nowrap text-[var(--ink)] shadow-[var(--shadow-card)] sm:flex"
          >
            <Plus className="h-3.5 w-3.5 shrink-0" strokeWidth={2.2} />
            Money in
          </button>
          <button
            type="button"
            onClick={() => setAddOpen(true)}
            disabled={!canWrite || busy}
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
            onClick={() => void loadAll()}
            aria-label="Refresh"
            className="flex h-9 w-9 shrink-0 items-center justify-center rounded-full bg-[var(--bg-surface)] text-[var(--ink-secondary)] shadow-[var(--shadow-card)] transition-transform hover:text-[var(--ink)] active:scale-95"
          >
            <RefreshCw className="h-4 w-4" strokeWidth={1.9} />
          </button>
        </div>
      </div>

      {paydays.length > 0 && (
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
                    disabled={busy || savingPay || savingBudget || uncertainAdd !== null || uncertainIncome !== null || pendingConfirmations.current.size > 0}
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

        </>
      )}
      {refreshError && (
        <div role="status" className="surface-card flex items-center justify-between gap-3 px-4 py-3 text-sm">
          <span>{refreshError}</span>
          <button type="button" onClick={() => void loadAll()} className="shrink-0 font-semibold text-[var(--ink)]">Retry</button>
        </div>
      )}
      {switching && !detail && (
        <div role="status" className="surface-card p-5 text-sm text-[var(--ink-muted)]">Loading payday…</div>
      )}
      {detail && (
        <>
          {/* Payday plan and checklist progress */}
          <section className={summaryClass} aria-label="Payday summary">
            <div className="flex items-start justify-between gap-3">
              <div className="flex min-w-0 items-center gap-1">
                <span className={summaryLabelClass}>
                  {checklistComplete ? "Checklist complete" : allSkipped ? "All items skipped" :
                    hasMoney && blankCount === 0 && freeAfterPlanned >= 0 ? "Left after bills" :
                    blankCount > 0 ? "Known planned bills" : "Planned bills"}
                </span>
                <button type="button" onClick={() => setHideMoney(h => !h)}
                  aria-label={hideMoney ? "Show amounts" : "Hide amounts"}
                  className="-my-2 inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-full text-[var(--ink-muted)] hover:text-[var(--ink)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)]">
                  {hideMoney ? <Eye className="size-3.5" strokeWidth={2} /> : <EyeOff className="size-3.5" strokeWidth={2} />}
                </button>
              </div>
              <button type="button" disabled={!canWrite || busy}
                onClick={() => {
                  setCycleNote(detail.payday.note ?? "");
                  setCycleExpected(formatCentsInput(detail.payday.expectedAmount));
                  setCycleSheetOpen(true);
                }}
                aria-label="Edit payday details" title="Edit payday note or expected amount"
                className="-mr-2 -mt-2 flex min-h-9 shrink-0 items-center gap-1 rounded-full px-2.5 py-1.5 text-right text-xs font-semibold text-[var(--ink-muted)] hover:bg-[var(--bg-subtle)] hover:text-[var(--ink)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)]">
                {formatShortDate(detail.payday.scheduledDate)} payday <Pencil className="size-3 opacity-70" />
              </button>
            </div>
            {detail.payday.scheduledDate !== detail.payday.payDate && (
              <p className="mt-1 text-right text-xs text-[var(--ink-muted)]">Pay date {formatShortDate(detail.payday.payDate)}</p>
            )}
            {checklistComplete ? (
              <p className="font-display mt-1 text-[30px] leading-tight font-bold tracking-tight text-[var(--ink)] sm:text-[36px]">
                All {totalCount} {totalCount === 1 ? "item" : "items"} checked off
              </p>
            ) : allSkipped ? (
              <p className="font-display mt-1 text-[30px] leading-tight font-bold tracking-tight text-[var(--ink)]">Nothing to check off</p>
            ) : summaryAmount(masked(hasMoney && blankCount === 0 && freeAfterPlanned >= 0 ? freeAfterPlanned : planned))}
            <p className="tabular mt-1.5 text-[13px] leading-relaxed text-[var(--ink-muted)]">
              {!hasMoney ? <>{checklistComplete ? `${masked(planned)} planned. ` : ""}No money in recorded yet.</> : (
                freeAfterPlanned < 0
                  ? <>{checklistComplete ? `${masked(planned)} planned. ` : ""}{masked(-freeAfterPlanned)} above the {masked(moneyIn)} recorded for this payday.</>
                  : <>{masked(moneyIn)} recorded · {masked(planned)} {blankCount ? "known planned" : "planned"}{(checklistComplete || allSkipped) && blankCount === 0 ? ` · ${masked(freeAfterPlanned)} left` : ""}</>
              )}
            </p>
            {!detail.incomes.some(i => i.source === "SALARY") && detail.payday.expectedAmount !== null && (
              <p className="mt-1 text-xs text-[var(--ink-muted)]">Expected {masked(detail.payday.expectedAmount)}</p>
            )}
            {blankCount > 0 && (
              <p className="mt-1 text-xs text-[var(--ink-muted)]">{blankCount} {blankCount === 1 ? "item still needs" : "items still need"} an amount.</p>
            )}

            {totalCount > 0 && (
              <div className="mt-5 space-y-2.5 border-t border-[var(--line)] pt-4">
                <div className="flex flex-wrap justify-between gap-1 text-[13px]">
                  <span className="font-semibold text-[var(--ink)]">{doneItems.length} of {totalCount} checked off</span>
                  <span className="tabular text-[var(--ink-muted)]">{openItems.length} open · {masked(remainingToRoute)}</span>
                </div>
                <div role="progressbar" aria-label="Checklist items checked off" aria-valuemin={0} aria-valuemax={totalCount} aria-valuenow={doneItems.length}
                  className="h-2 w-full overflow-hidden rounded-full bg-[var(--bg-subtle)]">
                  <motion.div initial={false} animate={{ width: `${doneItems.length / totalCount * 100}%` }}
                    transition={timing.progress} className="h-full rounded-full bg-[var(--accent)]" />
                </div>
              </div>
            )}
            {detail.payday.note && <p className="mt-3 truncate text-xs text-[var(--ink-muted)]">{detail.payday.note}</p>}
            <div className="mt-4 flex gap-2 empty:hidden">
              <button type="button" onClick={openMoneySheet} disabled={!canWrite || busy}
                className="flex min-h-11 flex-1 items-center justify-center gap-1 rounded-full bg-[var(--bg-subtle)] text-[13px] font-semibold sm:hidden">
                <Plus className="size-4" /> Money in
              </button>
              {spendingOn && (detail.spendingBudgetId ? (
                <Link href={`/spending/?budget=${detail.spendingBudgetId}`} aria-label="View spending budget"
                  className="flex min-h-11 flex-1 items-center justify-center gap-1 rounded-full bg-[var(--bg-subtle)] text-[13px] font-semibold">
                  Spending <ArrowRight className="size-4" />
                </Link>
              ) : blankCount === 0 && freeAfterPlanned > 0 && !hideMoney && (
                <button type="button" disabled={!canWrite || busy} onClick={() => planSpending(detail.payday)} aria-label="Plan daily spending"
                  className="flex min-h-11 flex-1 items-center justify-center gap-1 rounded-full bg-[var(--pastel-mint)] text-[13px] font-semibold text-[var(--pastel-mint-ink)]">
                  Set budget <ArrowRight className="size-4" />
                </button>
              ))}
            </div>
          </section>

          {syncOffline && (
            <div
              role="status"
              className="rounded-[14px] bg-[var(--warning-soft)] px-4 py-2.5 text-[12.5px] font-medium text-[var(--warning)]"
            >
              Offline, showing last synced data. Refresh after reconnecting.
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
                      Open{" "}
                      <span className="tabular ml-1 text-[13px] font-semibold text-[var(--ink-muted)]">
                        {openItems.length}
                      </span>
                    </h2>

                    <div className="flex items-center gap-2">
                      {(items.length > 0) && (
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

                      {openItems.length === 0 && items.length > 0 && (
                        <button
                          type="button"
                          onClick={() => setFinishOpen(true)}
                          disabled={busy || !canWrite}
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
                    q && (visibleDone.length > 0 || visibleSkipped.length > 0) ? null :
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
                            {allSkipped ? "All items skipped" : checklistComplete
                              ? "Everything is checked off"
                              : "No open items yet"}
                          </p>
                          {items.length === 0 && <p className="mt-1 text-sm text-[var(--ink-muted)]">Add a bill or sync your defaults.</p>}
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
                            disabled={!canWrite || pendingToggleIds.has(item.id) || (busy && pendingToggleIds.size === 0)}
                            brand={brand}
                            destName={dName}
                            amountLabel={!hideMoney && needsItemAmount(item) ? "Amount needed" : masked(effectiveItemAmount(item))}
                            onToggle={() => void toggleDone(item)}
                            onOpen={() => openItemSheet(item)}
                            onDragEnd={() => {
                              if (!q && latestOrderRef.current) {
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
                      Checked off{" "}
                      <span className="tabular ml-1 text-[13px] font-medium text-[var(--ink-muted)]">
                        {doneItems.length}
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
                            disabled={!canWrite || pendingToggleIds.has(item.id) || (busy && pendingToggleIds.size === 0)}
                            brand={brand}
                            destName={dName}
                            amountLabel={!hideMoney && needsItemAmount(item) ? "Amount needed" : masked(effectiveItemAmount(item))}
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
                      <span className="tabular ml-1 font-normal">{skippedItems.length}</span>
                    </h2>
                    <div className="divide-y divide-[var(--line)] opacity-60">
                      {visibleSkipped.map((item) => (
                        <ItemRow
                          key={item.id}
                          item={item}
                          disabled={!canWrite || pendingToggleIds.has(item.id) || (busy && pendingToggleIds.size === 0)}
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
              disabled={busy || !canWrite}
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
              disabled={busy || !canWrite}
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
                <div className="grid grid-cols-2 gap-2 empty:hidden">
                  {showMin && (
                    <button
                      type="button"
                      disabled={busy || !canWrite}
                      onClick={() => void decide(editingItem, "MINIMUM")}
                      className={cn("h-11 rounded-full bg-[var(--bg-subtle)] text-[13px] font-semibold text-[var(--ink)] hover:bg-[var(--bg-hover)]", editingItem.isDone && "col-span-2")}
                    >
                      Min ({masked(editingItem.minimumAmount!)})
                    </button>
                  )}
                  {!editingItem.isDone && <button
                    type="button"
                    disabled={busy || !canWrite}
                    onClick={() => setSkipExpanded((v) => !v)}
                    className={cn(
                      "h-11 rounded-full bg-[var(--bg-subtle)] text-[13px] font-semibold text-[var(--ink)] hover:bg-[var(--bg-hover)]",
                      !showMin && "col-span-2",
                    )}
                  >
                    Skip this payday
                  </button>}
                </div>
              );
            })()}

            {spendingOn && !editingItem.isDone && editingItem.decision !== "SKIPPED" && (
              <button
                type="button"
                disabled={busy || !canWrite}
                onClick={() => openPayDraftForItem(editingItem)}
                className="h-11 w-full rounded-full bg-[var(--bg-subtle)] text-[13px] font-semibold text-[var(--ink)] hover:bg-[var(--bg-hover)] disabled:opacity-50"
              >
                Record payment
              </button>
            )}

            {spendingOn && editingItem.isDone && editingItem.decision !== "SKIPPED" && (
              editingItem.linkedTransactionId != null ? (
                <div className="space-y-2 rounded-[14px] bg-[var(--bg-subtle)]/70 p-3">
                  <p className="text-[12.5px] text-[var(--ink-muted)]">
                    Tracked expense: <span className="font-semibold text-[var(--ink)]">{editingItem.actualPaidAmount != null ? masked(editingItem.actualPaidAmount) : "Recorded"}</span>
                    {editingItem.paidOn ? ` · ${editingItem.paidOn}` : ""}
                  </p>
                  <Link
                    href={`/spending?edit=${editingItem.linkedTransactionId}`}
                    onClick={() => setEditingItem(null)}
                    className="flex h-10 w-full items-center justify-center rounded-full border border-[var(--line)] bg-[var(--bg-surface)] text-[13px] font-semibold text-[var(--ink)] hover:bg-[var(--bg-hover)]"
                  >
                    Edit expense
                  </Link>
                </div>
              ) : (
                <button
                  type="button"
                  disabled={busy || !canWrite}
                  onClick={() => openPayDraftForItem(editingItem, true)}
                  className="h-11 w-full rounded-full bg-[var(--bg-subtle)] text-[13px] font-semibold text-[var(--ink)] hover:bg-[var(--bg-hover)] disabled:opacity-50"
                >
                  Track an expense
                </button>
              )
            )}

            {editingItem.isDone && (
              <p className="text-xs text-[var(--ink-muted)]">Unmark this item before skipping it.</p>
            )}

            {!editingItem.isDone && skipExpanded && (
              <div className="space-y-2 rounded-[14px] border border-[var(--line)] bg-[var(--bg-subtle)]/60 p-3">
                <input
                  value={skipReason}
                  onChange={(e) => setSkipReason(e.target.value)}
                  placeholder="Optional reason (e.g. paid next cycle)"
                  className="h-10 w-full rounded-[10px] bg-[var(--bg-surface)] px-3 text-[13px] text-[var(--ink)] placeholder:text-[var(--ink-muted)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
                />
                <button
                  type="button"
                  disabled={busy || !canWrite}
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
                  disabled={busy || !canWrite}
                  className="h-11 rounded-full bg-[var(--pastel-mint)] px-5 text-[13px] font-semibold text-[var(--pastel-mint-ink)]"
                >
                  Apply
                </button>
              </div>
            </form>

            {decisionError && (
              <p role="alert" className="text-[13px] font-medium text-[var(--danger)]">{decisionError}</p>
            )}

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
                    disabled={busy || !canWrite}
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
          if (busy || addLock.current) return;
          setAddOpen(open);
          if (!uncertainAdd) setAddItemError(null);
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
                if (addItemError && !uncertainAdd) setAddItemError(null);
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
                if (addItemError && !uncertainAdd) setAddItemError(null);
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
                  if (addItemError && !uncertainAdd) setAddItemError(null);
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
          {uncertainAdd && (
            <button type="button" disabled={busy} onClick={async () => {
              setBusy(true);
              addLock.current = true;
              try { await reconcileAdd(uncertainAdd); }
              finally { setBusy(false); addLock.current = false; }
            }} className="h-10 w-full rounded-full bg-[var(--bg-subtle)] text-sm font-semibold">
              Refresh checklist
            </button>
          )}
          <button
            type="submit"
            disabled={busy || !canWrite || uncertainAdd !== null}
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
            ) : <p className="text-sm text-[var(--danger)]">{blankCount > 0 ? "Enter the missing bill amounts before setting a budget." : `Enter a positive amount up to ${masked(freeAfterPlanned)}.`}</p>}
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
            <button type="submit" aria-label="Create spending budget" disabled={savingBudget || !validAllocation || !canWrite}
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
        onOpenChange={open => { if (!moneyLock.current) setMoneyInOpen(open); }}
        title="Add money in"
        description={`Salary or extra income for ${detail?.payday.title ?? "this payday"}.`}
      >
        <form onSubmit={handleAddMoney} className="space-y-4">
          <div className="grid grid-cols-2 gap-1.5 rounded-full bg-[var(--bg-subtle)] p-1">
            {(["SALARY", "OTHER"] as const).map((src) => (
              <button
                key={src}
                type="button"
                disabled={busy || uncertainIncome !== null}
                aria-pressed={moneySource === src}
                onClick={() => {
                  if (src !== moneySource) {
                    setMoneySource(src);
                    setMoneyAmount(src === "SALARY" ? formatCentsInput(detail?.payday.expectedAmount ?? null) : "");
                    setMoneyError(null);
                  }
                }}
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
              error={moneyError?.startsWith("Enter an amount greater than zero") ? moneyError : null}
              shakeKey={moneyShake}
              onChange={(next) => {
                setMoneyAmount(next);
                if (moneyError && !uncertainIncome) setMoneyError(null);
              }}
              placeholder="0.00"
            />
          </Field>
          <Field label={moneySource === "OTHER" ? "Note (required)" : "Note (optional)"}>
            <input
              required={moneySource === "OTHER"}
              value={moneyNote}
              onChange={(e) => { setMoneyNote(e.target.value); if (!uncertainIncome) setMoneyError(null); }}
              placeholder="e.g. 13th month pay"
              className="h-11 w-full rounded-[14px] bg-[var(--bg-subtle)] px-3.5 text-[15px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
            />
          </Field>
          {moneyError && !moneyError.startsWith("Enter an amount greater than zero") && (
            <p role="alert" className="text-[13px] font-medium text-[var(--danger)]">{moneyError}</p>
          )}
          {uncertainIncome && (
            <button type="button" disabled={busy} onClick={async () => {
              if (moneyLock.current) return;
              moneyLock.current = true;
              setBusy(true);
              try { await reconcileIncome(uncertainIncome); }
              finally { moneyLock.current = false; setBusy(false); }
            }} className="h-10 w-full rounded-full bg-[var(--bg-subtle)] text-sm font-semibold">
              Refresh recorded income
            </button>
          )}
          <button
            type="submit"
            disabled={busy || !canWrite || uncertainIncome !== null}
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
                      disabled={busy || !canWrite}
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

      {/* Linked-expense uncheck confirmation (same semantics with Spending on or off) */}
      <ResponsiveSheet
        open={undoDraft !== null}
        onOpenChange={(open) => {
          if (!open && !savingPay) setUndoDraft(null);
        }}
        title={undoDraft ? `Uncheck ${undoDraft.item.name}?` : "Uncheck item"}
        description={
          undoDraft?.item.actualPaidAmount != null
            ? `Linked expense: ${masked(undoDraft.item.actualPaidAmount)}${undoDraft.item.paidOn ? ` on ${undoDraft.item.paidOn}` : ""}`
            : "This item has a linked expense recorded."
        }
      >
        {undoDraft && (
          <div className="space-y-4">
            <p className="text-[13.5px] leading-relaxed text-[var(--ink-muted)]">
              Choose whether to keep the recorded expense or remove it. Keeping it detaches it from this checklist item so you can check the item again without duplicates.
            </p>
            {undoDraft.error && (
              <p className="text-[13px] font-medium text-[var(--danger)]">{undoDraft.error}</p>
            )}
            <div className="space-y-2">
              <button
                type="button"
                disabled={savingPay || !canWrite}
                onClick={() => void confirmUndoLinkedExpense(false)}
                className="flex h-12 w-full items-center justify-center rounded-full bg-[var(--accent)] px-5 text-[14px] font-semibold text-[var(--accent-ink)] transition-transform active:scale-[0.98] disabled:opacity-50"
              >
                {savingPay ? "Updating..." : "Uncheck only (keep expense)"}
              </button>
              <button
                type="button"
                disabled={savingPay || !canWrite}
                onClick={() => void confirmUndoLinkedExpense(true)}
                className="flex h-11 w-full items-center justify-center rounded-full border border-[var(--danger)]/40 text-[14px] font-semibold text-[var(--danger)] transition-colors hover:bg-[var(--danger)]/10 disabled:opacity-50"
              >
                Uncheck and remove expense
              </button>
              <button
                type="button"
                disabled={savingPay}
                onClick={() => setUndoDraft(null)}
                className="flex h-11 w-full items-center justify-center rounded-full border border-[var(--line)] text-[14px] font-semibold text-[var(--ink-secondary)] transition-colors hover:bg-[var(--bg-subtle)] disabled:opacity-50"
              >
                Cancel
              </button>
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
        title={payDraft?.recordTransaction ? `Record payment for ${payDraft.item.name}` : "Check off item"}
        description={
          payDraft
            ? payDraft.item.hasKeptExpense && payDraft.item.keptExpenseAmount != null
              ? `Planned ${masked(effectiveItemAmount(payDraft.item))} · Kept expense exists: ${masked(payDraft.item.keptExpenseAmount)}`
              : `Planned ${masked(effectiveItemAmount(payDraft.item))}`
            : undefined
        }
      >
        {payDraft && (() => {
          const planned = effectiveItemAmount(payDraft.item);
          const actual = cents(payDraft.amount);
          const diff = actual !== null && planned > 0 ? actual - planned : null;
          return (
            <form onSubmit={(e) => void confirmBillPayment(e)} className="space-y-4">
              {payDraft.recordTransaction && <>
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
                    ? `${masked(-diff)} less than planned`
                    : `${masked(diff)} more than planned`}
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
              <details className="group border-t border-[var(--line)] pt-2">
                <summary className="flex cursor-pointer list-none items-center justify-between gap-2 py-2 text-[13px] [&::-webkit-details-marker]:hidden">
                  <span>
                    <span className="block font-semibold text-[var(--ink)]">Additional details</span>
                    <span className="block text-[12px] text-[var(--ink-muted)]">Optional quantity and billing period</span>
                  </span>
                  <ChevronDown className="h-4 w-4 shrink-0 text-[var(--ink-muted)] transition-transform group-open:rotate-180" />
                </summary>
                <div className="space-y-3 pt-2 pb-1">
                  <div className="grid grid-cols-[1fr_7.5rem] gap-2">
                    <Field label="Quantity">
                      <input
                        inputMode="decimal"
                        value={payDraft.quantity}
                        onChange={(e) =>
                          setPayDraft({ ...payDraft, quantity: e.target.value, error: "" })
                        }
                        placeholder="e.g. 185.5"
                        className="h-11 w-full rounded-[12px] bg-[var(--bg-canvas)] px-3 text-[14px] text-[var(--ink)] outline-none ring-1 ring-[var(--border)] focus:ring-2 focus:ring-[var(--accent)]"
                      />
                    </Field>
                    <Field label="Unit">
                      <Select
                        aria-label="Unit"
                        value={payDraft.unit}
                        onChange={(e) =>
                          setPayDraft({ ...payDraft, unit: e.target.value, error: "" })
                        }
                        className="h-11 rounded-[12px] bg-[var(--bg-canvas)] pr-9 pl-3 ring-1 ring-[var(--border)] focus:ring-2 focus:ring-[var(--accent)]"
                      >
                        <option value="">None</option>
                        {MEASUREMENT_UNITS.map((u) => (
                          <option key={u} value={u}>{u}</option>
                        ))}
                      </Select>
                    </Field>
                  </div>
                  <div className="grid grid-cols-2 gap-2">
                    <Field label="Period start">
                      <input
                        type="date"
                        value={payDraft.billingPeriodStart}
                        onChange={(e) =>
                          setPayDraft({ ...payDraft, billingPeriodStart: e.target.value, error: "" })
                        }
                        className="h-11 w-full rounded-[12px] bg-[var(--bg-canvas)] px-3 text-[14px] text-[var(--ink)] outline-none ring-1 ring-[var(--border)] focus:ring-2 focus:ring-[var(--accent)]"
                      />
                    </Field>
                    <Field label="Period end">
                      <input
                        type="date"
                        value={payDraft.billingPeriodEnd}
                        onChange={(e) =>
                          setPayDraft({ ...payDraft, billingPeriodEnd: e.target.value, error: "" })
                        }
                        className="h-11 w-full rounded-[12px] bg-[var(--bg-canvas)] px-3 text-[14px] text-[var(--ink)] outline-none ring-1 ring-[var(--border)] focus:ring-2 focus:ring-[var(--accent)]"
                      />
                    </Field>
                  </div>
                </div>
              </details>
              </>}
              <label className="flex cursor-pointer items-start gap-3 rounded-[14px] bg-[var(--bg-canvas)] px-4 py-3 text-[13px] text-[var(--ink)]">
                <input
                  type="checkbox"
                  checked={payDraft.recordTransaction}
                  onChange={(e) =>
                    setPayDraft({ ...payDraft, recordTransaction: e.target.checked, error: "" })
                  }
                  className="mt-0.5 h-4 w-4 accent-[var(--accent)]"
                />
                <span>
                  <span className="font-medium">Record payment in transactions</span>
                  <span className="block text-[12px] text-[var(--ink-muted)]">
                    {payDraft.recordTransaction ? "Tracked outside your daily spending budget." : "Only the checklist status will be saved."}
                  </span>
                </span>
              </label>
              {payDraft.error && (
                <p className="text-[13px] text-[var(--danger)]">{payDraft.error}</p>
              )}
              <button
                type="submit"
                disabled={savingPay || !canWrite}
                className="flex h-12 w-full items-center justify-center gap-2 rounded-full bg-[var(--ink)] px-5 text-[14px] font-semibold text-[var(--bg-canvas)] transition-transform active:scale-[0.98] focus-visible:ring-2 focus-visible:ring-[var(--accent)] focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--bg-surface)] focus-visible:outline-none disabled:opacity-50"
              >
                <span>{savingPay ? "Saving..." : payDraft.recordTransaction ? "Confirm payment" : "Check off item"}</span>
                <Check className="h-4 w-4" strokeWidth={2.5} />
              </button>
              {linkCandidates.length > 0 && (
                <div className="space-y-2 border-t border-[var(--line)] pt-4">
                  <div className="flex items-center justify-between gap-2">
                    <p className="text-[12.5px] font-semibold text-[var(--ink-secondary)]">
                      Link existing expense
                    </p>
                    <label className="flex cursor-pointer items-center gap-1.5 text-[12px] text-[var(--ink-muted)]">
                      <input
                        type="checkbox"
                        checked={linkExcludeBudget}
                        onChange={(e) => setLinkExcludeBudget(e.target.checked)}
                        className="h-3.5 w-3.5 accent-[var(--accent)]"
                      />
                      Exclude from budget
                    </label>
                  </div>
                  <div className="space-y-1.5">
                    {linkCandidates.map((cand) => (
                      <button
                        key={cand.id}
                        type="button"
                        disabled={savingPay || !canWrite}
                        onClick={() => {
                          if (!payDraft || savingPay || !canWrite) return;
                          setSavingPay(true);
                          const itemId = payDraft.item.id;
                          const linkedName = payDraft.item.name;
                          void api
                            .post(`/api/v1/items/${itemId}/link-transaction`, {
                              transactionId: cand.id,
                              excludeFromBudget: linkExcludeBudget,
                              expectedRevision: payDraft.item.revision,
                              expectedTxRevision: cand.revision,
                            })
                            .then(async () => {
                              setPayDraft(null);
                              setLinkCandidates([]);
                              setLinkExcludeBudget(false);
                              window.dispatchEvent(new Event("kinsena:refresh"));
                              showToast(`Linked existing expense to ${linkedName}`);
                            })
                            .catch((error: unknown) => {
                              setPayDraft((prev) =>
                                prev
                                  ? {
                                      ...prev,
                                      error: error instanceof Error ? error.message : "Could not link expense.",
                                    }
                                  : null,
                              );
                            })
                            .finally(() => setSavingPay(false));
                        }}
                        className="flex w-full items-center justify-between gap-3 rounded-[12px] border border-[var(--line)] bg-[var(--bg-canvas)] px-3 py-2.5 text-left transition-colors hover:bg-[var(--bg-subtle)] disabled:opacity-50"
                      >
                        <span className="min-w-0 flex-1">
                          <span className="block truncate text-[13px] font-medium text-[var(--ink)]">
                            {cand.merchant || cand.category || "Expense"}
                          </span>
                          <span className="block text-[11.5px] text-[var(--ink-muted)]">
                            {[
                              cand.detachedFromRouteItemId === payDraft.item.id ? "Kept from this item" : "Already recorded in Spending",
                              cand.occurredOn,
                              cand.budgetId != null
                                ? (linkExcludeBudget ? "Will exclude from budget" : "Keeps budget")
                                : "Not in budget",
                            ].join(" · ")}
                          </span>
                        </span>
                        <span className="tabular shrink-0 text-[13px] font-semibold text-[var(--ink)]">
                          {masked(cand.amount)}
                        </span>
                      </button>
                    ))}
                  </div>
                </div>
              )}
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
                  Checked off
                </p>
                <p className="tabular mt-0.5 text-[18px] font-bold">{masked(routed)}</p>
              </div>
            </div>
            <p className="text-[13px] text-[var(--ink-muted)]">
              {openItems.length} {openItems.length === 1 ? "item is" : "items are"} still open
              ({doneItems.length} checked off, {skippedItems.length} skipped). Are you sure you want to
              finish this payday?
            </p>
            <div className="flex gap-2.5">
              <button
                type="button"
                disabled={busy || !canWrite}
                onClick={() => setFinishOpen(false)}
                className="flex h-12 flex-1 items-center justify-center rounded-full border border-[var(--line)] text-[14px] font-semibold text-[var(--ink-secondary)] transition-colors hover:bg-[var(--bg-subtle)] disabled:opacity-50"
              >
                Cancel
              </button>
              <button
                type="button"
                disabled={busy || !canWrite}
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
                    {masked(effectiveItemAmount(item))}
                  </span>
                </div>
              ))}
            </div>
            <div className="space-y-2">
              <button
                type="button"
                disabled={busy || !canWrite}
                onClick={() => void finishPayday(true)}
                className="flex h-12 w-full items-center justify-center gap-2 rounded-full bg-[var(--accent)] px-5 text-[14px] font-semibold text-[var(--accent-ink)] transition-transform active:scale-[0.98] disabled:opacity-50"
              >
                <span>{busy ? "Finishing..." : "Skip remaining & finish"}</span>
                <Check className="h-4 w-4" strokeWidth={2.5} />
              </button>
              <button
                type="button"
                disabled={busy || !canWrite}
                onClick={() => void finishPayday(false)}
                className="flex h-11 w-full items-center justify-center rounded-full border border-[var(--line)] text-[14px] font-semibold text-[var(--ink)] transition-colors hover:bg-[var(--bg-subtle)] disabled:opacity-50"
              >
                Finish without skipping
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
                  Checked off
                </p>
                <p className="tabular mt-0.5 text-[18px] font-bold">{masked(routed)}</p>
              </div>
            </div>
            <p className="text-[13px] text-[var(--ink-muted)]">
              {doneItems.length} checked off, {skippedItems.length} skipped. Closing moves this payday to
              History and updates installment progress on your Defaults.
            </p>
            <button
              type="button"
              disabled={busy || !canWrite}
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
            disabled={busy || !canWrite}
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
  disabled,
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
  disabled: boolean;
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
          disabled={disabled}
          aria-label={`Reorder ${item.name}`}
          onPointerDown={(e) => controls.start(e)}
          className="flex h-8 w-4 shrink-0 cursor-grab touch-none items-center justify-center text-[var(--ink-muted)]/55 hover:text-[var(--ink)] active:cursor-grabbing"
        >
          <GripVertical className="h-4 w-4" strokeWidth={1.9} />
        </button>
      )}
      <button
        type="button"
        disabled={disabled}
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
        disabled={disabled}
        onClick={onToggle}
        aria-label={`Check off ${item.name}`}
        aria-pressed={false}
        className="group -mr-2 flex h-11 w-11 shrink-0 items-center justify-center rounded-full focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)] disabled:opacity-50"
      >
        <span className="flex h-7 w-7 items-center justify-center rounded-full border-2 border-[var(--line-strong)] bg-transparent transition-colors group-hover:border-[var(--positive-bar)]" />
      </button>
    </Reorder.Item>
  );
}

function ItemRow({
  item,
  disabled,
  brand,
  destName,
  amountLabel,
  onToggle,
  onOpen,
}: {
  item: RouteItem;
  disabled: boolean;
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
        disabled={disabled}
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

      {item.decision !== "SKIPPED" && <button
        type="button"
        disabled={disabled}
        onClick={onToggle}
        aria-label={item.isDone ? `Unmark ${item.name}` : `Check off ${item.name}`}
        aria-pressed={item.isDone}
        className="group -mr-2 flex h-11 w-11 shrink-0 items-center justify-center rounded-full focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)] disabled:opacity-50"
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
      </button>}
    </div>
  );
}
