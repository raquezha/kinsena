"use client";

import { useMotionTiming } from "@/lib/use-motion-timing";

import {
  Activity,
  CalendarCheck,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Clock,
  MinusCircle,
  Plus,
  PlusCircle,
  RotateCcw,
  SlidersHorizontal,
} from "lucide-react";

function renderActivityIcon(action: string) {
  switch (action) {
    case "toggle_done":
      return <CheckCircle2 className="h-4 w-4" strokeWidth={1.9} />;
    case "finish":
      return <CalendarCheck className="h-4 w-4" strokeWidth={1.9} />;
    case "add_item":
      return <PlusCircle className="h-4 w-4" strokeWidth={1.9} />;
    case "remove_item":
      return <MinusCircle className="h-4 w-4" strokeWidth={1.9} />;
    case "decide":
    case "skip":
      return <SlidersHorizontal className="h-4 w-4" strokeWidth={1.9} />;
    default:
      return <Activity className="h-4 w-4" strokeWidth={1.9} />;
  }
}
import { AnimatePresence, motion } from "motion/react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { TobySprite } from "@/components/toby-sprite";
import { useTobyEnabled } from "@/lib/toby-pref";
import { CategoryIcon } from "@/components/category-icon";
import {
  buildAllocationSegments,
  type PaydayChartPoint,
} from "@/features/history/charts/chart-shared";
import {
  AllocationChart,
  DestinationRankingChart,
  FreeRateChart,
  MonthlyTotalsCard,
  PaydayTrendChart,
} from "@/features/history/charts/core-charts";
import {
  BalanceSnapshotsCard,
  BillVolatilityChart,
  DecisionHabitsCard,
  DivergingVarianceChart,
  ExpectedVarianceCard,
  IncomeHorizonCard,
  IncomeMixCard,
  PayoffTimelineCard,
  PayslipBreakdownCard,
  PunctualityCard,
  SalaryHealthCard,
  ThirteenthMonthCard,
} from "@/features/history/charts/income-cards";
import {
  AccountsVsBillersCard,
  CashFlowForecastCard,
  CutoffCompareCard,
  InstallmentProgressCard,
  RecurringVsOneOffCard,
  UpcomingReliefCard,
} from "@/features/history/charts/planning-cards";
import { is13thNote } from "@/lib/thirteenth";
import { EmptyState } from "@/components/empty-state";
import { Select } from "@/components/ui-select";
import { RightNowHeader, YearInReview } from "@/components/insights-year";
import {
  deriveInsightYears,
  latestPaydays,
  previousInsightYear,
  priorYearPeriod,
  resolveInsightYear,
  scopePaydaysToYear,
  summarizeYear,
  summaryDeltas,
} from "@/lib/insights-year";
import {
  extractHistoryYears,
  filterPaydaysByYear,
  windowPaydays,
} from "@/lib/history-groups";
import { ImportPayslipsSheet } from "@/components/import-payslips-sheet";
import { PayslipBreakdownSheet } from "@/components/payslip-breakdown-sheet";
import { ResponsiveSheet } from "@/components/responsive-sheet";
import { fetchHistoryBootstrap } from "@/features/history/history-data";
import { PaydayCurrencyConfirm } from "@/components/payday-currency-confirm";
import { api, effectiveItemAmount, effectivePaydayReceived, formatCentsInput, formatMoney, formatMoneyOrUnconfirmed, formatShortDate } from "@/lib/api";
import type {
  ActivityEvent,
  Destination,
  HistorySummary,
  Payday,
  PaydayDetail,
  PaydayIncome,
  Settings,
  TemplateItem,
} from "@/lib/types";
import { useBrandIcons } from "@/lib/use-brand-icons";
import { useLiveSync } from "@/lib/use-live-sync";

function formatEventTime(epoch: number): string {
  const ms = epoch > 1e12 ? epoch : epoch * 1000;
  const date = new Date(ms);
  if (Number.isNaN(date.getTime())) return "";
  return date.toLocaleString(undefined, {
    month: "short",
    day: "numeric",
    hour: "numeric",
    minute: "2-digit",
  });
}

function decisionLabel(decision: string): string {
  switch (decision) {
    case "FULL":
      return "Full";
    case "MINIMUM":
      return "Min";
    case "CUSTOM":
      return "Custom";
    case "SKIPPED":
      return "Skipped";
    default:
      return "Pending";
  }
}



export default function HistoryPage() {
  const timing = useMotionTiming();
  const [closed, setClosed] = useState<Payday[]>([]);
  const [closedDetails, setClosedDetails] = useState<Record<number, PaydayDetail>>({});
  const [historySummary, setHistorySummary] = useState<HistorySummary | null>(null);
  const [destinations, setDestinations] = useState<Destination[]>([]);
  const [templates, setTemplates] = useState<TemplateItem[]>([]);
  const [activity, setActivity] = useState<ActivityEvent[]>([]);
  const [activityTotal, setActivityTotal] = useState(0);
  const [activityExpanded, setActivityExpanded] = useState(false);
  const [currency, setCurrency] = useState("PHP");
  const [settings, setSettings] = useState<Settings | null>(null);
  const [tab, setTab] = useState<"overview" | "insights">("overview");

  const [historyYear, setHistoryYear] = useState<string | "all" | null>(null);
  const [showAllPaydays, setShowAllPaydays] = useState(false);
  const tobyOn = useTobyEnabled();
  const historyYears = useMemo(() => extractHistoryYears(closed), [closed]);
  const selectedHistoryYear: string | "all" =
    historyYear === "all" || (historyYear !== null && historyYears.includes(historyYear))
      ? historyYear
      : (historyYears[0] ?? "all");
  const historyFiltered = useMemo(
    () => filterPaydaysByYear(closed, selectedHistoryYear),
    [closed, selectedHistoryYear],
  );
  const historyWindow = useMemo(
    () => windowPaydays(historyFiltered, showAllPaydays),
    [historyFiltered, showAllPaydays],
  );
  const selectHistoryYear = (y: string | "all") => {
    setHistoryYear(y);
    setShowAllPaydays(false);
  };

  const [insightGroup, setInsightGroup] = useState<"all" | "trends" | "spending" | "income" | "goals">("trends");
  const [insightYearPick, setInsightYearPick] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const [selected, setSelected] = useState<Payday | null>(null);
  const [detail, setDetail] = useState<PaydayDetail | null>(null);
  const [detailLoading, setDetailLoading] = useState(false);
  const [importOpen, setImportOpen] = useState(false);
  const [editingIncome, setEditingIncome] = useState<PaydayIncome | null>(null);

  const fetchDetailsMap = useCallback(async (paydays: Payday[]) => {
    // Load payday details in small batches and track failures so partial coverage is never silent.
    const map: Record<number, PaydayDetail> = {};
    const failedIds: number[] = [];
    const BATCH = 24;
    const all = paydays.slice(0, 600);
    for (let i = 0; i < all.length; i += BATCH) {
      const entries = await Promise.all(
        all.slice(i, i + BATCH).map(async (p) => {
          try {
            const d = await api.get<PaydayDetail>(`/api/v1/paydays/${p.id}`);
            return { ok: true as const, id: p.id, detail: d };
          } catch {
            return { ok: false as const, id: p.id };
          }
        }),
      );
      for (const entry of entries) {
        if (entry.ok) map[entry.id] = entry.detail;
        else failedIds.push(entry.id);
      }
    }
    return { map, failedIds };
  }, []);

  const load = useCallback(async () => {
    try {
      const res = await fetchHistoryBootstrap();
      if (res.closed) setClosed(res.closed);
      if (res.historySummary) {
        setHistorySummary(res.historySummary);
        // Clear cached payday details on refresh so edited/reopened paydays revalidate cleanly.
        setClosedDetails({});
        setInsightsVersion((v) => v + 1);
        setInsightsStatus("idle");
        setInsightsError(null);
      }
      if (res.activity) {
        setActivityTotal(res.activity.length);
        setActivity(res.activity.slice(0, 40));
      }
      if (res.settings) {
        setCurrency(res.settings.currency);
        setSettings(res.settings);
      }
      if (res.destinations) setDestinations(res.destinations);
      if (res.templates) setTemplates(res.templates);
      setLoadError(res.loadError);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    let alive = true;
    void fetchHistoryBootstrap()
      .then((res) => {
        if (!alive) return;
        if (res.closed) setClosed(res.closed);
        if (res.historySummary) setHistorySummary(res.historySummary);
        if (res.activity) {
          setActivityTotal(res.activity.length);
          setActivity(res.activity.slice(0, 40));
        }
        if (res.settings) {
          setCurrency(res.settings.currency);
          setSettings(res.settings);
        }
        if (res.destinations) setDestinations(res.destinations);
        if (res.templates) setTemplates(res.templates);
        setLoadError(res.loadError);
      })
      .finally(() => {
        if (alive) setLoading(false);
      });
    return () => {
      alive = false;
    };
  }, []);

  // Explicit Insights detail loading with invalidation, retry, and stale-response protection.
  const [insightsVersion, setInsightsVersion] = useState(0);
  const [insightsStatus, setInsightsStatus] = useState<"idle" | "loading" | "ready" | "error">("idle");
  const [insightsError, setInsightsError] = useState<string | null>(null);
  const insightsReqId = useRef(0);
  useEffect(() => {
    if (tab !== "insights" || !historySummary) return;
    const reqId = ++insightsReqId.current;
    const targets: Payday[] = historySummary.paydays
      .filter((hp) => !closedDetails[hp.id])
      .map((hp) => ({
        id: hp.id,
        title: hp.title,
        cadence: hp.cadence,
        scheduledDate: hp.scheduledDate,
        payDate: hp.payDate,
        expectedAmount: hp.expectedAmount,
        receivedAmount: hp.received,
        receivedAt: hp.payDate,
        note: null,
        isClosed: hp.isClosed,
        currency: hp.currency,
        createdAt: 0,
      }));
    if (targets.length === 0) {
      setInsightsStatus("ready");
      setInsightsError(null);
      return;
    }
    setInsightsStatus("loading");
    setInsightsError(null);
    let alive = true;
    void fetchDetailsMap(targets)
      .then(({ map, failedIds }) => {
        if (!alive || reqId !== insightsReqId.current) return;
        setClosedDetails((prev) => ({ ...prev, ...map }));
        if (failedIds.length > 0) {
          setInsightsStatus("error");
          setInsightsError(
            `Could not load details for ${failedIds.length} of ${targets.length} paydays. Some Insights cards may be incomplete.`,
          );
        } else {
          setInsightsStatus("ready");
        }
      })
      .catch((err) => {
        if (!alive || reqId !== insightsReqId.current) return;
        setInsightsStatus("error");
        setInsightsError(err instanceof Error ? err.message : "Could not load Insights details.");
      });
    return () => {
      alive = false;
    };
  }, [tab, historySummary, insightsVersion, fetchDetailsMap]);

  useLiveSync(() => void load());

  const brandNames = useMemo(
    () => (detail ? detail.items.map((item) => item.name) : []),
    [detail],
  );
  const brandIcons = useBrandIcons(brandNames);

  const summaryRowById = useMemo(
    () => new Map((historySummary?.paydays ?? []).map((hp) => [hp.id, hp])),
    [historySummary],
  );
  const buildPoints = useCallback(
    (list: Payday[]): PaydayChartPoint[] =>
      list.map((p) => {
      const sr = summaryRowById.get(p.id);
      const d = closedDetails[p.id];
      const received = sr ? sr.received : effectivePaydayReceived(p, d?.incomes);
      const hasRouting = sr
        ? sr.hasRouting && !sr.hasMissingDetails
        : d
          ? d.items.some((i) => i.isDone && i.decision !== "SKIPPED")
          : false;
      const routed = sr
        ? sr.checkedAllocations
        : d
          ? d.items
              .filter((i) => i.isDone && i.decision !== "SKIPPED")
              .reduce((s, i) => s + effectiveItemAmount(i), 0)
          : 0;
      const freeKnown = sr ? sr.free !== null && !sr.hasMissingDetails : Boolean(d);
      const free = sr
        ? (sr.free ?? 0)
        : d
          ? Math.max(0, received - routed)
          : 0;
      const bonus13th = d
        ? d.incomes
            .filter((inc) => inc.source === "OTHER" && is13thNote(inc.note))
            .reduce((s, inc) => s + inc.amount, 0)
        : 0;
      const dt = new Date(`${p.payDate.slice(0, 10)}T00:00:00`);
      const label = Number.isNaN(dt.getTime())
        ? p.payDate.slice(5)
        : dt.toLocaleDateString("en-US", { month: "short", day: "numeric" });
      return { payday: p, received, routed, free, freeUnknown: !freeKnown, bonus13th, label, hasRouting };
      }),
    [closedDetails, summaryRowById],
  );

  // Historical cards follow the year pill using all authoritative History paydays (including reopened ones).
  const insightPaydays = useMemo<Payday[]>(
    () =>
      historySummary
        ? historySummary.paydays.map(
            (hp) =>
              closedDetails[hp.id]?.payday ?? {
                id: hp.id,
                title: hp.title,
                cadence: hp.cadence,
                scheduledDate: hp.scheduledDate,
                payDate: hp.payDate,
                expectedAmount: hp.expectedAmount,
                receivedAmount: hp.received,
                receivedAt: hp.payDate,
                note: null,
                isClosed: hp.isClosed,
                createdAt: 0,
              },
          )
        : closed,
    [historySummary, closed, closedDetails],
  );
  const insightYears = useMemo(() => deriveInsightYears(insightPaydays), [insightPaydays]);
  const insightYear = resolveInsightYear(insightYears, insightYearPick);
  const kpiPaydays = useMemo(() => {
    const scopeYear = tab === "insights" ? insightYear : (selectedHistoryYear === "all" ? null : selectedHistoryYear);
    const closedSource = historySummary
      ? historySummary.paydays.filter((p) => p.isClosed)
      : closed.map((p) => ({
          id: p.id,
          payDate: p.payDate,
          currency: p.currency,
          received: effectivePaydayReceived(p, closedDetails[p.id]?.incomes),
        }));
    const filtered = scopeYear === null
      ? closedSource
      : closedSource.filter((p) => p.payDate.startsWith(`${scopeYear}-`));
    const byCurrency = new Map<string, { currency: string; receivedTotal: number; paydayCount: number }>();
    let unknownCurrencyCount = 0;
    for (const row of filtered) {
      const c = row.currency?.trim().toUpperCase() || null;
      if (!c) {
        unknownCurrencyCount += 1;
        continue;
      }
      const prev = byCurrency.get(c);
      if (prev) {
        prev.receivedTotal += row.received;
        prev.paydayCount += 1;
      } else {
        byCurrency.set(c, { currency: c, receivedTotal: row.received, paydayCount: 1 });
      }
    }
    const currencyTotals = Array.from(byCurrency.values()).sort((a, b) => a.currency.localeCompare(b.currency));
    const hasMixedCurrencies = currencyTotals.length > 1;
    const singleCurrency = !hasMixedCurrencies && unknownCurrencyCount === 0 && currencyTotals.length === 1
      ? currencyTotals[0].currency
      : null;
    return {
      scopeLabel: scopeYear === null ? "All time" : scopeYear,
      received: filtered.reduce((sum, p) => sum + p.received, 0),
      finished: filtered.length,
      currencyTotals,
      unknownCurrencyCount,
      hasMixedCurrencies,
      singleCurrency,
    };
  }, [tab, insightYear, selectedHistoryYear, historySummary, closed, closedDetails]);
  const totalReceived = kpiPaydays.received;
  const finishedCount = kpiPaydays.finished;
  const isMixedOrUnknownHistory = kpiPaydays.hasMixedCurrencies || kpiPaydays.unknownCurrencyCount > 0;
  const displayCurrency = kpiPaydays.singleCurrency ?? currency;
  const prevInsightYear = previousInsightYear(insightYears, insightYear);
  const yearClosed = useMemo(() => scopePaydaysToYear(insightPaydays, insightYear), [insightPaydays, insightYear]);
  const chartPoints = useMemo(() => buildPoints(yearClosed), [buildPoints, yearClosed]);
  const livePoints = useMemo(() => buildPoints(latestPaydays(insightPaydays, 24)), [buildPoints, insightPaydays]);
  const incomePoints = useMemo(() => buildPoints(insightPaydays), [buildPoints, insightPaydays]);

  const detailsFor = useCallback(
    (list: Payday[]) => list.map((p) => closedDetails[p.id]).filter((d): d is PaydayDetail => Boolean(d)),
    [closedDetails],
  );
  const liveDetails = useMemo(() => detailsFor(latestPaydays(insightPaydays, 24)), [detailsFor, insightPaydays]);
  const yearSummary = useMemo(() => summarizeYear(detailsFor(yearClosed)), [detailsFor, yearClosed]);
  const yearDeltas = useMemo(() => {
    const prior = priorYearPeriod(
      yearClosed,
      scopePaydaysToYear(insightPaydays, prevInsightYear),
      insightYear !== null && insightYear === insightYears[0],
    );
    return summaryDeltas(
      yearSummary,
      prior.paydays.length > 0 ? summarizeYear(detailsFor(prior.paydays)) : null,
      prevInsightYear,
      prior.ytd,
    );
  }, [insightPaydays, detailsFor, insightYear, insightYears, prevInsightYear, yearClosed, yearSummary]);

  const yearMonthlyTotals = useMemo(
    () =>
      historySummary
        ? historySummary.monthlyTotals.filter(
            (m) => insightYear === null || String(m.year) === insightYear,
          )
        : undefined,
    [historySummary, insightYear],
  );
  const routedPoints = useMemo(
    () => chartPoints.filter((pt) => pt.hasRouting && !pt.freeUnknown),
    [chartPoints],
  );

  const allocationDetails = useMemo(
    () =>
      chartPoints
        .map((pt) => closedDetails[pt.payday.id])
        .filter((d): d is PaydayDetail => Boolean(d)),
    [chartPoints, closedDetails],
  );

  const routedDetails = useMemo(
    () => allocationDetails.filter((d) => d.items.length > 0),
    [allocationDetails],
  );

  const allocationSegments = useMemo(() => {
    const received = routedPoints.reduce((s, pt) => s + pt.received, 0);
    return buildAllocationSegments(routedDetails, received, 4, destinations);
  }, [routedPoints, routedDetails, destinations]);

  const detailSegments = useMemo(() => {
    if (!detail) return [];
    const received = effectivePaydayReceived(detail.payday, detail.incomes);
    return buildAllocationSegments([detail], received, 4, destinations);
  }, [detail, destinations]);

  async function openDetail(payday: Payday) {
    setSelected(payday);
    const cached = closedDetails[payday.id];
    if (cached) {
      setDetail(cached);
      setDetailLoading(false);
      return;
    }
    setDetail(null);
    setDetailLoading(true);
    try {
      const d = await api.get<PaydayDetail>(`/api/v1/paydays/${payday.id}`);
      setDetail(d);
      setClosedDetails((prev) => ({ ...prev, [payday.id]: d }));
    } finally {
      setDetailLoading(false);
    }
  }

  async function reopen(id: number) {
    setBusy(true);
    try {
      await api.post(`/api/v1/paydays/${id}/reopen`);
      setSelected(null);
      setDetail(null);
      await load();
    } finally {
      setBusy(false);
    }
  }

  const isLatestSelected = selected !== null && closed[0]?.id === selected.id;

  // Current-state cards ignore the year pill: they always reflect today.
  const hasRightNow =
    livePoints.length > 0 ||
    templates.some((t) => (t.installmentCount ?? 0) > 0 || (t.balanceSnapshot ?? 0) > 0);
  const rightNowCards = (
    <>
      <div className="grid empty:hidden gap-5 md:grid-cols-[repeat(auto-fit,minmax(280px,1fr))]">
        <CashFlowForecastCard
          points={livePoints}
          details={liveDetails}
          templates={templates}
          settings={settings}
          currency={currency}
        />
        <UpcomingReliefCard templates={templates} currency={currency} />
      </div>
      <BalanceSnapshotsCard templates={templates} currency={currency} />
      <div className="grid empty:hidden gap-5 md:grid-cols-[repeat(auto-fit,minmax(280px,1fr))]">
        <PayoffTimelineCard templates={templates} currency={currency} />
        <InstallmentProgressCard templates={templates} currency={currency} />
      </div>
    </>
  );

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="page-title">
            History
          </h1>
          <p className="mt-1 text-[14px] text-[var(--ink-muted)]">
            {tab === "overview"
              ? "Finished paydays and recent routing activity."
              : "Trends, destinations, and installment payoff progress."}
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => setImportOpen(true)}
            className="surface-card inline-flex h-9 items-center gap-1.5 rounded-full px-3.5 text-[12.5px] font-semibold text-[var(--ink)] transition hover:bg-[var(--bg-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)]"
          >
            <Plus className="h-3.5 w-3.5" strokeWidth={2.3} />
            Past payslip
          </button>
          <div className="surface-card relative inline-flex rounded-full p-1">
          {([
            { id: "overview", label: "Overview" },
            { id: "insights", label: "Insights" },
          ] as const).map((item) => {
            const active = tab === item.id;
            return (
              <button
                key={item.id}
                type="button"
                aria-pressed={active}
                onClick={() => setTab(item.id)}
                className={`relative rounded-full px-4 py-1.5 text-[13px] font-semibold transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)] ${
                  active
                    ? "text-[var(--accent-ink)]"
                    : "text-[var(--ink-secondary)] hover:text-[var(--ink)]"
                }`}
              >
                {active && (
                  <motion.span
                    layoutId="history-tab-pill"
                    transition={timing.selection}
                    className="absolute inset-0 rounded-full bg-[var(--accent)]"
                  />
                )}
                <span className="relative z-10">{item.label}</span>
              </button>
            );
          })}
          </div>
        </div>
      </div>

      {loading ? (
        <div className="h-40 motion-safe:animate-pulse rounded-[22px] bg-[var(--bg-subtle)]" />
      ) : (
        <>
          {loadError && (
            <div className="flex flex-wrap items-center justify-between gap-3 rounded-[16px] bg-[var(--danger-soft)] px-4 py-3 text-[13px] font-medium text-[var(--danger)]">
              <span className="min-w-0 break-words">{loadError}</span>
              <button
                type="button"
                onClick={() => void load()}
                className="shrink-0 rounded-full bg-[var(--bg-surface)] px-3 py-1 text-[12px] font-semibold text-[var(--ink)] ring-1 ring-inset ring-[var(--line)] hover:bg-[var(--bg-hover)]"
              >
                Retry
              </button>
            </div>
          )}
          <div className="surface-card grid grid-cols-2 divide-y divide-[var(--line)] overflow-hidden sm:grid-cols-3 sm:divide-x sm:divide-y-0">
            <div className="col-span-2 px-5 py-4 sm:col-span-1">
              <p className="text-[10.5px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
                Total received · {kpiPaydays.scopeLabel}
              </p>
              <p className="font-display tabular mt-1 text-[28px] font-bold leading-tight text-[var(--ink)] sm:text-[24px]">
                {isMixedOrUnknownHistory
                  ? kpiPaydays.hasMixedCurrencies
                    ? "Mixed currencies"
                    : "Unconfirmed currency"
                  : formatMoney(totalReceived, displayCurrency)}
              </p>
              {isMixedOrUnknownHistory && kpiPaydays.currencyTotals.length > 0 && (
                  <p className="tabular mt-1 text-[11px] text-[var(--ink-muted)]">
                    {kpiPaydays.currencyTotals
                      .map((c) => `${c.currency} ${formatMoney(c.receivedTotal, c.currency)}`)
                      .join(" · ")}
                    {kpiPaydays.unknownCurrencyCount > 0
                      ? ` · ${kpiPaydays.unknownCurrencyCount} unconfirmed`
                      : ""}
                  </p>
                )}
            </div>
            <div className="border-r border-[var(--line)] px-5 py-3.5 sm:py-4">
              <p className="text-[10.5px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
                Finished · {kpiPaydays.scopeLabel}
              </p>
              <p className="font-display tabular mt-1 text-[24px] font-bold leading-none text-[var(--ink)] sm:text-[28px]">
                {finishedCount}
              </p>
            </div>
            <div className="px-5 py-3.5 sm:py-4">
              <p className="text-[10.5px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
                Total activity · All time
              </p>
              <p className="font-display tabular mt-1 text-[24px] font-bold leading-none text-[var(--ink)] sm:text-[28px]">
                {activityTotal}
              </p>
            </div>
          </div>

          <AnimatePresence initial={false}>
            {tab === "insights" ? (
              <motion.div
                key="insights"
                initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={timing.fade}
                className="space-y-5"
              >
                {insightsStatus === "error" && (
                  <div className="surface-card flex flex-wrap items-center justify-between gap-3 px-4 py-3 text-[13px] text-[var(--danger)]">
                    <span>{insightsError ?? "Could not load Insights details."}</span>
                    <button
                      type="button"
                      onClick={() => setInsightsVersion((v) => v + 1)}
                      className="rounded-full border border-[var(--line)] px-3 py-1 text-[12px] font-semibold text-[var(--ink)] hover:bg-[var(--bg-hover)]"
                    >
                      Retry
                    </button>
                  </div>
                )}
                {insightsStatus === "loading" && (
                  <p className="text-[12.5px] text-[var(--ink-muted)]">Loading Insights details...</p>
                )}
                {closed.length === 0 &&
                templates.every(
                  (t) =>
                    (t.installmentCount ?? 0) === 0 &&
                    (t.balanceSnapshot === null || t.balanceSnapshot <= 0),
                ) ? (
                  <div className="surface-card px-5 py-10 text-center text-[14px] text-[var(--ink-muted)]">
                    Finish a payday or add an installment template to unlock charts.
                  </div>
                ) : (
                  <>
                    <div className="flex flex-col gap-2.5 sm:flex-row sm:items-center sm:justify-between">
                      <div className="flex items-center justify-between sm:hidden">
                        <span className="text-[14px] font-semibold text-[var(--ink)]">Insights</span>
                        {insightGroup !== "goals" && insightYear && insightYears.length > 1 && (
                          <Select
                            aria-label="Filter insights by year"
                            value={insightYear}
                            onChange={(e) => setInsightYearPick(e.target.value)}
                            className="tabular h-8 rounded-full border border-[var(--line)] bg-[var(--bg-surface)] pr-8 pl-3 text-[12px] font-semibold text-[var(--ink)] focus:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)]"
                          >
                            {insightYears.map((y) => (
                              <option key={y} value={y}>{y}</option>
                            ))}
                          </Select>
                        )}
                      </div>
                      <div className="flex items-center gap-1.5 overflow-x-auto py-0.5 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden">
                        {(
                          [
                            { id: "trends", label: "Trends" },
                            { id: "spending", label: "Bills" },
                            { id: "income", label: "Income" },
                            { id: "goals", label: "Goals" },
                            { id: "all", label: "All" },
                          ] as const
                        ).map((g) => {
                          const active = insightGroup === g.id;
                          return (
                            <button
                              key={g.id}
                              type="button"
                              aria-pressed={active}
                              onClick={() => setInsightGroup(g.id)}
                              className={`relative h-8 shrink-0 rounded-full px-3.5 text-[12.5px] font-semibold whitespace-nowrap transition-colors focus:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)] ${
                                active
                                  ? "text-[var(--accent-ink)]"
                                  : "bg-[var(--bg-surface)] text-[var(--ink-secondary)] ring-1 ring-inset ring-[var(--line)] hover:text-[var(--ink)]"
                              }`}
                            >
                              {active && (
                                <motion.span
                                  layoutId="insight-group-pill"
                                  transition={timing.selection}
                                  className="absolute inset-0 rounded-full bg-[var(--accent)]"
                                />
                              )}
                              <span className="relative z-10">{g.label}</span>
                            </button>
                          );
                        })}
                      </div>
                      {insightGroup !== "goals" && insightYear && insightYears.length > 1 && (
                        <div className="hidden shrink-0 sm:block">
                          <Select
                            aria-label="Filter insights by year"
                            value={insightYear}
                            onChange={(e) => setInsightYearPick(e.target.value)}
                            className="tabular h-8 rounded-full border border-[var(--line)] bg-[var(--bg-surface)] pr-8 pl-3 text-[12px] font-semibold text-[var(--ink)] focus:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)]"
                          >
                            {insightYears.map((y) => (
                              <option key={y} value={y}>{y}</option>
                            ))}
                          </Select>
                        </div>
                      )}
                    </div>

                    <AnimatePresence initial={false}>
                      <motion.div
                        key={insightGroup}
                        initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={timing.fade}
                        className="flex flex-col gap-5"
                      >
                        {isMixedOrUnknownHistory ? (
                          <EmptyState
                            icon={<Activity className="h-5 w-5" strokeWidth={1.9} />}
                            title={
                              kpiPaydays.hasMixedCurrencies
                                ? "Mixed currencies in this period"
                                : "Unconfirmed currency in this period"
                            }
                            description={
                              kpiPaydays.currencyTotals.length > 0
                                ? `Charts are paused so currencies are never blended. ${kpiPaydays.currencyTotals
                                    .map((c) => `${c.currency}: ${formatMoney(c.receivedTotal, c.currency)} (${c.paydayCount} ${c.paydayCount === 1 ? "payday" : "paydays"})`)
                                    .join(" · ")}${
                                    kpiPaydays.unknownCurrencyCount > 0
                                      ? ` · ${kpiPaydays.unknownCurrencyCount} unconfirmed`
                                      : ""
                                  }`
                                : `${kpiPaydays.unknownCurrencyCount} finished payday(s) have no confirmed currency yet. Confirm currency before combining totals.`
                            }
                          />
                        ) : (
                        <>
                        {insightGroup === "all" && insightYear && (
                          <YearInReview
                            years={insightYears}
                            year={insightYear}
                            onSelect={setInsightYearPick}
                            summary={yearSummary}
                            deltas={yearDeltas}
                            currency={displayCurrency}
                            showSummary
                          />
                        )}

                        {(insightGroup === "all" || insightGroup === "trends") && (
                          <div className="grid empty:hidden min-w-0 gap-5 lg:grid-cols-[1.35fr_1fr] lg:has-[>:only-child]:grid-cols-1">
                            <PaydayTrendChart
                              points={chartPoints}
                              currency={displayCurrency}
                              onSelect={(p) => void openDetail(p)}
                            />
                            <FreeRateChart points={routedPoints} currency={displayCurrency} />
                          </div>
                        )}

                        {insightGroup === "trends" && (
                          <>
                            <MonthlyTotalsCard points={chartPoints} authoritativeMonths={yearMonthlyTotals} currency={displayCurrency} />
                            <div className="flex flex-wrap empty:hidden gap-5 *:min-w-[240px] *:flex-1">
                              <DivergingVarianceChart points={chartPoints} currency={displayCurrency} />
                              <ExpectedVarianceCard points={chartPoints} currency={displayCurrency} />
                            </div>
                          </>
                        )}

                        {insightGroup === "all" && (
                          <>
                            <MonthlyTotalsCard points={chartPoints} authoritativeMonths={yearMonthlyTotals} currency={displayCurrency} />
                            <DivergingVarianceChart points={chartPoints} currency={displayCurrency} />
                          </>
                        )}

                        {(insightGroup === "all" || insightGroup === "income") && (
                          <>
                            <IncomeHorizonCard
                              points={chartPoints}
                              allPoints={incomePoints}
                              year={insightYear}
                              currency={displayCurrency}
                            />
                            <div className="grid empty:hidden gap-5 md:grid-cols-[repeat(auto-fit,minmax(280px,1fr))]">
                              <CutoffCompareCard points={routedPoints} currency={displayCurrency} />
                              <IncomeMixCard details={allocationDetails} currency={displayCurrency} />
                            </div>
                            <ThirteenthMonthCard
                              details={allocationDetails}
                              currency={displayCurrency}
                              showEstimate={insightYear === insightYears[0]}
                            />
                            <PayslipBreakdownCard details={allocationDetails} currency={displayCurrency} />
                            <PunctualityCard details={allocationDetails} currency={displayCurrency} />
                            <SalaryHealthCard details={allocationDetails} currency={displayCurrency} />
                          </>
                        )}

                        {insightGroup === "spending" && routedDetails.length === 0 && (
                          <EmptyState
                            icon={<Activity className="h-5 w-5" strokeWidth={1.9} />}
                            title={
                              insightYear
                                ? `No routing records for ${insightYear}`
                                : "No routing records yet"
                            }
                            description={
                              yearClosed.length > 0
                                ? `${yearClosed.length} finished ${yearClosed.length === 1 ? "payday contains" : "paydays contain"} recorded income, but no routing details are available for this period.`
                                : "No routing allocations have been recorded for this period."
                            }
                          />
                        )}

                        {(insightGroup === "all" || insightGroup === "spending") && routedDetails.length > 0 && (
                          <>
                            <div className="grid empty:hidden gap-5 md:grid-cols-[repeat(auto-fit,minmax(280px,1fr))]">
                              <AllocationChart
                                segments={allocationSegments}
                                currency={displayCurrency}
                                title="Income allocation"
                                subtitle={`${insightYear ?? "Latest"} · ${routedPoints.length} routed ${routedPoints.length === 1 ? "payday" : "paydays"}`}
                              />
                              <DestinationRankingChart
                                details={routedDetails}
                                destinations={destinations}
                                currency={displayCurrency}
                              />
                            </div>
                            <BillVolatilityChart details={routedDetails} currency={displayCurrency} />
                            <div className="flex flex-wrap empty:hidden gap-5 *:min-w-[240px] *:flex-1">
                              <AccountsVsBillersCard
                                details={routedDetails}
                                destinations={destinations}
                                currency={displayCurrency}
                              />
                              <RecurringVsOneOffCard
                                details={routedDetails}
                                currency={displayCurrency}
                              />
                              <DecisionHabitsCard details={routedDetails} />
                              {insightGroup === "all" && (
                                <ExpectedVarianceCard points={chartPoints} currency={displayCurrency} />
                              )}
                            </div>
                          </>
                        )}

                        {insightGroup === "all" && hasRightNow && <RightNowHeader />}
                        {(insightGroup === "all" || insightGroup === "goals") && rightNowCards}
                        </>
                        )}
                      </motion.div>
                    </AnimatePresence>
                  </>
                )}
              </motion.div>
            ) : (
              <motion.div
                key="overview"
                initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={timing.fade}
                className="space-y-6"
              >
                <div className="grid items-start gap-6 lg:grid-cols-2">
            <section className="space-y-3">
              <div className="flex h-8 items-center justify-between gap-x-3 px-1">
                <h2 className="text-[15px] font-semibold text-[var(--ink)]">
                  Finished paydays
                </h2>
                {historyYears.length > 1 && (
                  <Select
                    aria-label="Filter finished paydays by year"
                    value={selectedHistoryYear}
                    onChange={(e) => selectHistoryYear(e.target.value)}
                    className="tabular h-8 rounded-full border border-[var(--line)] bg-[var(--bg-surface)] pr-8 pl-3 text-[12px] font-semibold text-[var(--ink)] focus:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)]"
                  >
                    {historyYears.map((y) => (
                      <option key={y} value={y}>
                        {y}
                      </option>
                    ))}
                    <option value="all">All years</option>
                  </Select>
                )}
              </div>
              <div className="surface-card divide-y divide-[var(--line)] overflow-hidden">
                {closed.length === 0 ? (
                  <div
                    className={`flex flex-col items-center gap-2 px-5 text-center ${tobyOn ? "pt-5 pb-8" : "py-9"}`}
                  >
                    {tobyOn ? (
                      <TobySprite mood="tilt" size={64} cycles={1} restFrame={0} />
                    ) : (
                      <div className="mb-1 flex h-11 w-11 items-center justify-center rounded-full bg-[var(--bg-subtle)] text-[var(--ink-muted)]">
                        <Clock className="h-5 w-5" strokeWidth={1.9} />
                      </div>
                    )}
                    <p className="text-[14px] font-semibold text-[var(--ink)]">No finished paydays yet</p>
                    <p className="text-[13px] text-[var(--ink-muted)]">
                      Finish an open payday to see it here.
                    </p>
                  </div>
                ) : (
                  <>
                    {historyWindow.items.map((p) => (
                      <button
                        key={p.id}
                        type="button"
                        onClick={() => void openDetail(p)}
                        className="flex min-h-[58px] w-full min-w-0 items-center justify-between gap-3 px-4 py-2.5 text-left transition hover:bg-[var(--bg-hover)]"
                      >
                        <div className="min-w-0">
                          <p className="flex items-center gap-2 truncate text-[14px] font-medium text-[var(--ink)]">
                            <span className="truncate">{p.title.replace(/\s+payday$/i, "")}</span>
                            {closedDetails[p.id] && closedDetails[p.id].items.length === 0 && (
                              <span className="shrink-0 text-[11px] font-normal text-[var(--ink-muted)]">
                                Income only
                              </span>
                            )}
                          </p>
                          {p.payDate !== p.scheduledDate && (
                            <p className="mt-0.5 text-[12px] text-[var(--ink-muted)]">
                              Paid {formatShortDate(p.payDate)}
                            </p>
                          )}
                        </div>
                        <div className="flex shrink-0 items-center gap-2">
                          <span className="tabular text-[14px] font-semibold text-[var(--ink)]">
                            {(() => {
                              const rec = effectivePaydayReceived(p, closedDetails[p.id]?.incomes);
                              if (p.receivedAmount === null && rec <= 0) return "None";
                              if (p.currency) return formatMoney(rec, p.currency);
                              return `${formatCentsInput(rec)} (unconfirmed)`;
                            })()}
                          </span>
                          <ChevronRight className="h-4 w-4 text-[var(--ink-muted)]" />
                        </div>
                      </button>
                    ))}
                    {historyWindow.canToggle && (
                      <button
                        type="button"
                        onClick={() => setShowAllPaydays((v) => !v)}
                        aria-expanded={showAllPaydays}
                        className="flex w-full items-center justify-center gap-1.5 bg-[var(--bg-subtle)]/50 px-4 py-3 text-[12.5px] font-semibold text-[var(--ink-secondary)] transition-colors hover:bg-[var(--bg-hover)] hover:text-[var(--ink)]"
                      >
                        {showAllPaydays
                          ? "Show less"
                          : `Show all ${historyWindow.total} paydays`}
                        <ChevronDown
                          aria-hidden="true"
                          className={
                            "h-3.5 w-3.5 transition-transform duration-200 " +
                            (showAllPaydays ? "rotate-180" : "")
                          }
                        />
                      </button>
                    )}
                  </>
                )}
              </div>
            </section>

            <section className="space-y-3">
              <div className="flex h-8 items-center justify-between px-1">
                <h2 className="text-[15px] font-semibold text-[var(--ink)]">
                  Recent activity
                </h2>
                {activity.length > 0 && (
                  <span className="tabular text-[12px] text-[var(--ink-muted)]">
                    {activity.length} {activity.length === 1 ? "event" : "events"}
                  </span>
                )}
              </div>
              <div className="surface-card divide-y divide-[var(--line)] overflow-hidden">
                {activity.length === 0 ? (
                  <div
                    className={`flex flex-col items-center gap-2 px-5 text-center ${tobyOn ? "pt-5 pb-8" : "py-9"}`}
                  >
                    {tobyOn ? (
                      <TobySprite mood="look" size={64} cycles={1} restFrame={0} />
                    ) : (
                      <div className="mb-1 flex h-11 w-11 items-center justify-center rounded-full bg-[var(--bg-subtle)] text-[var(--ink-muted)]">
                        <Activity className="h-5 w-5" strokeWidth={1.9} />
                      </div>
                    )}
                    <p className="text-[14px] font-semibold text-[var(--ink)]">No activity yet</p>
                    <p className="text-[13px] text-[var(--ink-muted)]">
                      Decisions and checkoffs will appear here.
                    </p>
                  </div>
                ) : (
                  <>
                    {(activityExpanded ? activity : activity.slice(0, 6)).map((ev) => (
                      <div key={ev.id} className="flex min-h-[58px] items-center gap-3 px-4 py-2.5">
                        <span
                          aria-hidden="true"
                          className="mt-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-full bg-[var(--bg-subtle)] text-[var(--ink-secondary)]"
                        >
                          {renderActivityIcon(ev.action)}
                        </span>
                        <div className="min-w-0 flex-1">
                          <p className="text-[13px] font-medium leading-snug text-[var(--ink)]">
                            {ev.summary}
                          </p>
                          <p className="tabular mt-0.5 text-[11.5px] text-[var(--ink-muted)]">
                            {formatEventTime(ev.createdAt)}
                          </p>
                        </div>
                      </div>
                    ))}
                    {activity.length > 6 && (
                      <button
                        type="button"
                        onClick={() => setActivityExpanded((v) => !v)}
                        aria-expanded={activityExpanded}
                        className="flex w-full items-center justify-center gap-1.5 bg-[var(--bg-subtle)]/50 px-4 py-3 text-[12.5px] font-semibold text-[var(--ink-secondary)] transition-colors hover:bg-[var(--bg-hover)] hover:text-[var(--ink)]"
                      >
                        {activityExpanded
                          ? "Show less"
                          : `Show all ${activity.length} events`}
                        <ChevronDown
                          aria-hidden="true"
                          className={
                            "h-3.5 w-3.5 transition-transform duration-200 " +
                            (activityExpanded ? "rotate-180" : "")
                          }
                        />
                      </button>
                    )}
                  </>
                )}
              </div>
            </section>
                </div>
              </motion.div>
            )}
          </AnimatePresence>
        </>
      )}

      <ResponsiveSheet
        open={selected !== null}
        onOpenChange={(open) => {
          if (!open) {
            setSelected(null);
            setDetail(null);
          }
        }}
        title={selected?.title ?? "Payday details"}
        description={selected ? `Paid ${formatShortDate(selected.payDate)}` : undefined}
      >
        {detailLoading || !detail ? (
          <div className="space-y-3 py-2">
            <div className="h-14 motion-safe:animate-pulse rounded-[16px] bg-[var(--bg-subtle)]" />
            <div className="h-14 motion-safe:animate-pulse rounded-[16px] bg-[var(--bg-subtle)]" />
          </div>
        ) : (
          <div className="space-y-5">
            {detail.payday.currency === null && (
              <PaydayCurrencyConfirm
                paydayId={detail.payday.id}
                onConfirmed={async (updated) => {
                  setDetail((prev) => (prev ? { ...prev, payday: updated } : prev));
                  await load();
                }}
              />
            )}
            <div className="grid grid-cols-2 gap-3">
              <div className="rounded-[16px] bg-[var(--pastel-mint)] px-4 py-3 text-[var(--pastel-mint-ink)]">
                <p className="text-[11px] font-semibold uppercase tracking-wide">
                  Money in
                </p>
                <p className="tabular mt-0.5 text-[18px] font-bold">
                  {formatMoneyOrUnconfirmed(
                    effectivePaydayReceived(detail.payday, detail.incomes),
                    detail.payday.currency,
                  )}
                </p>
              </div>
              <div className="rounded-[16px] bg-[var(--pastel-sky)] px-4 py-3 text-[var(--pastel-sky-ink)]">
                <p className="text-[11px] font-semibold uppercase tracking-wide opacity-70">
                  Allocated
                </p>
                <p className="tabular mt-0.5 text-[18px] font-bold">
                  {formatMoneyOrUnconfirmed(
                    detail.items
                      .filter((i) => i.isDone && i.decision !== "SKIPPED")
                      .reduce((s, i) => s + effectiveItemAmount(i), 0),
                    detail.payday.currency,
                  )}
                </p>
              </div>
            </div>

            {detailSegments.length > 0 && detail.payday.currency !== null && (
              <AllocationChart
                segments={detailSegments}
                currency={detail.payday.currency}
                title="Breakdown"
                compact
              />
            )}

            {detail.incomes.length > 0 && (
              <div className="space-y-2">
                <p className="text-[12px] font-semibold uppercase tracking-wide text-[var(--ink-muted)]">
                  Incomes
                </p>
                <div className="divide-y divide-[var(--line)] rounded-[16px] border border-[var(--line)]">
                  {detail.incomes.map((inc) => (
                    <button
                      key={inc.id}
                      type="button"
                      onClick={() => setEditingIncome(inc)}
                      className="flex w-full items-center justify-between gap-3 px-3.5 py-2.5 text-left transition hover:bg-[var(--bg-hover)]"
                    >
                      <div className="min-w-0">
                        <p className="truncate text-[13px] font-medium text-[var(--ink)]">
                          {inc.note || (inc.source === "SALARY" ? "Salary" : "Other income")}
                        </p>
                        <p className="text-[11px] text-[var(--ink-muted)]">
                          {formatShortDate(inc.receivedAt)}
                          {inc.breakdown && inc.breakdown.length > 0
                            ? ` · ${inc.breakdown.length} slip lines`
                            : " · Tap to add breakdown"}
                        </p>
                      </div>
                      <div className="flex shrink-0 items-center gap-1.5">
                        <span className="tabular text-[13px] font-semibold text-[var(--ink)]">
                          {formatMoneyOrUnconfirmed(inc.amount, detail.payday.currency)}
                        </span>
                        <ChevronRight className="h-3.5 w-3.5 text-[var(--ink-muted)]" />
                      </div>
                    </button>
                  ))}
                </div>
              </div>
            )}

            <div className="space-y-2">
              <p className="text-[12px] font-semibold uppercase tracking-wide text-[var(--ink-muted)]">
                Items ({detail.items.length})
              </p>
              {detail.items.length === 0 ? (
                <p className="py-4 text-center text-[13px] text-[var(--ink-muted)]">
                  No items recorded in this payday.
                </p>
              ) : (
                <div className="divide-y divide-[var(--line)] rounded-[16px] border border-[var(--line)]">
                  {detail.items.map((item) => (
                    <div
                      key={item.id}
                      className="flex items-center justify-between gap-3 px-3.5 py-2.5"
                    >
                      <div className="flex min-w-0 items-center gap-2.5">
                        <CategoryIcon name={item.name} iconKey={item.icon} brand={brandIcons[item.name.trim()]} size={30} />
                        <div className="min-w-0">
                          <p
                            className={`truncate text-[13px] font-medium ${
                              item.decision === "SKIPPED"
                                ? "text-[var(--ink-muted)] line-through"
                                : "text-[var(--ink)]"
                            }`}
                          >
                            {item.name}
                          </p>
                          <p className="text-[11px] text-[var(--ink-muted)]">
                            {decisionLabel(item.decision)}
                            {item.isDone ? " · Done" : ""}
                          </p>
                        </div>
                      </div>
                      <span className="tabular shrink-0 text-[13px] font-semibold text-[var(--ink)]">
                        {item.decision === "SKIPPED"
                          ? "Skipped"
                          : formatMoneyOrUnconfirmed(
                              effectiveItemAmount(item),
                              detail.payday.currency,
                            )}
                      </span>
                    </div>
                  ))}
                </div>
              )}
            </div>

            {isLatestSelected && selected && (
              <button
                type="button"
                disabled={busy}
                onClick={() => void reopen(selected.id)}
                className="flex h-11 w-full items-center justify-center gap-2 rounded-full bg-[var(--pastel-butter)] text-[14px] font-semibold text-[var(--pastel-butter-ink)] transition hover:opacity-90 disabled:opacity-50"
              >
                <RotateCcw className="h-4 w-4" />
                Reopen payday
              </button>
            )}
          </div>
        )}
      </ResponsiveSheet>

      <ImportPayslipsSheet
        open={importOpen}
        onOpenChange={setImportOpen}
        currency={currency}
        onImported={async () => {
          await load();
        }}
      />

      <PayslipBreakdownSheet
        income={editingIncome}
        paydayId={selected?.id ?? null}
        currency={currency}
        onClose={() => setEditingIncome(null)}
        onSaved={(updated) => {
          setDetail(updated);
          setSelected(updated.payday);
          setClosedDetails((prev) => ({ ...prev, [updated.payday.id]: updated }));
          setClosed((prev) =>
            prev
              .map((p) => (p.id === updated.payday.id ? updated.payday : p))
              .sort((a, b) => b.payDate.localeCompare(a.payDate) || b.id - a.id),
          );
        }}
      />
    </div>
  );
}
