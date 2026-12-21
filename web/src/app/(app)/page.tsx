"use client";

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
  Trash2,
} from "lucide-react";
import { AnimatePresence, Reorder, motion, useDragControls } from "motion/react";
import Link from "next/link";
import { type FormEvent, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { BrandLogo } from "@/components/brand-logo";
import { BrandMark } from "@/components/brand-mark";
import { CategoryIcon } from "@/components/category-icon";
import { IconPicker } from "@/components/icon-picker";
import { Select } from "@/components/ui-select";
import { ResponsiveSheet } from "@/components/responsive-sheet";
import { api, formatCentsInput, formatMoney, formatShortDate } from "@/lib/api";
import { fireConfetti } from "@/lib/confetti";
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
  const [itemName, setItemName] = useState("");
  const [itemAmount, setItemAmount] = useState("");
  const [itemMin, setItemMin] = useState("");
  const [itemDueDate, setItemDueDate] = useState("");
  const [itemDest, setItemDest] = useState<string>("");
  const [itemIcon, setItemIcon] = useState("");
  const [moneyAmount, setMoneyAmount] = useState("");
  const [moneyNote, setMoneyNote] = useState("");
  const [moneySource, setMoneySource] = useState<"SALARY" | "OTHER">("SALARY");
  const [busy, setBusy] = useState(false);
  const [toast, setToast] = useState<string | null>(null);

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

  useLiveSync(() => {
    void loadAll(selectedId);
  });

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey || e.altKey) return;
      const target = e.target as HTMLElement | null;
      if (
        target?.closest("input, select, textarea, [contenteditable='true']") ||
        document.querySelector("[role='dialog'], [data-vaul-drawer]")
      ) {
        return;
      }
      const key = e.key.toLowerCase();
      if (key === "n") {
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
  }, [loadAll, selectedId, showToast]);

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
    const onQuickAdd = () => setAddOpen(true);
    window.addEventListener("kinsena:quick-add", onQuickAdd);
    return () => window.removeEventListener("kinsena:quick-add", onQuickAdd);
  }, []);

  async function selectPayday(id: number) {
    setSelectedId(id);
    const d = await api.get<PaydayDetail>(`/api/v1/paydays/${id}`);
    setDetail(d);
  }

  async function toggleDone(item: RouteItem) {
    await api.post(`/api/v1/items/${item.id}/toggle-done`);
    await loadAll(selectedId);
    showToast(item.isDone ? `Unmarked ${item.name}` : `Routed ${item.name}`);
  }

  function openItemSheet(item: RouteItem, amountSeed?: number) {
    setEditingItem(item);
    setCustomAmount(formatCentsInput(amountSeed ?? (item.chosenAmount || item.fullAmount)));
    setSkipExpanded(false);
    setSkipReason(item.decisionReason ?? "");
    setEditDetailsOpen(false);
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
    } finally {
      setBusy(false);
    }
  }

  async function handleAddMoney(e: FormEvent) {
    e.preventDefault();
    if (!selectedId) return;
    setBusy(true);
    try {
      await api.post(`/api/v1/paydays/${selectedId}/incomes`, {
        amount: moneyAmount.trim(),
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

  async function finishPayday() {
    if (!selectedId || !detail) return;
    setBusy(true);
    try {
      await api.post(`/api/v1/paydays/${selectedId}/finish`);
      setFinishOpen(false);
      fireConfetti();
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
  const routed = doneItems.reduce((sum, i) => sum + (i.chosenAmount || i.fullAmount), 0);
  const planned = items
    .filter((i) => i.decision !== "SKIPPED")
    .reduce((sum, i) => sum + i.fullAmount, 0);
  const remainingToRoute = openItems.reduce(
    (sum, i) => sum + (i.decision !== "PENDING" && i.chosenAmount > 0 ? i.chosenAmount : i.fullAmount),
    0,
  );
  const leftToRoute = moneyIn - routed;
  const freeAfterPlanned = moneyIn - planned;
  const totalCount = openItems.length + doneItems.length;
  const progressPct = totalCount === 0 ? 0 : Math.round((doneItems.length / totalCount) * 100);

  const masked = (value: number) => (hideMoney ? "••••••" : formatMoney(value, currency));
  const splitMoney = (value: number) => {
    if (hideMoney) return { symbol: "", whole: "••••••", cents: "" };
    const full = formatMoney(value, currency);
    const match = full.match(/^([^\d-]+)?(-?[\d,]+)(\.\d+)?$/);
    if (!match) return { symbol: "", whole: full, cents: "" };
    return { symbol: match[1] ?? "", whole: match[2] ?? full, cents: match[3] ?? "" };
  };
  const balanceParts = splitMoney(leftToRoute);

  if (loading) {
    return (
      <div className="space-y-4">
        <div className="h-9 w-44 animate-pulse rounded-full bg-[var(--bg-subtle)]" />
        <div className="h-44 animate-pulse rounded-[24px] bg-[var(--pastel-mint)]/50" />
        <div className="grid grid-cols-2 gap-3">
          <div className="h-32 animate-pulse rounded-[24px] bg-[var(--pastel-sky)]/50" />
          <div className="h-32 animate-pulse rounded-[24px] bg-[var(--pastel-peach)]/50" />
        </div>
      </div>
    );
  }

  return (
    <div className="space-y-5">
      {/* Top header row matching mintday */}
      <div className="flex items-center justify-between gap-2">
        <div className="flex items-center gap-2.5 md:hidden">
          <BrandLogo size={32} />
          <span className="font-display text-[19px] font-bold tracking-tight text-[var(--ink)]">
            kinsena
          </span>
        </div>

        <div className="hidden min-w-0 items-center gap-1 overflow-x-auto rounded-full bg-[var(--bg-subtle)] p-1 md:flex">
          {paydays.map((p) => {
            const active = p.id === selectedId;
            return (
              <button
                key={p.id}
                type="button"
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
                    transition={{ type: "spring", stiffness: 460, damping: 36 }}
                  />
                )}
                <span className="relative z-10">{p.title.replace(/\s+payday$/i, "")}</span>
              </button>
            );
          })}
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => setMoneyInOpen(true)}
            className="hidden h-9 items-center gap-1.5 rounded-full bg-[var(--bg-surface)] px-3.5 text-[13px] font-medium text-[var(--ink)] shadow-[var(--shadow-card)] sm:flex"
          >
            <Plus className="h-3.5 w-3.5" strokeWidth={2.2} />
            Money in
          </button>
          <button
            type="button"
            onClick={() => setAddOpen(true)}
            className="hidden h-9 items-center gap-1.5 rounded-full bg-[var(--brand-mint)] px-4 text-[13px] font-semibold text-[var(--brand-accent-ink)] shadow-xs transition-transform hover:brightness-95 active:scale-95 sm:flex"
          >
            <Plus className="h-3.5 w-3.5" strokeWidth={2.5} />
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
          {/* SIGNATURE DEEP FOREST HERO MATCHING 15/30 ICON */}
          <section className="hero-forest overflow-hidden p-5 sm:p-6">
            <div className="flex items-start justify-between gap-3">
              <div className="min-w-0 flex-1">
                <div className="flex items-center justify-between gap-2">
                  <div className="flex items-center gap-1.5">
                    <span className="text-[11px] font-semibold uppercase tracking-[0.08em] text-[var(--hero-muted)]">
                      Left to route
                    </span>
                    <button
                      type="button"
                      onClick={() => setHideMoney((h) => !h)}
                      aria-label={hideMoney ? "Show amounts" : "Hide amounts"}
                      className="rounded-full p-1 text-[var(--hero-muted)] transition-colors hover:text-[var(--hero-ink)]"
                    >
                      {hideMoney ? (
                        <Eye className="h-3.5 w-3.5" strokeWidth={2} />
                      ) : (
                        <EyeOff className="h-3.5 w-3.5" strokeWidth={2} />
                      )}
                    </button>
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
                    className="flex shrink-0 items-center gap-1 rounded-full bg-white/10 px-2.5 py-1 text-[11px] font-semibold text-[var(--hero-ink)]/90 ring-1 ring-[var(--hero-line)] transition-opacity hover:opacity-80"
                  >
                    <span>Arrives {formatShortDate(detail.payday.payDate)}</span>
                    <Pencil className="h-2.5 w-2.5 opacity-70" />
                  </button>
                </div>

                <p className="font-display tabular mt-2 flex items-baseline leading-none font-bold tracking-[-0.035em] text-[var(--hero-ink)]">
                  {balanceParts.symbol && (
                    <span className="mr-1 text-[24px] font-semibold text-[var(--brand-mint)] sm:text-[30px]">
                      {balanceParts.symbol}
                    </span>
                  )}
                  <span className="text-[44px] sm:text-[52px]">{balanceParts.whole}</span>
                  {balanceParts.cents && (
                    <span className="text-[22px] font-semibold opacity-45 sm:text-[26px]">
                      {balanceParts.cents}
                    </span>
                  )}
                </p>

                {detail.payday.note && (
                  <p className="mt-2 truncate text-[12px] font-medium text-[var(--hero-muted)]">
                    {detail.payday.note}
                  </p>
                )}

                <div className="mt-3.5 flex items-center gap-2 md:hidden">
                  <div className="inline-flex items-center gap-1 rounded-full bg-white/10 p-0.5 ring-1 ring-[var(--hero-line)]">
                    {paydays.map((p) => {
                      const active = p.id === selectedId;
                      return (
                        <button
                          key={p.id}
                          type="button"
                          onClick={() => void selectPayday(p.id)}
                          className={cn(
                            "rounded-full px-3 py-1 text-[12px] font-semibold transition-colors",
                            active
                              ? "bg-[var(--brand-mint)] text-[var(--brand-accent-ink)]"
                              : "opacity-75 hover:opacity-100",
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
                      className="flex h-6 w-6 items-center justify-center rounded-full opacity-75 transition-opacity hover:opacity-100"
                    >
                      <Plus className="h-3.5 w-3.5" strokeWidth={2.4} />
                    </button>
                  </div>
                </div>
              </div>
            </div>

            {/* Compact 3-metric strip with tactile Money in action */}
            <div className="mt-5 grid grid-cols-3 gap-2.5 border-t border-[var(--hero-line)] pt-4">
              <button
                type="button"
                onClick={() => setMoneyInOpen(true)}
                className="group -m-1.5 rounded-[14px] bg-white/8 p-2 text-left ring-1 ring-[var(--hero-line)] transition-colors hover:bg-white/14"
              >
                <span className="flex items-center gap-1 text-[10.5px] font-semibold uppercase tracking-[0.06em] text-[var(--brand-mint)]">
                  Money in
                  <Plus className="h-3 w-3" strokeWidth={2.6} />
                </span>
                <p className="tabular mt-0.5 truncate text-[14px] font-bold text-[var(--hero-ink)] sm:text-[16px]">
                  {masked(moneyIn)}
                </p>
              </button>

              <div className="min-w-0 py-0.5 pl-1">
                <p className="text-[10.5px] font-semibold uppercase tracking-[0.06em] text-[var(--hero-muted)]">
                  Routed
                </p>
                <p className="tabular mt-0.5 truncate text-[14px] font-bold text-[var(--hero-ink)] sm:text-[16px]">
                  {masked(routed)}
                </p>
              </div>

              <div className="min-w-0 py-0.5">
                <p className="text-[10.5px] font-semibold uppercase tracking-[0.06em] text-[var(--hero-muted)]">
                  Planned
                </p>
                <p className="tabular mt-0.5 truncate text-[14px] font-bold text-[var(--hero-ink)] sm:text-[16px]">
                  {masked(planned)}
                </p>
              </div>
            </div>

            {/* Luminous mint progress bar */}
            <div className="mt-4 space-y-1.5">
              <div className="h-2 overflow-hidden rounded-full bg-white/12">
                <motion.div
                  className="h-full rounded-full bg-[var(--brand-mint)]"
                  initial={false}
                  animate={{ width: `${progressPct}%` }}
                  transition={{ type: "spring", stiffness: 260, damping: 28 }}
                />
              </div>
              <div className="flex items-center justify-between gap-2 text-[11.5px] font-medium">
                <span className="tabular text-[var(--hero-muted)]">
                  {doneItems.length} of {totalCount} routed · {progressPct}%
                </span>
                <span
                  className={cn(
                    "tabular font-semibold",
                    freeAfterPlanned >= 0 ? "text-[var(--brand-mint)]" : "text-[#fca5a5]",
                  )}
                >
                  {freeAfterPlanned >= 0
                    ? `${masked(freeAfterPlanned)} free`
                    : `${masked(Math.abs(freeAfterPlanned))} short`}
                </span>
              </div>
            </div>
          </section>

          {/* Checklist inside crisp surface card */}
          <section className="space-y-2.5 pt-1">
            <div className="flex items-center justify-between gap-2 px-1">
              <h2 className="text-[18px] font-bold tracking-tight text-[var(--ink)]">
                To route{" "}
                <span className="tabular ml-1 text-[13px] font-semibold text-[var(--ink-muted)]">
                  {openItems.length}
                </span>
              </h2>
              {openItems.length > 0 && (
                <span className="tabular rounded-full bg-[var(--pastel-mint)] px-3 py-1 text-[12px] font-bold text-[var(--pastel-mint-ink)]">
                  {masked(remainingToRoute)} left
                </span>
              )}
              {openItems.length === 0 && doneItems.length > 0 && (
                <button
                  type="button"
                  onClick={() => setFinishOpen(true)}
                  disabled={busy}
                  className="flex items-center gap-1.5 rounded-full bg-[var(--positive-soft)] px-3 py-1 text-[13px] font-semibold text-[var(--positive)]"
                >
                  <CheckCircle2 className="h-4 w-4" />
                  Finish payday
                </button>
              )}
            </div>

            {openItems.length === 0 ? (
              <div className="surface-card py-10 text-center text-[14px] text-[var(--ink-muted)]">
                Everything is routed for this payday.
              </div>
            ) : (
              <Reorder.Group
                axis="y"
                values={openItems}
                onReorder={handleReorder}
                className="surface-card divide-y divide-[var(--line)] overflow-hidden"
              >
                {openItems.map((item) => {
                  const dName = item.destinationId ? destMap.get(item.destinationId) : undefined;
                  const brand =
                    brandIcons[item.name.trim()] ?? (dName ? brandIcons[dName.trim()] : undefined);
                  return (
                    <DraggableItemRow
                      key={item.id}
                      item={item}
                      showGrip={openItems.length > 1}
                      brand={brand}
                      destName={dName}
                      amountLabel={masked(item.chosenAmount || item.fullAmount)}
                      onToggle={() => void toggleDone(item)}
                      onOpen={() => openItemSheet(item)}
                      onDragEnd={() => {
                        if (latestOrderRef.current.length > 1) {
                          void commitReorder(latestOrderRef.current);
                        }
                      }}
                    />
                  );
                })}
              </Reorder.Group>
            )}
          </section>

          {doneItems.length > 0 && (
            <section className="space-y-2 pt-1">
              <h2 className="px-1 text-[15px] font-bold tracking-tight text-[var(--ink)]">
                Routed{" "}
                <span className="tabular ml-1 text-[13px] font-medium text-[var(--ink-muted)]">
                  {doneItems.length}
                </span>
              </h2>
              <div className="surface-card divide-y divide-[var(--line)] overflow-hidden opacity-85">
                {doneItems.map((item) => {
                  const dName = item.destinationId ? destMap.get(item.destinationId) : undefined;
                  const brand =
                    brandIcons[item.name.trim()] ?? (dName ? brandIcons[dName.trim()] : undefined);
                  return (
                    <ItemRow
                      key={item.id}
                      item={item}
                      brand={brand}
                      destName={dName}
                      amountLabel={masked(item.chosenAmount || item.fullAmount)}
                      onToggle={() => void toggleDone(item)}
                      onOpen={() => openItemSheet(item)}
                    />
                  );
                })}
              </div>
            </section>
          )}

          {skippedItems.length > 0 && (
            <section className="space-y-1.5 pt-2">
              <h2 className="text-[15px] font-semibold text-[var(--ink-muted)]">
                Skipped{" "}
                <span className="tabular ml-1 font-normal">{skippedItems.length}</span>
              </h2>
              <div className="divide-y divide-[var(--line)] opacity-60">
                {skippedItems.map((item) => (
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
              className="flex h-11 w-full items-center justify-center gap-1.5 rounded-full bg-[var(--danger-soft)] text-[13px] font-semibold text-[var(--danger)]"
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
              className="flex h-12 w-full items-center justify-between rounded-full bg-[var(--ink)] pr-2 pl-5 text-[14px] font-semibold text-[var(--bg-canvas)]"
            >
              <span>Route full ({masked(editingItem.fullAmount)})</span>
              <span className="flex h-8 w-8 items-center justify-center rounded-full bg-[var(--pastel-mint)] text-[#11221b]">
                <ArrowRight className="h-4 w-4" strokeWidth={2.2} />
              </span>
            </button>

            <div className="grid grid-cols-2 gap-2">
              {editingItem.minimumAmount !== null && (
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => void decide(editingItem, "MINIMUM")}
                  className="h-11 rounded-full bg-[var(--bg-subtle)] text-[13px] font-semibold text-[var(--ink)] hover:bg-[var(--bg-hover)]"
                >
                  Min ({masked(editingItem.minimumAmount)})
                </button>
              )}
              <button
                type="button"
                disabled={busy}
                onClick={() => setSkipExpanded((v) => !v)}
                className={cn(
                  "h-11 rounded-full bg-[var(--bg-subtle)] text-[13px] font-semibold text-[var(--ink)] hover:bg-[var(--bg-hover)]",
                  editingItem.minimumAmount === null && "col-span-2",
                )}
              >
                Skip this payday
              </button>
            </div>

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
              <label className="block text-[13px] font-medium text-[var(--ink-secondary)]">
                Custom amount
              </label>
              <div className="flex gap-2">
                <input
                  inputMode="decimal"
                  value={customAmount}
                  onChange={(e) => setCustomAmount(e.target.value)}
                  className="tabular h-11 flex-1 rounded-[14px] bg-[var(--bg-subtle)] px-3.5 text-[15px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
                />
                <button
                  type="submit"
                  disabled={busy}
                  className="h-11 rounded-full bg-[var(--pastel-mint)] px-5 text-[13px] font-semibold text-[#11221b]"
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
                      onChange={(e) => setEditName(e.target.value)}
                      className="h-10 w-full rounded-[10px] bg-[var(--bg-subtle)] px-3 text-[14px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
                    />
                  </Field>
                  <div className="grid grid-cols-2 gap-2.5">
                    <Field label="Full amount">
                      <input
                        inputMode="decimal"
                        value={editAmount}
                        onChange={(e) => setEditAmount(e.target.value)}
                        className="tabular h-10 w-full rounded-[10px] bg-[var(--bg-subtle)] px-3 text-[14px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
                      />
                    </Field>
                    <Field label="Minimum">
                      <input
                        inputMode="decimal"
                        value={editMin}
                        onChange={(e) => setEditMin(e.target.value)}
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
                  <button
                    type="submit"
                    disabled={busy}
                    className="h-10 w-full rounded-full bg-[var(--accent)] text-[13px] font-semibold text-[var(--accent-ink)]"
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
        onOpenChange={setAddOpen}
        title="Add an item"
        description="A bill, statement, or transfer for this payday."
      >
        <form onSubmit={handleAddItem} className="space-y-4">
          <Field label="Name">
            <input
              required
              value={itemName}
              onChange={(e) => setItemName(e.target.value)}
              placeholder="e.g. Electric bill"
              className="h-11 w-full rounded-[14px] bg-[var(--bg-subtle)] px-3.5 text-[15px] text-[var(--ink)] placeholder:text-[var(--ink-muted)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
            />
          </Field>
          <Field label="Full amount">
            <input
              inputMode="decimal"
              value={itemAmount}
              onChange={(e) => setItemAmount(e.target.value)}
              placeholder="0.00"
              className="tabular h-11 w-full rounded-[14px] bg-[var(--bg-subtle)] px-3.5 text-[15px] text-[var(--ink)] placeholder:text-[var(--ink-muted)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
            />
          </Field>
          <div className="grid grid-cols-2 gap-3">
            <Field label="Minimum (optional)">
              <input
                inputMode="decimal"
                value={itemMin}
                onChange={(e) => setItemMin(e.target.value)}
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
          <button
            type="submit"
            disabled={busy}
            className="flex h-12 w-full items-center justify-between rounded-full bg-[var(--ink)] pr-2 pl-5 text-[14px] font-semibold text-[var(--bg-canvas)]"
          >
            <span>Save item</span>
            <span className="flex h-8 w-8 items-center justify-center rounded-full bg-[var(--pastel-mint)] text-[#11221b]">
              <ArrowRight className="h-4 w-4" strokeWidth={2.2} />
            </span>
          </button>
        </form>
      </ResponsiveSheet>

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
            <input
              required
              inputMode="decimal"
              value={moneyAmount}
              onChange={(e) => setMoneyAmount(e.target.value)}
              placeholder="0.00"
              className="tabular h-11 w-full rounded-[14px] bg-[var(--bg-subtle)] px-3.5 text-[15px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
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
            className="flex h-12 w-full items-center justify-between rounded-full bg-[var(--ink)] pr-2 pl-5 text-[14px] font-semibold text-[var(--bg-canvas)]"
          >
            <span>Add money in</span>
            <span className="flex h-8 w-8 items-center justify-center rounded-full bg-[var(--pastel-mint)] text-[#11221b]">
              <ArrowRight className="h-4 w-4" strokeWidth={2.2} />
            </span>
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

      {/* Finish Payday Confirmation Sheet */}
      <ResponsiveSheet
        open={finishOpen}
        onOpenChange={setFinishOpen}
        title="Finish this payday?"
        description={detail?.payday.title}
      >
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
                Routed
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
            onClick={() => void finishPayday()}
            className="flex h-12 w-full items-center justify-between rounded-full bg-[var(--ink)] pr-2 pl-5 text-[14px] font-semibold text-[var(--bg-canvas)] disabled:opacity-50"
          >
            <span>Confirm and finish</span>
            <span className="flex h-8 w-8 items-center justify-center rounded-full bg-[var(--pastel-mint)] text-[#11221b]">
              <Check className="h-4 w-4" strokeWidth={2.5} />
            </span>
          </button>
        </div>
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
            className="flex h-11 w-full items-center justify-center rounded-full bg-[var(--accent)] text-[14px] font-semibold text-[var(--accent-ink)] disabled:opacity-50"
          >
            Save payday
          </button>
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
            className="flex h-12 w-full items-center justify-between rounded-full bg-[var(--ink)] pr-2 pl-5 text-[14px] font-semibold text-[var(--bg-canvas)] disabled:opacity-50"
          >
            <span>Create payday</span>
            <span className="flex h-8 w-8 items-center justify-center rounded-full bg-[var(--pastel-mint)] text-[#11221b]">
              <ArrowRight className="h-4 w-4" strokeWidth={2.2} />
            </span>
          </button>
        </form>
      </ResponsiveSheet>

      {/* Toast */}
      <AnimatePresence>
        {toast && (
          <motion.div
            initial={{ opacity: 0, y: 12, scale: 0.96 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: 10, scale: 0.96 }}
            className="fixed bottom-24 left-1/2 z-50 -translate-x-1/2 whitespace-nowrap rounded-full bg-[var(--ink)] px-4 py-2 text-[13px] font-semibold text-[var(--bg-canvas)] shadow-[var(--shadow-popover)] md:bottom-6"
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

function DraggableItemRow({
  item,
  showGrip,
  brand,
  destName,
  amountLabel,
  onToggle,
  onOpen,
  onDragEnd,
}: {
  item: RouteItem;
  showGrip: boolean;
  brand?: ResolvedBrandIcon;
  destName?: string;
  amountLabel: string;
  onToggle: () => void;
  onOpen: () => void;
  onDragEnd: () => void;
}) {
  const controls = useDragControls();
  return (
    <Reorder.Item
      value={item}
      dragListener={false}
      dragControls={controls}
      onDragEnd={onDragEnd}
      className="flex items-center gap-1.5 bg-[var(--bg-surface)] px-3 py-3.5 transition-colors hover:bg-[var(--bg-subtle)]/45 sm:gap-2 sm:px-4"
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
        {brand && !(item.icon && !item.icon.startsWith("brand:")) ? (
          <BrandMark brand={brand} size={40} />
        ) : (
          <CategoryIcon name={item.name} iconKey={item.icon} className="h-10 w-10 rounded-[13px]" />
        )}
        <div className="min-w-0 flex-1">
          <p className="truncate text-[15px] font-semibold text-[var(--ink)]">
            {item.name}
          </p>
          <p className="truncate text-[12px] text-[var(--ink-muted)]">
            {[destName, item.dueDate ? `Due ${formatShortDate(item.dueDate)}` : null]
              .filter(Boolean)
              .join(" · ") || "Tap to route"}
          </p>
        </div>
        <span className="tabular shrink-0 text-[15.5px] font-bold tracking-tight text-[var(--ink)]">
          {amountLabel}
        </span>
      </button>
      <button
        type="button"
        onClick={onToggle}
        aria-label={`Mark ${item.name} routed`}
        className="flex h-7 w-7 shrink-0 items-center justify-center rounded-full border-2 border-[var(--line-strong)] bg-transparent transition-all hover:border-[var(--positive-bar)] active:scale-90"
      />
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
    <motion.div
      layout
      initial={{ opacity: 0, y: 6 }}
      animate={{ opacity: 1, y: 0 }}
      exit={{ opacity: 0, y: -6 }}
      transition={{ duration: 0.18 }}
      className="flex items-center gap-3 px-4 py-3.5 transition-colors"
    >
      <button
        type="button"
        onClick={onOpen}
        className="flex min-w-0 flex-1 items-center gap-3 text-left"
      >
        {brand && !(item.icon && !item.icon.startsWith("brand:")) ? (
          <BrandMark brand={brand} size={40} />
        ) : (
          <CategoryIcon name={item.name} iconKey={item.icon} className="h-10 w-10 rounded-[13px]" />
        )}
        <div className="min-w-0 flex-1">
          <p
            className={cn(
              "truncate text-[15px] font-semibold text-[var(--ink)]",
              item.isDone && "line-through opacity-55",
            )}
          >
            {item.name}
          </p>
          <p className="truncate text-[12px] text-[var(--ink-muted)]">
            {[destName, item.dueDate ? `Due ${formatShortDate(item.dueDate)}` : null]
              .filter(Boolean)
              .join(" · ") || "Tap to route"}
          </p>
        </div>
        <span
          className={cn(
            "tabular shrink-0 text-[15px] font-bold",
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
        className={cn(
          "flex h-7 w-7 shrink-0 items-center justify-center rounded-full border-2 transition-all active:scale-90",
          item.isDone
            ? "border-[var(--positive-bar)] bg-[var(--positive-bar)] text-white"
            : "border-[var(--line-strong)] bg-transparent hover:border-[var(--positive-bar)]",
        )}
      >
        {item.isDone && <Check className="h-3.5 w-3.5" strokeWidth={3} />}
      </button>
    </motion.div>
  );
}
