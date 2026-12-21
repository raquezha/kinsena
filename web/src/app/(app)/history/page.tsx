"use client";

import { ChevronRight, RotateCcw } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { BrandMark } from "@/components/brand-mark";
import { CategoryIcon } from "@/components/category-icon";
import { ResponsiveSheet } from "@/components/responsive-sheet";
import { api, formatMoney, formatShortDate } from "@/lib/api";
import type { ActivityEvent, Payday, PaydayDetail, Settings } from "@/lib/types";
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
  const [closed, setClosed] = useState<Payday[]>([]);
  const [activity, setActivity] = useState<ActivityEvent[]>([]);
  const [currency, setCurrency] = useState("PHP");
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);

  const [selected, setSelected] = useState<Payday | null>(null);
  const [detail, setDetail] = useState<PaydayDetail | null>(null);
  const [detailLoading, setDetailLoading] = useState(false);

  const load = useCallback(async () => {
    try {
      const [p, a, s] = await Promise.all([
        api.get<Payday[]>("/api/v1/paydays?closed=true"),
        api.get<ActivityEvent[]>("/api/v1/activity"),
        api.get<Settings>("/api/v1/settings"),
      ]);
      setClosed(p);
      setActivity(a.slice(0, 40));
      setCurrency(s.currency);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    let alive = true;
    Promise.all([
      api.get<Payday[]>("/api/v1/paydays?closed=true"),
      api.get<ActivityEvent[]>("/api/v1/activity"),
      api.get<Settings>("/api/v1/settings"),
    ])
      .then(([p, a, s]) => {
        if (!alive) return;
        setClosed(p);
        setActivity(a.slice(0, 40));
        setCurrency(s.currency);
      })
      .finally(() => {
        if (alive) setLoading(false);
      });
    return () => {
      alive = false;
    };
  }, []);

  useLiveSync(() => void load());

  const brandNames = useMemo(
    () => (detail ? detail.items.map((item) => item.name) : []),
    [detail],
  );
  const brandIcons = useBrandIcons(brandNames);

  const totalReceived = useMemo(
    () => closed.reduce((sum, p) => sum + (p.receivedAmount ?? 0), 0),
    [closed],
  );

  async function openDetail(payday: Payday) {
    setSelected(payday);
    setDetail(null);
    setDetailLoading(true);
    try {
      const d = await api.get<PaydayDetail>(`/api/v1/paydays/${payday.id}`);
      setDetail(d);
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

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-[32px] font-bold tracking-tight text-[var(--ink)]">
          History
        </h1>
        <p className="mt-1 text-[14px] text-[var(--ink-muted)]">
          Finished paydays and recent routing activity.
        </p>
      </div>

      {loading ? (
        <div className="h-40 animate-pulse rounded-[22px] bg-[var(--bg-subtle)]" />
      ) : (
        <>
          <div className="surface-card grid grid-cols-3 divide-x divide-[var(--line)] overflow-hidden">
            <div className="px-4 py-4 sm:px-5">
              <p className="flex items-center gap-1.5 text-[10.5px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
                <span className="h-2 w-2 rounded-full bg-[var(--positive-bar)]" aria-hidden="true" />
                Finished
              </p>
              <p className="font-display tabular mt-1.5 text-[26px] font-bold leading-none text-[var(--ink)] sm:text-[30px]">
                {closed.length}
              </p>
            </div>
            <div className="px-4 py-4 sm:px-5">
              <p className="flex items-center gap-1.5 text-[10.5px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
                <span className="h-2 w-2 rounded-full bg-[var(--brand-mint-strong)]" aria-hidden="true" />
                Received
              </p>
              <p className="font-display tabular mt-1.5 truncate text-[19px] font-bold leading-tight text-[var(--ink)] sm:text-[24px]">
                {formatMoney(totalReceived, currency)}
              </p>
            </div>
            <div className="px-4 py-4 sm:px-5">
              <p className="flex items-center gap-1.5 text-[10.5px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
                <span className="h-2 w-2 rounded-full bg-[var(--ink-muted)]" aria-hidden="true" />
                Activity
              </p>
              <p className="font-display tabular mt-1.5 text-[26px] font-bold leading-none text-[var(--ink)] sm:text-[30px]">
                {activity.length}
              </p>
            </div>
          </div>

          <div className="grid gap-6 lg:grid-cols-[1.2fr_1fr]">
            <section className="space-y-3">
              <h2 className="px-1 text-[15px] font-semibold text-[var(--ink)]">
                Finished paydays
              </h2>
              <div className="surface-card divide-y divide-[var(--line)] overflow-hidden">
                {closed.length === 0 ? (
                  <p className="px-5 py-8 text-center text-[14px] text-[var(--ink-muted)]">
                    No finished paydays yet.
                  </p>
                ) : (
                  closed.map((p, idx) => {
                    const monthLabel = new Date(`${p.payDate.slice(0, 10)}T00:00:00`).toLocaleDateString(
                      undefined,
                      { month: "long", year: "numeric" },
                    );
                    const prevLabel =
                      idx > 0
                        ? new Date(`${closed[idx - 1].payDate.slice(0, 10)}T00:00:00`).toLocaleDateString(
                            undefined,
                            { month: "long", year: "numeric" },
                          )
                        : null;
                    return (
                      <div key={p.id}>
                        {monthLabel !== prevLabel && (
                          <div className="bg-[var(--bg-subtle)]/70 px-4 py-1.5 text-[11px] font-semibold uppercase tracking-wide text-[var(--ink-muted)]">
                            {monthLabel}
                          </div>
                        )}
                        <div className="flex items-center justify-between gap-2 px-4 py-3.5 transition hover:bg-[var(--bg-hover)]">
                          <button
                            type="button"
                            onClick={() => void openDetail(p)}
                            className="flex min-w-0 flex-1 items-center justify-between gap-3 text-left"
                          >
                            <div className="min-w-0">
                              <p className="truncate text-[14px] font-semibold text-[var(--ink)]">
                                {p.title}
                              </p>
                              <p className="text-[12px] text-[var(--ink-muted)]">
                                Paid {formatShortDate(p.payDate)}
                              </p>
                            </div>
                            <div className="flex items-center gap-2">
                              <span className="tabular text-[14px] font-semibold text-[var(--ink)]">
                                {p.receivedAmount !== null
                                  ? formatMoney(p.receivedAmount, currency)
                                  : "None"}
                              </span>
                              <ChevronRight className="h-4 w-4 text-[var(--ink-muted)]" />
                            </div>
                          </button>
                          {idx === 0 && (
                            <button
                              type="button"
                              disabled={busy}
                              onClick={() => void reopen(p.id)}
                              aria-label={`Reopen ${p.title}`}
                              title="Reopen latest payday"
                              className="flex h-8 w-8 shrink-0 items-center justify-center rounded-full bg-[var(--bg-subtle)] text-[var(--ink-secondary)] hover:bg-[var(--pastel-butter)] hover:text-[var(--pastel-butter-ink)]"
                            >
                              <RotateCcw className="h-3.5 w-3.5" strokeWidth={2} />
                            </button>
                          )}
                        </div>
                      </div>
                    );
                  })
                )}
              </div>
            </section>

            <section className="space-y-3">
              <h2 className="px-1 text-[15px] font-semibold text-[var(--ink)]">
                Recent activity
              </h2>
              <div className="surface-card max-h-[520px] divide-y divide-[var(--line)] overflow-y-auto">
                {activity.length === 0 ? (
                  <p className="px-5 py-8 text-center text-[14px] text-[var(--ink-muted)]">
                    No activity recorded yet.
                  </p>
                ) : (
                  activity.map((ev) => (
                    <div key={ev.id} className="px-4 py-3">
                      <p className="text-[13px] font-medium leading-snug text-[var(--ink)]">
                        {ev.summary}
                      </p>
                      <div className="mt-1 flex items-center justify-between gap-2">
                        <span className="rounded-full bg-[var(--bg-subtle)] px-2 py-0.5 text-[10px] font-semibold capitalize text-[var(--ink-secondary)]">
                          {ev.action}
                        </span>
                        <span className="tabular text-[11px] text-[var(--ink-muted)]">
                          {formatEventTime(ev.createdAt)}
                        </span>
                      </div>
                    </div>
                  ))
                )}
              </div>
            </section>
          </div>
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
            <div className="h-14 animate-pulse rounded-[16px] bg-[var(--bg-subtle)]" />
            <div className="h-14 animate-pulse rounded-[16px] bg-[var(--bg-subtle)]" />
          </div>
        ) : (
          <div className="space-y-5">
            <div className="grid grid-cols-2 gap-3">
              <div className="rounded-[16px] bg-[var(--pastel-mint)] px-4 py-3 text-[var(--pastel-mint-ink)]">
                <p className="text-[11px] font-semibold uppercase tracking-wide opacity-70">
                  Money in
                </p>
                <p className="tabular mt-0.5 text-[18px] font-bold">
                  {formatMoney(
                    detail.incomes.reduce((s, i) => s + i.amount, 0) ||
                      detail.payday.receivedAmount ||
                      0,
                    currency,
                  )}
                </p>
              </div>
              <div className="rounded-[16px] bg-[var(--pastel-sky)] px-4 py-3 text-[var(--pastel-sky-ink)]">
                <p className="text-[11px] font-semibold uppercase tracking-wide opacity-70">
                  Routed
                </p>
                <p className="tabular mt-0.5 text-[18px] font-bold">
                  {formatMoney(
                    detail.items
                      .filter((i) => i.decision !== "SKIPPED")
                      .reduce((s, i) => s + i.chosenAmount, 0),
                    currency,
                  )}
                </p>
              </div>
            </div>

            {detail.incomes.length > 0 && (
              <div className="space-y-2">
                <p className="text-[12px] font-semibold uppercase tracking-wide text-[var(--ink-muted)]">
                  Incomes
                </p>
                <div className="divide-y divide-[var(--line)] rounded-[16px] border border-[var(--line)]">
                  {detail.incomes.map((inc) => (
                    <div
                      key={inc.id}
                      className="flex items-center justify-between gap-3 px-3.5 py-2.5"
                    >
                      <div className="min-w-0">
                        <p className="truncate text-[13px] font-medium text-[var(--ink)]">
                          {inc.note || (inc.source === "SALARY" ? "Salary" : "Other income")}
                        </p>
                        <p className="text-[11px] text-[var(--ink-muted)]">
                          {formatShortDate(inc.receivedAt)}
                        </p>
                      </div>
                      <span className="tabular text-[13px] font-semibold text-[var(--ink)]">
                        {formatMoney(inc.amount, currency)}
                      </span>
                    </div>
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
                        {(() => {
                          const brand = brandIcons[item.name.trim()];
                          return brand ? (
                            <BrandMark brand={brand} size={30} />
                          ) : (
                            <CategoryIcon name={item.name} className="h-[30px] w-[30px]" />
                          );
                        })()}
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
                          : formatMoney(item.chosenAmount, currency)}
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
    </div>
  );
}
