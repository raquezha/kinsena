"use client";

import { Calendar, ChevronLeft, ChevronRight, Lock } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { ResponsiveSheet } from "@/components/responsive-sheet";
import { api, effectiveItemAmount, formatMoney, formatShortDate } from "@/lib/api";
import { buildYearSchedule, formatWeekdayDate, type ScheduleSlot } from "@/lib/pay-calendar";
import type { Holiday, Payday, PaydayDetail, Settings } from "@/lib/types";
import { useLiveSync } from "@/lib/use-live-sync";

function todayIso(): string {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

const WEEKDAY_INITIALS = ["S", "M", "T", "W", "T", "F", "S"] as const;

function buildMonthGrid(year: number, month: number): (number | null)[] {
  const firstWeekday = new Date(year, month - 1, 1).getDay();
  const totalDays = new Date(year, month, 0).getDate();
  const cells: (number | null)[] = Array(firstWeekday).fill(null);
  for (let d = 1; d <= totalDays; d += 1) cells.push(d);
  while (cells.length % 7 !== 0) cells.push(null);
  return cells;
}

function isoFor(year: number, month: number, day: number): string {
  return `${year}-${String(month).padStart(2, "0")}-${String(day).padStart(2, "0")}`;
}

function oneLineSummary(detail: PaydayDetail, currency: string): string | null {
  const s = detail.summary;
  const note = detail.payday.note?.trim();
  const moneyIn = s?.moneyIn ?? detail.incomes.reduce((acc, i) => acc + i.amount, 0);
  const routed =
    s?.routed ??
    detail.items
      .filter((i) => i.isDone)
      .reduce((acc, i) => acc + effectiveItemAmount(i), 0);
  const done = s?.doneCount ?? detail.items.filter((i) => i.isDone).length;
  const total = done + (s?.openCount ?? detail.items.filter((i) => !i.isDone && i.decision !== "SKIPPED").length);

  if (detail.payday.isClosed) {
    const parts: string[] = [];
    if (routed > 0) {
      parts.push(`Routed ${formatMoney(routed, currency)}`);
      if (done > 0) parts.push(`${done} ${done === 1 ? "bill" : "bills"}`);
      if (moneyIn > routed) {
        parts.push(`${formatMoney(moneyIn - routed, currency)} left`);
      }
    } else if (moneyIn > 0) {
      parts.push(`${formatMoney(moneyIn, currency)} in`);
    }
    if (note) parts.unshift(note);
    return parts.length > 0 ? parts.join(" · ") : "Finished payday";
  }

  const parts: string[] = [];
  if (note) parts.push(note);
  if (total > 0) parts.push(`${done}/${total} routed`);
  if (moneyIn > 0) parts.push(`${formatMoney(moneyIn, currency)} in`);
  else if (routed > 0) parts.push(`${formatMoney(routed, currency)} routed`);
  return parts.length > 0 ? parts.join(" · ") : null;
}

interface HoverPreview {
  iso: string;
  x: number;
  y: number;
  slot?: ScheduleSlot;
  detail?: PaydayDetail;
  holidays: Holiday[];
}

type SummaryListMode = "paydays" | "shifted" | "holidays" | null;

export default function CalendarPage() {
  const currentYear = new Date().getFullYear();
  const [year, setYear] = useState(currentYear);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [holidays, setHolidays] = useState<Holiday[]>([]);
  const [paydays, setPaydays] = useState<Payday[]>([]);
  const [detailsById, setDetailsById] = useState<Record<number, PaydayDetail>>({});
  const [selectedDetail, setSelectedDetail] = useState<PaydayDetail | null>(null);
  const [listMode, setListMode] = useState<SummaryListMode>(null);
  const [hoverPreview, setHoverPreview] = useState<HoverPreview | null>(null);
  const hoverTimerRef = useRef<number | null>(null);
  const [loading, setLoading] = useState(true);

  const scheduleHover = useCallback(
    (e: React.MouseEvent<HTMLElement>, data: Omit<HoverPreview, "x" | "y">) => {
      if (hoverTimerRef.current !== null) window.clearTimeout(hoverTimerRef.current);
      const rect = e.currentTarget.getBoundingClientRect();
      const x = rect.left + rect.width / 2;
      const y = rect.top;
      hoverTimerRef.current = window.setTimeout(() => {
        setHoverPreview({ ...data, x, y });
      }, 150);
    },
    [],
  );

  const clearHover = useCallback(() => {
    if (hoverTimerRef.current !== null) {
      window.clearTimeout(hoverTimerRef.current);
      hoverTimerRef.current = null;
    }
    setHoverPreview(null);
  }, []);

  useEffect(() => {
    return () => {
      if (hoverTimerRef.current !== null) window.clearTimeout(hoverTimerRef.current);
    };
  }, []);

  const loadYearDetails = useCallback(async (allPaydays: Payday[], targetYear: number) => {
    const matching = allPaydays.filter(
      (p) =>
        p.scheduledDate.startsWith(`${targetYear}-`) || p.payDate.startsWith(`${targetYear}-`),
    );
    if (matching.length === 0) {
      setDetailsById({});
      return;
    }
    const settled = await Promise.all(
      matching.map((p) =>
        api
          .get<PaydayDetail>(`/api/v1/paydays/${p.id}`)
          .then((d) => [p.id, d] as const)
          .catch(() => null),
      ),
    );
    const map: Record<number, PaydayDetail> = {};
    for (const entry of settled) {
      if (entry) map[entry[0]] = entry[1];
    }
    setDetailsById(map);
  }, []);

  const load = useCallback(
    async (targetYear: number) => {
      try {
        const [s, h, openP, closedP] = await Promise.all([
          api.get<Settings>("/api/v1/settings"),
          api.get<Holiday[]>(`/api/v1/holidays?year=${targetYear}`),
          api.get<Payday[]>("/api/v1/paydays?closed=false"),
          api.get<Payday[]>("/api/v1/paydays?closed=true"),
        ]);
        const all = [...openP, ...closedP];
        setSettings(s);
        setHolidays(h);
        setPaydays(all);
        await loadYearDetails(all, targetYear);
      } finally {
        setLoading(false);
      }
    },
    [loadYearDetails],
  );

  useEffect(() => {
    let alive = true;
    Promise.all([
      api.get<Settings>("/api/v1/settings"),
      api.get<Holiday[]>(`/api/v1/holidays?year=${year}`),
      api.get<Payday[]>("/api/v1/paydays?closed=false"),
      api.get<Payday[]>("/api/v1/paydays?closed=true"),
    ])
      .then(async ([s, h, openP, closedP]) => {
        if (!alive) return;
        const all = [...openP, ...closedP];
        setSettings(s);
        setHolidays(h);
        setPaydays(all);
        const matching = all.filter(
          (p) => p.scheduledDate.startsWith(`${year}-`) || p.payDate.startsWith(`${year}-`),
        );
        const settled = await Promise.all(
          matching.map((p) =>
            api
              .get<PaydayDetail>(`/api/v1/paydays/${p.id}`)
              .then((d) => [p.id, d] as const)
              .catch(() => null),
          ),
        );
        if (!alive) return;
        const map: Record<number, PaydayDetail> = {};
        for (const entry of settled) {
          if (entry) map[entry[0]] = entry[1];
        }
        setDetailsById(map);
      })
      .finally(() => {
        if (alive) setLoading(false);
      });
    return () => {
      alive = false;
    };
  }, [year]);

  useLiveSync(() => void load(year));

  const yearHolidays = useMemo(
    () => holidays.filter((h) => h.date.startsWith(`${year}-`)),
    [holidays, year],
  );

  const holidaysByDate = useMemo(() => {
    const map = new Map<string, Holiday[]>();
    for (const h of yearHolidays) {
      const list = map.get(h.date) ?? [];
      list.push(h);
      map.set(h.date, list);
    }
    return map;
  }, [yearHolidays]);

  const slots = useMemo(() => {
    if (!settings) return [];
    const byDate = new Map<string, { id: number; payDate: string; isClosed: boolean }>();
    for (const p of paydays) {
      byDate.set(p.scheduledDate, { id: p.id, payDate: p.payDate, isClosed: p.isClosed });
    }
    for (const p of paydays) {
      if (!byDate.has(p.payDate)) {
        byDate.set(p.payDate, { id: p.id, payDate: p.payDate, isClosed: p.isClosed });
      }
    }
    return buildYearSchedule(year, settings.payRule, holidays, byDate);
  }, [year, settings, holidays, paydays]);

  const months = useMemo(() => {
    const map = new Map<number, { name: string; items: ScheduleSlot[] }>();
    for (const s of slots) {
      const entry = map.get(s.month) ?? { name: s.monthName, items: [] };
      entry.items.push(s);
      map.set(s.month, entry);
    }
    return Array.from(map.entries());
  }, [slots]);

  const currency = settings?.currency ?? "PHP";
  const shiftedCount = slots.filter((s) => s.shifted).length;
  const openIds = useMemo(() => new Set(paydays.filter((p) => !p.isClosed).map((p) => p.id)), [paydays]);
  const today = todayIso();

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="page-title">
            Calendar
          </h1>
          <p className="mt-1 text-[14px] text-[var(--ink-muted)]">
            Full-year pay schedule with automatic weekend shifts and payday summaries.
          </p>
        </div>

        <div className="flex items-center gap-2">
          {year !== currentYear && (
            <button
              type="button"
              onClick={() => setYear(currentYear)}
              className="h-9 rounded-full border border-[var(--line)] bg-[var(--bg-surface)] px-3.5 text-[12px] font-semibold text-[var(--ink)] hover:bg-[var(--bg-subtle)]"
            >
              This year
            </button>
          )}
          <div className="flex items-center rounded-full border border-[var(--line)] bg-[var(--bg-surface)] p-1">
            <button
              type="button"
              onClick={() => setYear((y) => y - 1)}
              aria-label="Previous year"
              className="flex h-7 w-7 items-center justify-center rounded-full text-[var(--ink-secondary)] hover:bg-[var(--bg-subtle)] hover:text-[var(--ink)]"
            >
              <ChevronLeft className="h-4 w-4" />
            </button>
            <span className="tabular px-3 text-[13px] font-semibold text-[var(--ink)]">
              {year}
            </span>
            <button
              type="button"
              onClick={() => setYear((y) => y + 1)}
              aria-label="Next year"
              className="flex h-7 w-7 items-center justify-center rounded-full text-[var(--ink-secondary)] hover:bg-[var(--bg-subtle)] hover:text-[var(--ink)]"
            >
              <ChevronRight className="h-4 w-4" />
            </button>
          </div>
        </div>
      </div>

      {loading ? (
        <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {[1, 2, 3, 4, 5, 6].map((n) => (
            <div key={n} className="h-32 motion-safe:animate-pulse rounded-[22px] bg-[var(--bg-subtle)]" />
          ))}
        </div>
      ) : (
        <>
          <div className="surface-card overflow-hidden">
            <div className="grid grid-cols-3 divide-x divide-[var(--line)]">
              <button
                type="button"
                onClick={() => setListMode("paydays")}
                className="group px-3.5 py-3.5 text-left transition-colors hover:bg-[var(--bg-subtle)]/60 sm:px-5 sm:py-4"
              >
                <p className="flex items-center justify-between gap-1 text-[10.5px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
                  <span className="flex items-center gap-1.5">
                    <span className="h-2 w-2 rounded-full bg-[var(--positive-bar)]" aria-hidden="true" />
                    Paydays
                  </span>
                  <span className="hidden text-[10px] font-medium normal-case tracking-normal text-[var(--ink-muted)] group-hover:text-[var(--ink)] sm:inline">
                    View list
                  </span>
                </p>
                <p className="font-display tabular mt-1.5 text-[24px] font-bold leading-none text-[var(--ink)] sm:text-[30px]">
                  {slots.length}
                </p>
              </button>
              <button
                type="button"
                onClick={() => setListMode("shifted")}
                className="group px-3.5 py-3.5 text-left transition-colors hover:bg-[var(--bg-subtle)]/60 sm:px-5 sm:py-4"
              >
                <p className="flex items-center justify-between gap-1 text-[10.5px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
                  <span className="flex items-center gap-1.5">
                    <span className="h-2 w-2 rounded-full bg-[var(--warning)]" aria-hidden="true" />
                    Shifted
                  </span>
                  <span className="hidden text-[10px] font-medium normal-case tracking-normal text-[var(--ink-muted)] group-hover:text-[var(--ink)] sm:inline">
                    View list
                  </span>
                </p>
                <p className="font-display tabular mt-1.5 text-[24px] font-bold leading-none text-[var(--ink)] sm:text-[30px]">
                  {shiftedCount}
                </p>
              </button>
              <button
                type="button"
                onClick={() => setListMode("holidays")}
                className="group px-3.5 py-3.5 text-left transition-colors hover:bg-[var(--bg-subtle)]/60 sm:px-5 sm:py-4"
              >
                <p className="flex items-center justify-between gap-1 text-[10.5px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
                  <span className="flex items-center gap-1.5">
                    <span className="h-2 w-2 rounded-full bg-[var(--pastel-sky-ink)]" aria-hidden="true" />
                    Holidays
                  </span>
                  <span className="hidden text-[10px] font-medium normal-case tracking-normal text-[var(--ink-muted)] group-hover:text-[var(--ink)] sm:inline">
                    View list
                  </span>
                </p>
                <p className="font-display tabular mt-1.5 text-[24px] font-bold leading-none text-[var(--ink)] sm:text-[30px]">
                  {yearHolidays.length}
                </p>
              </button>
            </div>

            {slots.length > 0 && (
              <div className="border-t border-[var(--line)] px-4 py-3 sm:px-5">
                <div className="flex items-center gap-1" aria-label={`${year} payday timeline`}>
                  {slots.map((slot) => {
                    const isOpen = slot.paydayId !== null && openIds.has(slot.paydayId);
                    const detail = slot.paydayId !== null ? detailsById[slot.paydayId] : undefined;
                    const colorClass = slot.locked
                      ? "bg-[var(--positive-bar)]"
                      : isOpen
                        ? "bg-[var(--accent)]"
                        : slot.shifted
                          ? "bg-[var(--warning)]"
                          : "bg-[var(--bg-hover)]";
                    const title = `${formatWeekdayDate(slot.payDate)}${slot.locked ? " · Finished" : isOpen ? " · Open" : slot.shifted ? " · Shifted" : ""}`;
                    const slotKey = slot.paydayId !== null ? `p-${slot.paydayId}` : slot.scheduledDate;
                    return detail ? (
                      <button
                        key={slotKey}
                        type="button"
                        title={title}
                        aria-label={title}
                        onClick={() => setSelectedDetail(detail)}
                        className={`h-2.5 flex-1 rounded-full transition-opacity hover:opacity-80 ${colorClass}`}
                      />
                    ) : (
                      <span
                        key={slotKey}
                        title={title}
                        className={`h-2.5 flex-1 rounded-full ${colorClass}`}
                      />
                    );
                  })}
                </div>
                <div className="mt-2.5 flex flex-wrap items-center gap-x-4 gap-y-1 text-[10.5px] font-medium text-[var(--ink-muted)]">
                  <span className="inline-flex items-center gap-1.5">
                    <span className="h-2 w-2 rounded-full bg-[var(--positive-bar)]" aria-hidden="true" />
                    Finished
                  </span>
                  <span className="inline-flex items-center gap-1.5">
                    <span className="h-2 w-2 rounded-full bg-[var(--accent)]" aria-hidden="true" />
                    Open
                  </span>
                  <span className="inline-flex items-center gap-1.5">
                    <span className="h-2 w-2 rounded-full bg-[var(--warning)]" aria-hidden="true" />
                    Shifted
                  </span>
                  <span className="inline-flex items-center gap-1.5">
                    <span className="h-2 w-2 rounded-full bg-[var(--pastel-sky-ink)]" aria-hidden="true" />
                    Holiday
                  </span>
                  <span className="inline-flex items-center gap-1.5">
                    <span className="h-2 w-2 rounded-full bg-[var(--danger)]" aria-hidden="true" />
                    Holiday today
                  </span>
                  <span className="inline-flex items-center gap-1.5">
                    <span className="h-2 w-2 rounded-full ring-1.5 ring-[var(--ink)]" aria-hidden="true" />
                    Today
                  </span>
                </div>
              </div>
            )}
          </div>

          <section className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
            {months.map(([monthNum, group]) => {
              const isCurrentMonth =
                year === currentYear && monthNum === new Date().getMonth() + 1;
              const cells = buildMonthGrid(year, monthNum);
              const slotsByDate = new Map<string, ScheduleSlot>();
              for (const item of group.items) {
                slotsByDate.set(item.payDate, item);
              }
              return (
                <div
                  key={monthNum}
                  className={`surface-card flex flex-col overflow-hidden ${
                    isCurrentMonth ? "ring-2 ring-[var(--accent)]" : ""
                  }`}
                >
                  <div className="flex items-center justify-between border-b border-[var(--line)] px-3.5 py-2">
                    <span className="text-[13px] font-semibold text-[var(--ink)]">
                      {group.name}
                    </span>
                    {isCurrentMonth && (
                      <span className="rounded-full bg-[var(--pastel-mint)] px-2 py-0.5 text-[10px] font-semibold text-[var(--pastel-mint-ink)]">
                        Now
                      </span>
                    )}
                  </div>
                  <div className="px-2.5 pb-2.5 pt-2">
                    <div className="grid grid-cols-7 text-center">
                      {WEEKDAY_INITIALS.map((ch, idx) => (
                        <span
                          key={`${monthNum}-wd-${idx}`}
                          className={`pb-1 text-[10px] font-semibold uppercase tracking-[0.04em] ${
                            idx === 0 || idx === 6
                              ? "text-[var(--ink-muted)]/60"
                              : "text-[var(--ink-muted)]"
                          }`}
                        >
                          {ch}
                        </span>
                      ))}
                      {cells.map((day, idx) => {
                        if (day === null) {
                          return <span key={`${monthNum}-empty-${idx}`} className="h-8" />;
                        }
                        const iso = isoFor(year, monthNum, day);
                        const slot = slotsByDate.get(iso);
                        const dayHolidays = holidaysByDate.get(iso) ?? [];
                        const isToday = iso === today;
                        const isWeekend = idx % 7 === 0 || idx % 7 === 6;
                        const isOpen =
                          slot !== undefined && slot.paydayId !== null && openIds.has(slot.paydayId);
                        const detail =
                          slot !== undefined && slot.paydayId !== null
                            ? detailsById[slot.paydayId]
                            : undefined;
                        const hasHover = slot !== undefined || dayHolidays.length > 0;

                        const isPastHoliday = iso < today;
                        let pillClass = isWeekend
                          ? "text-[var(--ink-muted)]/65"
                          : "text-[var(--ink-secondary)]";
                        if (slot) {
                          if (isOpen) {
                            pillClass =
                              "bg-[var(--accent)] font-bold text-[var(--accent-ink)] shadow-sm";
                          } else if (slot.shifted) {
                            pillClass =
                              "bg-[var(--pastel-butter)] font-semibold text-[var(--pastel-butter-ink)]";
                          } else {
                            pillClass =
                              "bg-[var(--pastel-mint)] font-semibold text-[var(--pastel-mint-ink)]";
                          }
                          if (dayHolidays.length > 0) {
                            pillClass += isToday
                              ? " ring-1.5 ring-[var(--danger)]"
                              : isPastHoliday
                                ? " ring-1.5 ring-[var(--ink-muted)]"
                                : " ring-1.5 ring-[var(--pastel-sky-ink)]/60";
                          }
                        } else if (dayHolidays.length > 0) {
                          pillClass = isToday
                            ? "bg-[var(--danger-soft)] font-bold text-[var(--danger)]"
                            : isPastHoliday
                              ? "bg-[var(--bg-subtle)] font-medium text-[var(--ink-muted)]"
                              : "bg-[var(--pastel-sky)] font-semibold text-[var(--pastel-sky-ink)]";
                        }
                        if (isToday) {
                          pillClass += " ring-1.5 ring-[var(--ink)] font-bold";
                        }

                        const inner = (
                          <span
                            className={`tabular flex h-6 w-6 items-center justify-center rounded-full text-[11px] leading-none transition-transform ${pillClass} ${
                              detail ? "group-hover:scale-105" : ""
                            }`}
                          >
                            {day}
                          </span>
                        );

                        return detail ? (
                          <button
                            key={iso}
                            type="button"
                            aria-label={`${formatWeekdayDate(iso)}${detail.payday.title ? `, ${detail.payday.title}` : ""}`}
                            onClick={() => {
                              clearHover();
                              setSelectedDetail(detail);
                            }}
                            onMouseEnter={(e) =>
                              scheduleHover(e, { iso, slot, detail, holidays: dayHolidays })
                            }
                            onMouseLeave={clearHover}
                            className="group flex h-7 items-center justify-center focus:outline-none"
                          >
                            {inner}
                          </button>
                        ) : hasHover ? (
                          <span
                            key={iso}
                            onMouseEnter={(e) =>
                              scheduleHover(e, { iso, slot, holidays: dayHolidays })
                            }
                            onMouseLeave={clearHover}
                            className="flex h-7 cursor-default items-center justify-center"
                          >
                            {inner}
                          </span>
                        ) : (
                          <span
                            key={iso}
                            className="flex h-7 items-center justify-center"
                          >
                            {inner}
                          </span>
                        );
                      })}
                    </div>
                  </div>
                </div>
              );
            })}
          </section>

          {hoverPreview && (
            <div
              role="tooltip"
              style={{
                left: `${hoverPreview.x}px`,
                top: `${Math.max(12, hoverPreview.y - 10)}px`,
              }}
              className="pointer-events-none fixed z-50 w-56 -translate-x-1/2 -translate-y-full rounded-[14px] border border-[var(--line)] bg-[var(--bg-surface)] px-3.5 py-2.5 shadow-lg"
            >
              <div className="flex items-center justify-between gap-2">
                <span className="tabular text-[12.5px] font-semibold text-[var(--ink)]">
                  {formatWeekdayDate(hoverPreview.iso)}
                </span>
                {hoverPreview.slot && (
                  <div className="flex items-center gap-1">
                    {hoverPreview.slot.locked && (
                      <Lock className="h-3 w-3 text-[var(--ink-muted)]" aria-hidden="true" />
                    )}
                    {hoverPreview.slot.paydayId !== null && openIds.has(hoverPreview.slot.paydayId) ? (
                      <span className="rounded-full bg-[var(--pastel-mint)] px-1.5 py-0.5 text-[9.5px] font-semibold text-[var(--pastel-mint-ink)]">
                        Open
                      </span>
                    ) : hoverPreview.slot.shifted ? (
                      <span className="rounded-full bg-[var(--pastel-butter)] px-1.5 py-0.5 text-[9.5px] font-semibold text-[var(--pastel-butter-ink)]">
                        Shifted
                      </span>
                    ) : null}
                  </div>
                )}
              </div>
              {hoverPreview.slot?.extra && hoverPreview.detail && (
                <p className="mt-0.5 text-[11px] font-medium text-[var(--ink-secondary)]">
                  {hoverPreview.detail.payday.title}
                </p>
              )}
              {hoverPreview.detail && (() => {
                const line = oneLineSummary(hoverPreview.detail, currency);
                return line ? (
                  <p className="tabular mt-1 text-[11.5px] font-medium leading-snug text-[var(--positive)]">
                    {line}
                  </p>
                ) : null;
              })()}
              {hoverPreview.slot?.reason && (
                <p className="mt-0.5 text-[10.5px] leading-snug text-[var(--ink-muted)]">
                  {hoverPreview.slot.reason}
                </p>
              )}
              {hoverPreview.holidays.length > 0 && (
                <p className="mt-1 flex items-center gap-1.5 text-[10.5px] font-medium text-[var(--ink-secondary)]">
                  <span
                    className={`h-1.5 w-1.5 shrink-0 rounded-full ${
                      hoverPreview.iso === today
                        ? "bg-[var(--danger)]"
                        : hoverPreview.iso < today
                          ? "bg-[var(--ink-muted)]"
                          : "bg-[var(--pastel-sky-ink)]"
                    }`}
                    aria-hidden="true"
                  />
                  <span className="truncate">
                    {hoverPreview.holidays.map((h) => h.name).join(", ")}
                  </span>
                </p>
              )}
              {hoverPreview.detail && (
                <p className="mt-1 text-[10px] text-[var(--ink-muted)]">
                  Click for full breakdown
                </p>
              )}
            </div>
          )}

        </>
      )}

      <ResponsiveSheet
        open={listMode !== null}
        onOpenChange={(open) => !open && setListMode(null)}
        mobileFullHeight={listMode === "paydays"}
        title={
          listMode === "holidays"
            ? `Holidays in ${year}`
            : listMode === "shifted"
              ? `Shifted paydays in ${year}`
              : `Paydays in ${year}`
        }
        description={
          listMode === "holidays"
            ? `${yearHolidays.length} ${yearHolidays.length === 1 ? "holiday" : "holidays"} scheduled`
            : listMode === "shifted"
              ? `${shiftedCount} ${shiftedCount === 1 ? "payday" : "paydays"} moved from original date`
              : `${slots.length} ${slots.length === 1 ? "payday" : "paydays"} in ${year}`
        }
      >
        {listMode === "holidays" ? (
          yearHolidays.length === 0 ? (
            <div className="flex flex-col items-center gap-2 px-5 py-8 text-center">
              <div className="mb-1 flex h-11 w-11 items-center justify-center rounded-full bg-[var(--bg-subtle)] text-[var(--ink-muted)]">
                <Calendar className="h-5 w-5" strokeWidth={1.9} />
              </div>
              <p className="text-[14px] font-semibold text-[var(--ink)]">No holidays for {year}</p>
              <p className="text-[13px] text-[var(--ink-muted)]">
                Add custom local holidays in Settings.
              </p>
            </div>
          ) : (
            <div className="divide-y divide-[var(--line)] rounded-[14px] border border-[var(--line)]">
              {yearHolidays.map((h) => (
                <div
                  key={`${h.id}-${h.date}`}
                  className="flex items-center justify-between gap-3 px-3.5 py-2.5"
                >
                  <div className="flex min-w-0 items-center gap-2.5">
                    <span
                      className={`h-2 w-2 shrink-0 rounded-full ${
                        h.date === today
                          ? "bg-[var(--danger)]"
                          : h.date < today
                            ? "bg-[var(--ink-muted)]"
                            : "bg-[var(--pastel-sky-ink)]"
                      }`}
                      aria-hidden="true"
                    />
                    <div className="min-w-0">
                      <p className="truncate text-[13px] font-medium text-[var(--ink)]">
                        {h.name}
                      </p>
                      <p className="text-[11px] text-[var(--ink-muted)]">
                        {h.kind === "NATIONAL" ? "National" : "Local"}
                      </p>
                    </div>
                  </div>
                  <span className="tabular shrink-0 text-[12px] font-medium text-[var(--ink-secondary)]">
                    {formatShortDate(h.date)}
                  </span>
                </div>
              ))}
            </div>
          )
        ) : (
          (() => {
            const listSlots = listMode === "shifted" ? slots.filter((s) => s.shifted) : slots;
            if (listSlots.length === 0) {
              return (
                <div className="flex flex-col items-center gap-2 px-5 py-8 text-center">
                  <div className="mb-1 flex h-11 w-11 items-center justify-center rounded-full bg-[var(--bg-subtle)] text-[var(--ink-muted)]">
                    <Calendar className="h-5 w-5" strokeWidth={1.9} />
                  </div>
                  <p className="text-[14px] font-semibold text-[var(--ink)]">
                    {listMode === "shifted" ? `No shifted paydays in ${year}` : `No paydays in ${year}`}
                  </p>
                </div>
              );
            }
            return (
              <div className="divide-y divide-[var(--line)] rounded-[14px] border border-[var(--line)]">
                {listSlots.map((slot) => {
                  const isOpen = slot.paydayId !== null && openIds.has(slot.paydayId);
                  const detail = slot.paydayId !== null ? detailsById[slot.paydayId] : undefined;
                  const summaryLine = detail ? oneLineSummary(detail, currency) : null;
                  const slotKey = slot.paydayId !== null ? `p-${slot.paydayId}` : slot.scheduledDate;
                  const inner = (
                    <>
                      <div className="flex items-center justify-between gap-2">
                        <span className="tabular text-[13.5px] font-semibold text-[var(--ink)]">
                          {formatWeekdayDate(slot.payDate)}
                        </span>
                        <div className="flex items-center gap-1.5">
                          {slot.locked && (
                            <Lock className="h-3 w-3 text-[var(--ink-muted)]" aria-label="Closed payday" />
                          )}
                          {isOpen && (
                            <span className="rounded-full bg-[var(--pastel-mint)] px-2 py-0.5 text-[10px] font-semibold text-[var(--pastel-mint-ink)]">
                              Open
                            </span>
                          )}
                          {!isOpen && slot.shifted && (
                            <span className="rounded-full bg-[var(--pastel-butter)] px-2 py-0.5 text-[10px] font-semibold text-[var(--pastel-butter-ink)]">
                              Shifted
                            </span>
                          )}
                        </div>
                      </div>
                      {slot.extra && detail && (
                        <p className="mt-0.5 truncate text-[11px] font-medium text-[var(--ink-secondary)]">
                          {detail.payday.title}
                        </p>
                      )}
                      {summaryLine && (
                        <p className="tabular mt-0.5 text-[12px] font-medium leading-snug text-[var(--positive)]">
                          {summaryLine}
                        </p>
                      )}
                      {slot.reason && (
                        <p className="mt-0.5 text-[11px] leading-snug text-[var(--ink-muted)]">
                          {slot.reason}
                        </p>
                      )}
                    </>
                  );
                  return detail ? (
                    <button
                      key={slotKey}
                      type="button"
                      onClick={() => {
                        setListMode(null);
                        setSelectedDetail(detail);
                      }}
                      className="block w-full px-3.5 py-2.5 text-left transition-colors hover:bg-[var(--bg-subtle)]/55"
                    >
                      {inner}
                    </button>
                  ) : (
                    <div key={slotKey} className="px-3.5 py-2.5">
                      {inner}
                    </div>
                  );
                })}
              </div>
            );
          })()
        )}
      </ResponsiveSheet>

      <ResponsiveSheet
        open={selectedDetail !== null}
        onOpenChange={(open) => !open && setSelectedDetail(null)}
        title={selectedDetail?.payday.title ?? "Payday summary"}
        description={
          selectedDetail
            ? `${selectedDetail.payday.isClosed ? "Finished" : "Open"} · ${formatShortDate(selectedDetail.payday.payDate)}`
            : undefined
        }
      >
        {selectedDetail && (
          <div className="space-y-4">
            {selectedDetail.payday.note && (
              <p className="rounded-[12px] bg-[var(--bg-subtle)] px-3.5 py-2.5 text-[13px] text-[var(--ink-secondary)]">
                {selectedDetail.payday.note}
              </p>
            )}
            <div className="grid grid-cols-2 gap-3">
              <div className="rounded-[16px] bg-[var(--bg-subtle)] px-4 py-3">
                <p className="text-[10.5px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
                  Money in
                </p>
                <p className="font-display tabular mt-1 text-[20px] font-bold text-[var(--ink)]">
                  {formatMoney(
                    selectedDetail.summary?.moneyIn ??
                      selectedDetail.incomes.reduce((s, i) => s + i.amount, 0),
                    currency,
                  )}
                </p>
              </div>
              <div className="rounded-[16px] bg-[var(--pastel-mint)] px-4 py-3 text-[var(--pastel-mint-ink)]">
                <p className="text-[10.5px] font-semibold uppercase tracking-[0.06em] opacity-70">
                  Routed
                </p>
                <p className="font-display tabular mt-1 text-[20px] font-bold">
                  {formatMoney(
                    selectedDetail.summary?.routed ??
                      selectedDetail.items
                        .filter((i) => i.isDone)
                        .reduce((s, i) => s + effectiveItemAmount(i), 0),
                    currency,
                  )}
                </p>
              </div>
            </div>
            <div className="divide-y divide-[var(--line)] rounded-[14px] border border-[var(--line)]">
              {selectedDetail.items.map((item) => (
                <div
                  key={item.id}
                  className="flex items-center justify-between gap-3 px-3.5 py-2.5 text-[13px]"
                >
                  <span
                    className={
                      item.decision === "SKIPPED"
                        ? "truncate text-[var(--ink-muted)] line-through"
                        : "truncate font-medium text-[var(--ink)]"
                    }
                  >
                    {item.name}
                  </span>
                  <span className="tabular shrink-0 font-semibold text-[var(--ink)]">
                    {item.decision === "SKIPPED"
                      ? "Skipped"
                      : formatMoney(effectiveItemAmount(item), currency)}
                  </span>
                </div>
              ))}
            </div>
          </div>
        )}
      </ResponsiveSheet>
    </div>
  );
}
