"use client";

import { motion } from "motion/react";
import { useMemo, useState } from "react";
import { effectiveItemAmount, formatMoney, formatShortDate } from "@/lib/api";
import { buildMonthlyTotals } from "@/lib/insights-year";
import {
  buildThirteenthSchedule,
  collectBasicRows,
  collectThirteenthSlips,
  planNextThirteenth,
} from "@/lib/thirteenth";
import type { Destination, PaydayDetail, Settings, TemplateItem } from "@/lib/types";
import { CALM_EASE, compactMoney, type PaydayChartPoint } from "./chart-shared";

export function CutoffCompareCard({
  points,
  currency,
}: {
  points: PaydayChartPoint[];
  currency: string;
}) {
  const stats = useMemo(() => {
    const groups = {
      MID_MONTH: { label: "Mid-month", count: 0, received: 0, routed: 0 },
      MONTH_END: { label: "Month-end", count: 0, received: 0, routed: 0 },
    };
    for (const pt of points) {
      if (pt.payday.cadence === "MID_MONTH") {
        groups.MID_MONTH.count += 1;
        groups.MID_MONTH.received += pt.received;
        groups.MID_MONTH.routed += pt.routed;
      } else if (pt.payday.cadence === "MONTH_END") {
        groups.MONTH_END.count += 1;
        groups.MONTH_END.received += pt.received;
        groups.MONTH_END.routed += pt.routed;
      }
    }
    const list = [groups.MID_MONTH, groups.MONTH_END]
      .filter((g) => g.count > 0)
      .map((g) => {
        const avgRec = Math.round(g.received / g.count);
        const avgRouted = Math.round(g.routed / g.count);
        const avgFree = Math.max(0, avgRec - avgRouted);
        const routedPct = avgRec > 0 ? Math.min(100, Math.round((avgRouted / avgRec) * 100)) : 0;
        return { ...g, avgRec, avgRouted, avgFree, routedPct };
      });
    const maxRec = list.reduce((m, g) => Math.max(m, g.avgRec), 1);
    return { list, maxRec };
  }, [points]);

  if (stats.list.length === 0) return null;

  const heavier =
    stats.list.length === 2
      ? stats.list[0].avgRouted === stats.list[1].avgRouted
        ? "Both cutoffs carry the same load."
        : stats.list[0].avgRouted > stats.list[1].avgRouted
          ? "Mid-month carries the heavier bill load."
          : "Month-end carries the heavier bill load."
      : `Average across ${stats.list[0].count} ${stats.list[0].count === 1 ? "payday" : "paydays"}.`;

  return (
    <motion.section
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.42, delay: 0.1, ease: CALM_EASE }}
      className="surface-card flex flex-col justify-between space-y-4 p-5"
    >
      <div>
        <p className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
          Cutoff comparison
        </p>
        <p className="mt-1 text-[13px] font-medium text-[var(--ink-secondary)]">
          {heavier}
        </p>
      </div>

      <div className="space-y-3">
        {stats.list.map((g, idx) => (
          <div key={g.label} className="space-y-1.5">
            <div className="flex items-baseline justify-between gap-2 text-[12.5px]">
              <span className="font-semibold text-[var(--ink)]">{g.label}</span>
              <span className="tabular font-semibold text-[var(--ink)]">
                {compactMoney(g.avgRec, currency)}
                <span className="ml-1 text-[11px] font-normal text-[var(--ink-muted)]">avg</span>
              </span>
            </div>
            <div className="h-2.5 w-full overflow-hidden rounded-full bg-[var(--bg-hover)]">
              <motion.div
                initial={{ width: 0 }}
                animate={{
                  width: `${Math.max(4, Math.round((g.avgRec / stats.maxRec) * 100))}%`,
                }}
                transition={{ duration: 0.55, delay: 0.12 + idx * 0.08, ease: CALM_EASE }}
                className="relative h-full overflow-hidden rounded-full bg-[var(--bg-hover)]"
              >
                <div
                  className="h-full rounded-full bg-[var(--accent)]"
                  style={{ width: `${g.routedPct}%`, opacity: idx === 0 ? 0.9 : 0.72 }}
                />
              </motion.div>
            </div>
            <div className="flex items-center justify-between text-[11px] text-[var(--ink-muted)]">
              <span className="tabular">{compactMoney(g.avgRouted, currency)} allocated</span>
              <span className="tabular">{compactMoney(g.avgFree, currency)} free</span>
            </div>
          </div>
        ))}
      </div>
    </motion.section>
  );
}

export function AccountsVsBillersCard({
  details,
  destinations,
  currency,
}: {
  details: PaydayDetail[];
  destinations: Destination[];
  currency: string;
}) {
  const split = useMemo(() => {
    const destMap = new Map(destinations.map((d) => [d.id, d.kind]));
    let accounts = 0;
    let billers = 0;

    for (const detail of details) {
      for (const item of detail.items) {
        if (!item.isDone || effectiveItemAmount(item) <= 0) continue;
        const kind = item.destinationId ? destMap.get(item.destinationId) : undefined;
        if (kind === "ACCOUNT") accounts += effectiveItemAmount(item);
        else if (kind === "BILLER") billers += effectiveItemAmount(item);
      }
    }
    const total = accounts + billers;
    const accPct = total > 0 ? Math.round((accounts / total) * 100) : 0;
    const billPct = total > 0 ? 100 - accPct : 0;
    return { accounts, billers, total, accPct, billPct };
  }, [details, destinations]);

  if (split.total === 0) return null;

  return (
    <motion.section
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.42, delay: 0.14, ease: CALM_EASE }}
      className="surface-card flex flex-col justify-between space-y-4 p-5"
    >
      <div>
        <p className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
          Accounts vs Billers
        </p>
        <p className="mt-1 text-[13px] font-medium text-[var(--ink-secondary)]">
          <span className="tabular font-semibold text-[var(--ink)]">{split.accPct}%</span> went to accounts you keep.
        </p>
      </div>

      <div className="space-y-3">
        <div className="flex h-3 w-full gap-1 overflow-hidden rounded-full">
          {split.accounts > 0 && (
            <motion.div
              initial={{ scaleX: 0 }}
              animate={{ scaleX: 1 }}
              transition={{ duration: 0.55, delay: 0.12, ease: CALM_EASE }}
              style={{ width: `${Math.max(4, split.accPct)}%`, transformOrigin: "left" }}
              className="h-full rounded-full bg-[var(--positive-bar)] opacity-85"
            />
          )}
          {split.billers > 0 && (
            <motion.div
              initial={{ scaleX: 0 }}
              animate={{ scaleX: 1 }}
              transition={{ duration: 0.55, delay: 0.18, ease: CALM_EASE }}
              style={{ width: `${Math.max(4, split.billPct)}%`, transformOrigin: "left" }}
              className="h-full rounded-full bg-[var(--accent)] opacity-88"
            />
          )}
        </div>

        <div className="grid grid-cols-2 gap-3 text-[12px]">
          <div>
            <p className="flex items-center gap-1.5 text-[var(--ink-muted)]">
              <span className="h-2 w-2 rounded-full bg-[var(--positive-bar)] opacity-85" />
              Accounts
            </p>
            <p className="tabular mt-0.5 text-[14px] font-bold text-[var(--ink)]">
              {compactMoney(split.accounts, currency)}
            </p>
            <p className="tabular text-[11px] text-[var(--ink-muted)]">{split.accPct}% of routed</p>
          </div>
          <div>
            <p className="flex items-center gap-1.5 text-[var(--ink-muted)]">
              <span className="h-2 w-2 rounded-full bg-[var(--accent)] opacity-88" />
              Billers
            </p>
            <p className="tabular mt-0.5 text-[14px] font-bold text-[var(--ink)]">
              {compactMoney(split.billers, currency)}
            </p>
            <p className="tabular text-[11px] text-[var(--ink-muted)]">{split.billPct}% of routed</p>
          </div>
        </div>
      </div>
    </motion.section>
  );
}

export function UpcomingReliefCard({
  templates,
  currency,
}: {
  templates: TemplateItem[];
  currency: string;
}) {
  const relief = useMemo(() => {
    const now = new Date();
    const active = templates
      .filter(
        (t) =>
          !t.isArchived &&
          t.isActive &&
          (t.installmentCount ?? 0) > 0 &&
          t.installmentsCompleted < (t.installmentCount ?? 0),
      )
      .map((t) => {
        const total = t.installmentCount ?? 1;
        const done = t.installmentsCompleted;
        const left = Math.max(0, total - done);
        const monthly =
          t.defaultAmount !== null
            ? t.installmentPerPayday
              ? t.defaultAmount * 2
              : t.defaultAmount
            : null;
        const monthsLeft = t.installmentPerPayday ? Math.ceil(left / 2) : left;
        const lastPayment = new Date(now.getFullYear(), now.getMonth() + monthsLeft, 1);
        return {
          template: t,
          total,
          done,
          left,
          monthly,
          monthsLeft,
          lastPaymentLabel: lastPayment.toLocaleDateString("en-US", {
            month: "short",
            year: "numeric",
          }),
          remaining: t.defaultAmount !== null ? left * t.defaultAmount : null,
          freeFromLabel: new Date(now.getFullYear(), now.getMonth() + monthsLeft + 1, 1).toLocaleDateString(
            "en-US",
            { month: "long", year: "numeric" },
          ),
        };
      })
      .sort((a, b) => a.left - b.left);
    const soonest = active[0] ?? null;
    return { soonest, others: active.slice(1, 4), extra: Math.max(0, active.length - 4) };
  }, [templates]);

  const { soonest, others, extra } = relief;
  if (!soonest) return null;

  const pipCount = Math.min(12, soonest.total);
  const filledPips = Math.round((soonest.done / soonest.total) * pipCount);
  const facts: Array<{ label: string; value: string }> = [
    { label: "Last payment", value: soonest.lastPaymentLabel },
    {
      label: "Payments left",
      value: `${soonest.left} ${soonest.left === 1 ? "payment" : "payments"}`,
    },
    ...(soonest.remaining !== null
      ? [{ label: "Remaining balance", value: formatMoney(soonest.remaining, currency) }]
      : []),
  ];

  return (
    <motion.section
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.42, delay: 0.18, ease: CALM_EASE }}
      className="surface-card flex h-full flex-col gap-4 p-5"
    >
      <div>
        <p className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
          Upcoming relief
        </p>
        <p className="font-display tabular mt-1 text-[24px] font-bold leading-tight text-[var(--ink)]">
          {soonest.monthly !== null ? `${compactMoney(soonest.monthly, currency)}/mo` : soonest.template.name}
        </p>
        <p className="mt-0.5 text-[12.5px] text-[var(--ink-secondary)]">
          {soonest.monthly !== null
            ? `frees up when ${soonest.template.name} ends.`
            : `${soonest.left} ${soonest.left === 1 ? "payment" : "payments"} left to go.`}
        </p>
      </div>

      <dl className="divide-y divide-[var(--line)] rounded-[14px] bg-[var(--bg-subtle)]/60 px-3.5 text-[12.5px]">
        {facts.map((f) => (
          <div key={f.label} className="flex items-center justify-between gap-3 py-2.5">
            <dt className="text-[var(--ink-muted)]">{f.label}</dt>
            <dd className="tabular font-semibold text-[var(--ink)]">{f.value}</dd>
          </div>
        ))}
      </dl>

      {soonest.monthly !== null && (
        <div className="rounded-[14px] bg-[var(--positive-soft)] px-3.5 py-3">
          <p className="text-[10.5px] font-semibold uppercase tracking-wide text-[var(--positive)]">
            Free from {soonest.freeFromLabel}
          </p>
          <p className="tabular mt-0.5 text-[14px] font-semibold text-[var(--ink)]">
            +{compactMoney(soonest.monthly, currency)}/mo
            <span className="font-normal text-[var(--ink-secondary)]">
              {" "}
              · {compactMoney(soonest.monthly * 12, currency)} a year
            </span>
          </p>
        </div>
      )}

      {others.length > 0 && (
        <div className="space-y-2">
          <p className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
            Also ending
          </p>
          <ul className="space-y-1.5 text-[12.5px]">
            {others.map((o) => (
              <li key={o.template.id} className="flex items-baseline justify-between gap-3">
                <span className="min-w-0 truncate text-[var(--ink-secondary)]">{o.template.name}</span>
                <span className="tabular shrink-0 text-[11.5px] text-[var(--ink-muted)]">
                  {o.lastPaymentLabel}
                  {o.monthly !== null && (
                    <span className="ml-2 font-semibold text-[var(--positive)]">
                      +{compactMoney(o.monthly, currency)}/mo
                    </span>
                  )}
                </span>
              </li>
            ))}
          </ul>
          {extra > 0 && (
            <p className="text-[11px] text-[var(--ink-muted)]">+{extra} more in Payoff timeline</p>
          )}
        </div>
      )}

      <div className="mt-auto space-y-2 pt-1">
        <div className="flex items-center gap-1" aria-hidden="true">
          {Array.from({ length: pipCount }).map((_, idx) => (
            <motion.span
              key={idx}
              initial={{ scale: 0.6, opacity: 0 }}
              animate={{ scale: 1, opacity: 1 }}
              transition={{ duration: 0.25, delay: 0.16 + idx * 0.03 }}
              className={`h-2 flex-1 rounded-full ${
                idx < filledPips ? "bg-[var(--positive-bar)] opacity-85" : "bg-[var(--bg-hover)]"
              }`}
            />
          ))}
        </div>
        <div className="flex items-center justify-between text-[11px] text-[var(--ink-muted)]">
          <span className="tabular">
            {soonest.done} of {soonest.total} paid
          </span>
          <span className="tabular font-semibold text-[var(--ink-secondary)]">
            {soonest.left} left
          </span>
        </div>
      </div>
    </motion.section>
  );
}

export function InstallmentProgressCard({
  templates,
  currency,
}: {
  templates: TemplateItem[];
  currency: string;
}) {
  const installments = useMemo(
    () =>
      templates
        .filter((t) => !t.isArchived && t.isActive && (t.installmentCount ?? 0) > 0)
        .map((t) => {
          const remaining = Math.max(0, (t.installmentCount ?? 0) - t.installmentsCompleted);
          // Same order as Payoff timeline, so rows line up across the Goals row.
          return { t, monthsLeft: t.installmentPerPayday ? Math.ceil(remaining / 2) : remaining };
        })
        .sort((a, b) => a.monthsLeft - b.monthsLeft)
        .map((x) => x.t),
    [templates],
  );

  if (installments.length === 0) return null;

  return (
    <motion.section
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.42, delay: 0.24, ease: CALM_EASE }}
      className="surface-card flex h-full min-w-0 flex-col gap-4 overflow-hidden p-5"
    >
      <div className="flex items-baseline justify-between gap-2">
        <p className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
          Installment progress
        </p>
        <p className="tabular text-[11px] text-[var(--ink-muted)]">
          {installments.length} active
        </p>
      </div>

      <div className="space-y-3.5">
        {installments.map((t, idx) => {
          const total = t.installmentCount ?? 1;
          const done = Math.min(total, t.installmentsCompleted);
          const left = Math.max(0, total - done);
          const pct = Math.round((done / total) * 100);
          const remaining = t.defaultAmount !== null ? left * t.defaultAmount : null;

          return (
            <div key={t.id} className="space-y-1.5">
              <div className="flex items-baseline justify-between gap-3 text-[12.5px]">
                <span className="truncate font-semibold text-[var(--ink)]">{t.name}</span>
                <span className="tabular shrink-0 text-[11.5px] font-semibold text-[var(--ink-secondary)]">
                  {done} of {total} paid
                </span>
              </div>
              <div className="h-2.5 w-full overflow-hidden rounded-full bg-[var(--bg-subtle)]">
                <motion.div
                  initial={{ width: 0 }}
                  animate={{ width: `${Math.max(done > 0 ? 4 : 0, pct)}%` }}
                  transition={{
                    duration: 0.62,
                    delay: 0.16 + idx * 0.06,
                    ease: CALM_EASE,
                  }}
                  className="h-full rounded-full bg-[var(--positive-bar)]"
                  style={{ opacity: left === 0 ? 0.95 : 0.78 }}
                />
              </div>
              <div className="flex items-center justify-between text-[11px] text-[var(--ink-muted)]">
                <span className="tabular">{pct}% complete</span>
                {remaining !== null && left > 0 ? (
                  <span className="tabular">{formatMoney(remaining, currency)} left</span>
                ) : left === 0 ? (
                  <span className="font-semibold text-[var(--positive)]">Paid off</span>
                ) : null}
              </div>
            </div>
          );
        })}
      </div>
    </motion.section>
  );
}


export function RecurringVsOneOffCard({
  details,
  currency,
}: {
  details: PaydayDetail[];
  currency: string;
}) {
  const split = useMemo(() => {
    let recurring = 0;
    let oneOff = 0;
    for (const d of details) {
      for (const item of d.items) {
        if (!item.isDone || effectiveItemAmount(item) <= 0) continue;
        if (item.templateId !== null) recurring += effectiveItemAmount(item);
        else oneOff += effectiveItemAmount(item);
      }
    }
    const total = recurring + oneOff;
    const recPct = total > 0 ? Math.round((recurring / total) * 100) : 0;
    const onePct = total > 0 ? 100 - recPct : 0;
    return { recurring, oneOff, total, recPct, onePct };
  }, [details]);

  if (split.total === 0) return null;

  return (
    <motion.section
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.42, delay: 0.18, ease: CALM_EASE }}
      className="surface-card flex flex-col justify-between space-y-4 p-5"
    >
      <div>
        <p className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
          Recurring vs one-off
        </p>
        <p className="mt-1 text-[13px] font-medium text-[var(--ink-secondary)]">
          <span className="tabular font-semibold text-[var(--ink)]">{split.recPct}%</span> of routed money is predictable.
        </p>
      </div>

      <div className="space-y-3">
        <div className="flex h-3 w-full gap-1 overflow-hidden rounded-full">
          {split.recurring > 0 && (
            <motion.div
              initial={{ scaleX: 0 }}
              animate={{ scaleX: 1 }}
              transition={{ duration: 0.55, delay: 0.12, ease: CALM_EASE }}
              style={{ width: `${Math.max(4, split.recPct)}%`, transformOrigin: "left" }}
              className="h-full rounded-full bg-[var(--accent)] opacity-90"
            />
          )}
          {split.oneOff > 0 && (
            <motion.div
              initial={{ scaleX: 0 }}
              animate={{ scaleX: 1 }}
              transition={{ duration: 0.55, delay: 0.18, ease: CALM_EASE }}
              style={{ width: `${Math.max(4, split.onePct)}%`, transformOrigin: "left" }}
              className="h-full rounded-full bg-[var(--warning)] opacity-80"
            />
          )}
        </div>

        <div className="grid grid-cols-2 gap-3 text-[12px]">
          <div>
            <p className="flex items-center gap-1.5 text-[var(--ink-muted)]">
              <span className="h-2 w-2 rounded-full bg-[var(--accent)] opacity-90" />
              Recurring
            </p>
            <p className="tabular mt-0.5 text-[14px] font-bold text-[var(--ink)]">
              {compactMoney(split.recurring, currency)}
            </p>
          </div>
          <div>
            <p className="flex items-center gap-1.5 text-[var(--ink-muted)]">
              <span className="h-2 w-2 rounded-full bg-[var(--warning)] opacity-80" />
              One-off
            </p>
            <p className="tabular mt-0.5 text-[14px] font-bold text-[var(--ink)]">
              {compactMoney(split.oneOff, currency)}
            </p>
          </div>
        </div>
      </div>
    </motion.section>
  );
}


export function CashFlowForecastCard({
  points,
  details,
  templates,
  settings,
  currency,
}: {
  points: PaydayChartPoint[];
  details: PaydayDetail[];
  templates: TemplateItem[];
  settings: Settings | null;
  currency: string;
}) {
  const [thirteenthChoice, setThirteenthChoice] = useState<
    "off" | "auto" | "full" | "half" | null
  >(null);

  const forecast = useMemo(() => {
    // 1. Historical fallbacks for income and variable bills
    const midHist = points.filter((p) => p.payday.cadence === "MID_MONTH");
    const endHist = points.filter((p) => p.payday.cadence === "MONTH_END");
    const avgAll =
      points.length > 0
        ? Math.round(points.reduce((s, p) => s + p.received, 0) / points.length)
        : 0;
    const avgMid =
      midHist.length > 0
        ? Math.round(midHist.reduce((s, p) => s + p.received, 0) / midHist.length)
        : avgAll;
    const avgEnd =
      endHist.length > 0
        ? Math.round(endHist.reduce((s, p) => s + p.received, 0) / endHist.length)
        : avgAll;

    const monthlyIncome =
      (settings?.midMonthSalary ?? avgMid) + (settings?.monthEndSalary ?? avgEnd);

    // Learn the 13th month pattern from logged slips. Each installment equals the basic pay
    // earned in its period divided by 12, which is one payday of basic pay for a half year.
    const slips = collectThirteenthSlips(details);
    const hasHistory = slips.length > 0;
    const thirteenthMode = thirteenthChoice ?? (hasHistory ? "auto" : "off");
    const plan = planNextThirteenth(slips, collectBasicRows(details));
    const estimate = plan.estimate;
    // Free cash is net, so the forecast uses the estimated net installment when it is knowable.
    const estInstallment = estimate
      ? (estimate.estNet ?? estimate.estGross)
      : Math.round(monthlyIncome / 2);
    const schedule = estimate ? plan.schedule : buildThirteenthSchedule(slips, estInstallment);
    const { latestYear, slotMonths, loggedKeys, loggedLatestYear } = schedule;
    const nextSlot = schedule.nextSlot
      ? { ...schedule.nextSlot, amount: estInstallment }
      : null;

    const estFull13th = monthlyIncome;

    const bonusFor = (year: number, monthIndex: number): number => {
      if (thirteenthMode === "auto") {
        return slotMonths.has(monthIndex) && !loggedKeys.has(`${year}-${monthIndex}`)
          ? estInstallment
          : 0;
      }
      if (thirteenthMode === "full") return monthIndex === 11 ? estFull13th : 0;
      if (thirteenthMode === "half") {
        return monthIndex === 11 || monthIndex === 4 ? Math.round(estFull13th / 2) : 0;
      }
      return 0;
    };

    const itemAvgs = new Map<string, number>();
    const itemCounts = new Map<string, number>();
    for (const d of details) {
      for (const item of d.items) {
        if (!item.isDone || effectiveItemAmount(item) <= 0) continue;
        const k = item.name.trim().toLowerCase();
        itemAvgs.set(k, (itemAvgs.get(k) ?? 0) + effectiveItemAmount(item));
        itemCounts.set(k, (itemCounts.get(k) ?? 0) + 1);
      }
    }

    const activeTemplates = templates.filter((t) => !t.isArchived && t.isActive);
    const now = new Date();
    const months = [1, 2, 3].map((offset) => {
      const dt = new Date(now.getFullYear(), now.getMonth() + offset, 1);
      const monthIndex = dt.getMonth(); // 0 = Jan, 11 = Dec
      const label = dt.toLocaleDateString("en-US", { month: "short", year: "2-digit" });

      const bonus13th = bonusFor(dt.getFullYear(), monthIndex);

      const income = monthlyIncome + bonus13th;
      let bills = 0;

      for (const t of activeTemplates) {
        const unit =
          t.defaultAmount !== null
            ? t.defaultAmount
            : (() => {
                const k = t.name.trim().toLowerCase();
                const c = itemCounts.get(k) ?? 0;
                return c > 0 ? Math.round((itemAvgs.get(k) ?? 0) / c) : 0;
              })();

        if (unit <= 0) continue;

        if ((t.installmentCount ?? 0) > 0) {
          const remaining = Math.max(0, (t.installmentCount ?? 0) - t.installmentsCompleted);
          if (t.installmentPerPayday) {
            const consumedBefore = 2 * (offset - 1);
            const paymentsThisMonth = Math.max(0, Math.min(2, remaining - consumedBefore));
            bills += paymentsThisMonth * unit;
          } else {
            if (offset <= remaining) bills += unit;
          }
        } else {
          bills += unit;
        }
      }

      const free = income - bills;
      return { offset, label, income, bills, free, bonus13th };
    });

    const maxIncome = Math.max(...months.map((m) => Math.max(m.income, m.bills)), 1);
    const totalFree = months.reduce((s, m) => s + m.free, 0);
    return {
      months,
      maxIncome,
      totalFree,
      monthlyIncome,
      hasHistory,
      thirteenthMode,
      estFull13th,
      estInstallment,
      estimate,
      nextSlot,
      loggedLatestYear,
      latestYear,
    };
  }, [points, details, templates, settings, thirteenthChoice]);
  const thirteenthMode = forecast.thirteenthMode;

  if (forecast.monthlyIncome <= 0 && forecast.months.every((m) => m.bills === 0)) return null;

  return (
    <motion.section
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.42, delay: 0.12, ease: CALM_EASE }}
      className="surface-card flex h-full flex-col gap-4 p-5"
    >
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <p className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
            Next 3 months forecast
          </p>
          <p className="font-display tabular mt-0.5 text-[24px] font-bold leading-tight text-[var(--ink)]">
            {forecast.totalFree >= 0
              ? compactMoney(forecast.totalFree, currency)
              : `-${compactMoney(Math.abs(forecast.totalFree), currency)}`}
          </p>
          <p className="text-[12px] text-[var(--ink-muted)]">
            projected free cash from expected salary minus active defaults.
          </p>
        </div>

        <div className="inline-flex items-center rounded-full bg-[var(--bg-subtle)] p-0.5 text-[11px] font-semibold">
          {(forecast.hasHistory
            ? ([
                { id: "off", label: "No 13th" },
                { id: "auto", label: "From my slips" },
              ] as const)
            : ([
                { id: "off", label: "No 13th" },
                { id: "half", label: "1/2" },
                { id: "full", label: "Full" },
              ] as const)
          ).map((opt) => (
              <button
                key={opt.id}
                type="button"
                aria-pressed={thirteenthMode === opt.id}
                onClick={() => setThirteenthChoice(opt.id)}
                className={`rounded-full px-2.5 py-1 transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)] ${
                  thirteenthMode === opt.id
                    ? "bg-[var(--accent)] text-[var(--accent-ink)]"
                    : "text-[var(--ink-secondary)] hover:text-[var(--ink)]"
                }`}
              >
                {opt.label}
              </button>
          ))}
        </div>
      </div>

      <div className="space-y-3">
        {forecast.months.map((m, idx) => {
          const billPct = Math.min(100, Math.round((m.bills / forecast.maxIncome) * 100));
          const freePct = Math.max(0, Math.min(100 - billPct, Math.round((Math.max(0, m.free) / forecast.maxIncome) * 100)));
          return (
            <div key={m.label} className="space-y-1.5">
              <div className="flex items-baseline justify-between gap-2 text-[12.5px]">
                <span className="font-semibold text-[var(--ink)]">
                  {m.label}
                  {m.bonus13th > 0 && (
                    <span className="ml-1.5 text-[10.5px] font-medium text-[var(--positive)]">
                      +{compactMoney(m.bonus13th, currency)} 13th
                    </span>
                  )}
                </span>
                <span className="tabular text-[11.5px] text-[var(--ink-muted)]">
                  {compactMoney(m.bills, currency)} bills ·{" "}
                  <strong className={`font-semibold ${m.free >= 0 ? "text-[var(--positive)]" : "text-[var(--warning)]"}`}>
                    {m.free >= 0 ? `${compactMoney(m.free, currency)} free` : `${compactMoney(Math.abs(m.free), currency)} short`}
                  </strong>
                </span>
              </div>
              <div className="flex h-2.5 w-full gap-1 overflow-hidden rounded-full bg-[var(--bg-subtle)]">
                <motion.div
                  initial={{ width: 0 }}
                  animate={{ width: `${Math.max(m.bills > 0 ? 4 : 0, billPct)}%` }}
                  transition={{ duration: 0.5, delay: 0.1 + idx * 0.06, ease: CALM_EASE }}
                  className="h-full rounded-full bg-[var(--accent)] opacity-85"
                />
                {freePct > 0 && (
                  <motion.div
                    initial={{ width: 0 }}
                    animate={{ width: `${freePct}%` }}
                    transition={{ duration: 0.5, delay: 0.16 + idx * 0.06, ease: CALM_EASE }}
                    className="h-full rounded-full bg-[var(--positive-bar)] opacity-65"
                  />
                )}
              </div>
            </div>
          );
        })}
      </div>

      {thirteenthMode !== "off" && (
        <div className="mt-auto border-t border-[var(--line)] pt-3 text-[11px] text-[var(--ink-muted)]">
          {thirteenthMode === "auto" ? (
            forecast.nextSlot ? (
              <p className="tabular">
                Next 13th month: {forecast.nextSlot.label},{" "}
                <strong className="font-semibold text-[var(--positive)]">
                  +{compactMoney(forecast.nextSlot.amount, currency)}
                </strong>{" "}
                {forecast.estimate?.netBasis === "tax-free"
                  ? "est. (tax-free)"
                  : forecast.estimate?.estNet != null
                    ? "est. net"
                    : "est."}
                {forecast.estimate && forecast.estimate.estNet !== forecast.estimate.estGross && (
                  <>
                    {" "}
                    <span className="whitespace-nowrap">
                      (~{compactMoney(forecast.estimate.estGross, currency)} gross at latest basic)
                    </span>
                  </>
                )}
              </p>
            ) : (
              <p>No 13th month installment left in the next 12 months.</p>
            )
          ) : (
            <p className="tabular">
              Est. {thirteenthMode === "half" ? "1/2 split in May and December" : "December payout"}{" "}
              based on {compactMoney(forecast.estFull13th, currency)}/mo. Log a 13th month slip to
              learn your real schedule.
            </p>
          )}
        </div>
      )}
    </motion.section>
  );
}

