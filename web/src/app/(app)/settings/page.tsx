"use client";

import * as Switch from "@radix-ui/react-switch";
import { Check, ChevronRight, LogOut, Monitor, Moon, Pencil, Plus, Sun, Trash2, X } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useTheme } from "next-themes";
import Link from "next/link";
import { useRouter } from "next/navigation";
import {
  type FormEvent,
  useCallback,
  useEffect,
  useMemo,
  useState,
  useSyncExternalStore,
} from "react";
import { UserManagement } from "@/components/user-management";
import { PaletteIcon } from "@/components/palette-icon";
import { ResponsiveSheet } from "@/components/responsive-sheet";
import { usePalette } from "@/components/palette-provider";
import { Select } from "@/components/ui-select";
import { api, formatShortDate } from "@/lib/api";
import { PALETTES } from "@/lib/palettes";
import { useSpendingPreference } from "@/lib/spending-pref";
import { setTobyPref, useTobyEnabled } from "@/lib/toby-pref";
import type { Destination, Holiday, PayRule, Settings } from "@/lib/types";
import { cn } from "@/lib/utils";

type SettingsTab = "appearance" | "pay-rule" | "destinations";

const CURRENCIES = ["PHP", "USD", "EUR", "GBP", "SGD", "JPY", "AUD", "CAD"];
const WEEKDAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

function readInitialTab(): SettingsTab {
  if (typeof window === "undefined") return "appearance";
  const param = new URLSearchParams(window.location.search).get("tab");
  if (param === "pay-rule" || param === "destinations" || param === "appearance") {
    return param;
  }
  return "appearance";
}

export default function SettingsPage() {
  const { theme, setTheme } = useTheme();
  const { paletteId, setPaletteId } = usePalette();
  const router = useRouter();
  const mounted = useSyncExternalStore(
    () => () => {},
    () => true,
    () => false,
  );
  const { enabled, setEnabled } = useSpendingPreference();
  const [savingPref, setSavingPref] = useState(false);
  const tobyOn = useTobyEnabled();
  const [tab, setTab] = useState<SettingsTab>(readInitialTab);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [appVersion, setAppVersion] = useState<string | null>(null);
  const [holidays, setHolidays] = useState<Holiday[]>([]);
  const [destinations, setDestinations] = useState<Destination[]>([]);
  const [destFilter, setDestFilter] = useState<"ALL" | "ACCOUNT" | "BILLER">("ALL");
  const [toast, setToast] = useState<string | null>(null);
  const [paletteSheetOpen, setPaletteSheetOpen] = useState(false);

  const [holidayDate, setHolidayDate] = useState("");
  const [holidayName, setHolidayName] = useState("");
  const [destName, setDestName] = useState("");
  const [destKind, setDestKind] = useState<"ACCOUNT" | "BILLER">("ACCOUNT");
  const [editingDestId, setEditingDestId] = useState<number | null>(null);
  const [editDestName, setEditDestName] = useState("");
  const [editDestKind, setEditDestKind] = useState<"ACCOUNT" | "BILLER">("ACCOUNT");

  const activePalette = useMemo(
    () => PALETTES.find((p) => p.id === paletteId) ?? PALETTES[0],
    [paletteId],
  );

  const filteredDestinations = useMemo(() => {
    if (destFilter === "ALL") return destinations;
    return destinations.filter((d) => d.kind === destFilter);
  }, [destinations, destFilter]);

  const accountCount = useMemo(
    () => destinations.filter((d) => d.kind === "ACCOUNT").length,
    [destinations],
  );
  const billerCount = destinations.length - accountCount;

  const notify = useCallback((msg: string) => {
    setToast(msg);
    window.setTimeout(() => setToast((c) => (c === msg ? null : c)), 2200);
  }, []);

  const loadAll = useCallback(async () => {
    const [s, h, d] = await Promise.all([
      api.get<Settings>("/api/v1/settings"),
      api.get<Holiday[]>("/api/v1/holidays"),
      api.get<Destination[]>("/api/v1/destinations"),
    ]);
    setSettings(s);
    setHolidays(h);
    setDestinations(d);
  }, []);

  useEffect(() => {
    let alive = true;
    Promise.all([
      api.get<Settings>("/api/v1/settings"),
      api.get<Holiday[]>("/api/v1/holidays"),
      api.get<Destination[]>("/api/v1/destinations"),
      api.get<{ version?: string }>("/api/v1/health").catch(() => null),
    ]).then(([s, h, d, health]) => {
      if (!alive) return;
      setSettings(s);
      setHolidays(h);
      setDestinations(d);
      if (health?.version) setAppVersion(health.version);
    });
    return () => {
      alive = false;
    };
  }, []);

  async function saveDestination(id: number) {
    if (!editDestName.trim()) return;
    await api.patch(`/api/v1/destinations/${id}`, {
      name: editDestName.trim(),
      kind: editDestKind,
    });
    setEditingDestId(null);
    await loadAll();
    notify("Updated destination");
  }

  async function savePayRule(nextRule: PayRule) {
    if (!settings) return;
    setSettings({ ...settings, payRule: nextRule });
    const updated = await api.patch<Settings>("/api/v1/settings", { payRule: nextRule });
    setSettings(updated);
    notify("Pay rule saved");
  }

  async function changeCurrency(currency: string) {
    if (!settings) return;
    const updated = await api.patch<Settings>("/api/v1/settings", { currency });
    setSettings(updated);
    notify(`Currency set to ${currency}`);
  }

  async function addHoliday(e: FormEvent) {
    e.preventDefault();
    if (!holidayDate || !holidayName.trim()) return;
    await api.post("/api/v1/holidays", {
      date: holidayDate,
      name: holidayName.trim(),
      kind: "LOCAL",
    });
    setHolidayDate("");
    setHolidayName("");
    await loadAll();
    notify("Holiday added");
  }

  async function removeHoliday(id: number) {
    await api.del(`/api/v1/holidays/${id}`);
    await loadAll();
    notify("Holiday removed");
  }

  async function addDestination(e: FormEvent) {
    e.preventDefault();
    if (!destName.trim()) return;
    await api.post("/api/v1/destinations", {
      name: destName.trim(),
      kind: destKind,
    });
    setDestName("");
    await loadAll();
    notify("Destination added");
  }

  async function removeDestination(id: number) {
    await api.del(`/api/v1/destinations/${id}`);
    await loadAll();
    notify("Destination removed");
  }

  async function logout() {
    await api.post("/api/v1/auth/logout");
    router.replace("/login");
  }

  const rule = settings?.payRule;
  const localHolidays = holidays.filter((h) => h.kind === "LOCAL");

  const themeOptions = [
    { value: "system", label: "System", icon: Monitor },
    { value: "light", label: "Light", icon: Sun },
    { value: "dark", label: "Dark", icon: Moon },
  ] as const;

  const tabs: Array<{ id: SettingsTab; label: string }> = [
    { id: "appearance", label: "Appearance" },
    { id: "pay-rule", label: "Pay rule" },
    { id: "destinations", label: "Destinations" },
  ];

  return (
    <div className="mx-auto max-w-[680px] space-y-6 pb-6">
      <div className="space-y-4">
        <div>
          <h1 className="text-[32px] font-bold tracking-tight text-[var(--ink)]">
            Settings
          </h1>
        </div>

        <div className="surface-card flex w-full rounded-full p-1 sm:inline-flex sm:w-auto">
          {tabs.map((item) => {
            const active = tab === item.id;
            return (
              <button
                key={item.id}
                type="button"
                aria-pressed={active}
                onClick={() => setTab(item.id)}
                className={cn(
                  "relative flex-1 whitespace-nowrap rounded-full px-3 py-1.5 text-center text-[13px] font-semibold transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)] sm:flex-none sm:px-5",
                  active
                    ? "text-[var(--accent-ink)]"
                    : "text-[var(--ink-secondary)] hover:text-[var(--ink)]",
                )}
              >
                {active && (
                  <motion.span
                    layoutId="settings-tab-pill"
                    transition={{ type: "spring", stiffness: 380, damping: 32 }}
                    className="absolute inset-0 rounded-full bg-[var(--accent)]"
                  />
                )}
                <span className="relative z-10">{item.label}</span>
              </button>
            );
          })}
        </div>
      </div>

      <AnimatePresence mode="wait">
        {tab === "appearance" && (
          <motion.div
            key="appearance"
            initial={{ opacity: 0, y: 8 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -4 }}
            transition={{ duration: 0.2, ease: [0.22, 1, 0.36, 1] }}
            className="space-y-6"
          >
            <div className="surface-card flex items-center justify-between gap-4 px-5 py-4">
              <div>
                <p className="text-[14px] font-semibold text-[var(--ink)]">Theme</p>
              </div>
              {mounted && (
                <div className="flex items-center gap-0.5 rounded-full bg-[var(--bg-subtle)] p-1">
                  {themeOptions.map(({ value, label, icon: Icon }) => {
                    const active = theme === value;
                    return (
                      <button
                        key={value}
                        type="button"
                        aria-label={label}
                        onClick={() => setTheme(value)}
                        className={cn(
                          "relative flex h-8 w-8 items-center justify-center rounded-full transition-colors",
                          active
                            ? "text-[var(--ink)]"
                            : "text-[var(--ink-muted)] hover:text-[var(--ink)]",
                        )}
                      >
                        {active && (
                          <motion.span
                            layoutId="theme-pill"
                            className="surface-card absolute inset-0 rounded-full"
                            transition={{ type: "spring", stiffness: 460, damping: 34 }}
                          />
                        )}
                        <Icon className="relative z-10 h-4 w-4" strokeWidth={1.9} />
                      </button>
                    );
                  })}
                </div>
              )}
            </div>

            <div className="surface-card divide-y divide-[var(--line)] px-5">
              {[
                { label: "Spending", on: enabled, disabled: savingPref, change: async (value: boolean) => {
                  setSavingPref(true);
                  try {
                    const updated = await api.patch<Settings>("/api/v1/settings", { spendingEnabled: value });
                    setEnabled(updated.spendingEnabled);
                    setSettings(updated);
                  } catch {
                    notify("Couldn’t save Spending preference.");
                  } finally {
                    setSavingPref(false);
                  }
                } },
                { label: "Toby companion", on: mounted && tobyOn, disabled: false, change: setTobyPref },
              ].map(({ label, on, disabled, change }) => (
                <div key={label} className="flex min-h-14 items-center justify-between gap-4">
                  <span className="text-sm font-semibold">{label}</span>
                  <Switch.Root checked={on} disabled={disabled} onCheckedChange={change} aria-label={label}
                    className="relative h-6 w-10 shrink-0 rounded-full bg-[var(--bg-hover)] p-0.5 transition-colors after:absolute after:-inset-2.5 data-[state=checked]:bg-[var(--ink)]">
                    <Switch.Thumb className="block h-5 w-5 rounded-full bg-[var(--bg-surface)] shadow-sm transition-transform data-[state=checked]:translate-x-4" />
                  </Switch.Root>
                </div>
              ))}
            </div>

            <section className="space-y-2.5">
              <h2 className="px-1 text-[15px] font-bold text-[var(--ink)]">
                Color palette{" "}
                <span className="tabular ml-1 font-normal text-[var(--ink-muted)]">
                  {PALETTES.length}
                </span>
              </h2>
              <button
                type="button"
                aria-haspopup="dialog"
                aria-expanded={paletteSheetOpen}
                aria-label={`Color palette: ${activePalette.personality}, ${activePalette.name}`}
                onClick={() => setPaletteSheetOpen(true)}
                className="surface-card flex w-full items-center justify-between gap-3 px-5 py-4 text-left transition-colors hover:bg-[var(--bg-subtle)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)] focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--bg-canvas)]"
              >
                <span className="flex min-w-0 items-center gap-3">
                  <span
                    className="flex h-10 w-10 shrink-0 items-center justify-center rounded-[12px] shadow-xs"
                    style={{ background: activePalette.hero }}
                    aria-hidden="true"
                  >
                    <PaletteIcon
                      name={activePalette.icon}
                      color={activePalette.accent}
                      className="h-6 w-6"
                    />
                  </span>
                  <span className="min-w-0">
                    <span className="block truncate text-[14px] font-bold text-[var(--ink)]">
                      {activePalette.personality}
                    </span>
                    <span className="block truncate text-[12px] text-[var(--ink-muted)]">
                      {activePalette.name}
                    </span>
                  </span>
                </span>
                <span className="flex shrink-0 items-center gap-3">
                  <span className="flex items-center gap-1.5" aria-hidden="true">
                    <span
                      className="h-4 w-4 rounded-full ring-1 ring-inset ring-black/10 dark:ring-white/15"
                      style={{ background: activePalette.hero }}
                    />
                    <span
                      className="h-4 w-4 rounded-full ring-1 ring-inset ring-black/10 dark:ring-white/15"
                      style={{ background: activePalette.accent }}
                    />
                  </span>
                  <ChevronRight
                    className="h-4 w-4 text-[var(--ink-muted)]"
                    strokeWidth={2}
                    aria-hidden="true"
                  />
                </span>
              </button>
            </section>
          </motion.div>
        )}

        {tab === "pay-rule" && (
          <motion.div
            key="pay-rule"
            initial={{ opacity: 0, y: 8 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -4 }}
            transition={{ duration: 0.2, ease: [0.22, 1, 0.36, 1] }}
            className="space-y-6"
          >
            <div className="surface-card flex items-center justify-between gap-4 px-5 py-4">
              <div>
                <p className="text-[14px] font-semibold text-[var(--ink)]">Currency</p>
                <p className="text-[12px] text-[var(--ink-muted)]">
                  Display symbol for amounts
                </p>
              </div>
              <Select
                aria-label="Currency"
                value={settings?.currency ?? "PHP"}
                onChange={(e) => void changeCurrency(e.target.value)}
                wrapperClassName="w-28 shrink-0"
                className="h-10 rounded-[12px] text-[13px] font-semibold"
              >
                {CURRENCIES.map((c) => (
                  <option key={c} value={c}>
                    {c}
                  </option>
                ))}
              </Select>
            </div>

            {rule && (
              <section className="space-y-2.5">
                <div className="flex items-center justify-between gap-2 px-1">
                  <h2 className="text-[15px] font-bold text-[var(--ink)]">Pay rule</h2>
                  <Link
                    href="/calendar"
                    className="text-[13px] font-semibold text-[var(--positive)] hover:underline"
                  >
                    View full-year pay calendar
                  </Link>
                </div>
                <div className="surface-card space-y-5 p-5">
                  <div className="grid grid-cols-2 gap-3">
                    <label className="block">
                      <span className="mb-1.5 block text-[12px] font-medium text-[var(--ink-muted)]">
                        First payday
                      </span>
                      <input
                        type="number"
                        min={1}
                        max={31}
                        value={rule.daysOfMonth[0]}
                        onChange={(e) => {
                          const v = Math.min(31, Math.max(1, Number(e.target.value) || 15));
                          void savePayRule({ ...rule, daysOfMonth: [v, rule.daysOfMonth[1]] });
                        }}
                        className="tabular h-10 w-full rounded-[12px] bg-[var(--bg-subtle)] px-3 text-[14px] font-semibold text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
                      />
                    </label>
                    <label className="block">
                      <span className="mb-1.5 block text-[12px] font-medium text-[var(--ink-muted)]">
                        Second payday
                      </span>
                      <input
                        type="number"
                        min={1}
                        max={31}
                        value={rule.daysOfMonth[1]}
                        onChange={(e) => {
                          const v = Math.min(31, Math.max(1, Number(e.target.value) || 30));
                          void savePayRule({ ...rule, daysOfMonth: [rule.daysOfMonth[0], v] });
                        }}
                        className="tabular h-10 w-full rounded-[12px] bg-[var(--bg-subtle)] px-3 text-[14px] font-semibold text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
                      />
                    </label>
                  </div>

                  <div className="flex items-center justify-between gap-4">
                    <div>
                      <p className="text-[14px] font-semibold text-[var(--ink)]">
                        Shift on non-working days
                      </p>
                      <p className="text-[12px] text-[var(--ink-muted)]">
                        Move payday off weekends and holidays
                      </p>
                    </div>
                    <Switch.Root
                      checked={rule.shiftOnNonWorking}
                      onCheckedChange={(checked) =>
                        void savePayRule({ ...rule, shiftOnNonWorking: checked })
                      }
                      aria-label="Shift on non-working days"
                      className="h-6 w-10 shrink-0 rounded-full bg-[var(--bg-hover)] p-0.5 transition-colors data-[state=checked]:bg-[var(--ink)]"
                    >
                      <Switch.Thumb className="block h-5 w-5 rounded-full bg-[var(--bg-surface)] shadow-sm transition-transform data-[state=checked]:translate-x-4" />
                    </Switch.Root>
                  </div>

                  {rule.shiftOnNonWorking && (
                    <>
                      <div className="grid grid-cols-2 gap-1.5 rounded-full bg-[var(--bg-subtle)] p-1">
                        {(["PREVIOUS", "NEXT"] as const).map((dir) => (
                          <button
                            key={dir}
                            type="button"
                            onClick={() => void savePayRule({ ...rule, shift: dir })}
                            className={cn(
                              "h-9 rounded-full text-[13px] font-semibold transition-colors",
                              rule.shift === dir
                                ? "surface-card text-[var(--ink)]"
                                : "text-[var(--ink-muted)]",
                            )}
                          >
                            {dir === "PREVIOUS" ? "Previous working day" : "Next working day"}
                          </button>
                        ))}
                      </div>

                      <div>
                        <p className="mb-2 text-[12px] font-medium text-[var(--ink-muted)]">
                          Non-working weekdays
                        </p>
                        <div className="grid grid-cols-7 gap-1.5">
                          {WEEKDAYS.map((day, idx) => {
                            const active = rule.weekendDays.includes(idx);
                            return (
                              <button
                                key={day}
                                type="button"
                                onClick={() => {
                                  const next = active
                                    ? rule.weekendDays.filter((d) => d !== idx)
                                    : [...rule.weekendDays, idx].sort();
                                  void savePayRule({ ...rule, weekendDays: next });
                                }}
                                className={cn(
                                  "h-9 rounded-[10px] text-[12px] font-semibold transition-colors",
                                  active
                                    ? "bg-[var(--mint-pill)] text-[var(--ink)]"
                                    : "bg-[var(--bg-subtle)] text-[var(--ink-muted)]",
                                )}
                              >
                                {day}
                              </button>
                            );
                          })}
                        </div>
                      </div>

                      <div className="flex flex-wrap gap-2">
                        <button
                          type="button"
                          onClick={() =>
                            void savePayRule({
                              ...rule,
                              includeNationalHolidays: !rule.includeNationalHolidays,
                            })
                          }
                          className={cn(
                            "rounded-full px-3.5 py-1.5 text-[12px] font-semibold transition-colors",
                            rule.includeNationalHolidays
                              ? "bg-[var(--mint-pill)] text-[var(--ink)]"
                              : "bg-[var(--bg-subtle)] text-[var(--ink-muted)]",
                          )}
                        >
                          National holidays
                        </button>
                        <button
                          type="button"
                          onClick={() =>
                            void savePayRule({
                              ...rule,
                              includeLocalHolidays: !rule.includeLocalHolidays,
                            })
                          }
                          className={cn(
                            "rounded-full px-3.5 py-1.5 text-[12px] font-semibold transition-colors",
                            rule.includeLocalHolidays
                              ? "bg-[var(--mint-pill)] text-[var(--ink)]"
                              : "bg-[var(--bg-subtle)] text-[var(--ink-muted)]",
                          )}
                        >
                          Local holidays
                        </button>
                      </div>
                    </>
                  )}
                </div>
              </section>
            )}

            {rule?.includeLocalHolidays && (
              <section className="space-y-2.5">
                <h2 className="px-1 text-[15px] font-bold text-[var(--ink)]">
                  Local holidays{" "}
                  <span className="tabular ml-1 font-normal text-[var(--ink-muted)]">
                    {localHolidays.length}
                  </span>
                </h2>
                <div className="surface-card space-y-5 p-5">
                  <form onSubmit={addHoliday} className="flex flex-col gap-3 sm:flex-row">
                    <input
                      type="date"
                      required
                      value={holidayDate}
                      onChange={(e) => setHolidayDate(e.target.value)}
                      className="h-11 w-full rounded-[12px] bg-[var(--bg-subtle)] px-3.5 text-[14px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none sm:w-44"
                    />
                    <input
                      required
                      value={holidayName}
                      onChange={(e) => setHolidayName(e.target.value)}
                      placeholder="e.g. Quezon City Day"
                      className="h-11 w-full rounded-[12px] bg-[var(--bg-subtle)] px-3.5 text-[14px] text-[var(--ink)] placeholder:text-[var(--ink-muted)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none sm:flex-1"
                    />
                    <button
                      type="submit"
                      className="flex h-11 shrink-0 items-center justify-center gap-1.5 rounded-full bg-[var(--accent)] px-5 text-[14px] font-semibold text-[var(--accent-ink)]"
                    >
                      <Plus className="h-4 w-4" strokeWidth={2.2} />
                      Add
                    </button>
                  </form>

                  {localHolidays.length === 0 ? (
                    <p className="text-[13px] text-[var(--ink-muted)]">
                      No custom local holidays added. Official Philippine national holidays are automatic.
                    </p>
                  ) : (
                    <div className="divide-y divide-[var(--line)]">
                      {localHolidays.map((h) => (
                        <div key={h.id} className="flex items-center justify-between py-2.5">
                          <div>
                            <p className="text-[13px] font-semibold text-[var(--ink)]">{h.name}</p>
                            <p className="tabular text-[12px] text-[var(--ink-muted)]">
                              {formatShortDate(h.date)}
                            </p>
                          </div>
                          <button
                            type="button"
                            aria-label={`Remove ${h.name}`}
                            onClick={() => void removeHoliday(h.id)}
                            className="flex h-8 w-8 items-center justify-center rounded-full text-[var(--ink-muted)] hover:bg-[var(--danger-soft)] hover:text-[var(--danger)]"
                          >
                            <Trash2 className="h-4 w-4" />
                          </button>
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              </section>
            )}
          </motion.div>
        )}

        {tab === "destinations" && (
          <motion.div
            key="destinations"
            initial={{ opacity: 0, y: 8 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -4 }}
            transition={{ duration: 0.2, ease: [0.22, 1, 0.36, 1] }}
            className="space-y-4"
          >
            <div className="surface-card space-y-5 p-5">
              <form onSubmit={addDestination} className="flex flex-col gap-3 sm:flex-row">
                <input
                  required
                  value={destName}
                  onChange={(e) => setDestName(e.target.value)}
                  placeholder="e.g. BDO Savings or Meralco"
                  className="h-11 w-full rounded-[12px] bg-[var(--bg-subtle)] px-3.5 text-[14px] text-[var(--ink)] placeholder:text-[var(--ink-muted)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none sm:flex-1"
                />
                <Select
                  aria-label="Destination kind"
                  value={destKind}
                  onChange={(e) => setDestKind(e.target.value as "ACCOUNT" | "BILLER")}
                  wrapperClassName="w-full sm:w-36"
                  className="font-medium"
                >
                  <option value="ACCOUNT">Account</option>
                  <option value="BILLER">Biller</option>
                </Select>
                <button
                  type="submit"
                  className="flex h-11 shrink-0 items-center justify-center gap-1.5 rounded-full bg-[var(--accent)] px-5 text-[14px] font-semibold text-[var(--accent-ink)]"
                >
                  <Plus className="h-4 w-4" strokeWidth={2.2} />
                  Add
                </button>
              </form>

              <div className="flex flex-wrap items-center gap-1.5">
                {(
                  [
                    { id: "ALL", label: `All (${destinations.length})` },
                    { id: "ACCOUNT", label: `Accounts (${accountCount})` },
                    { id: "BILLER", label: `Billers (${billerCount})` },
                  ] as const
                ).map((opt) => (
                  <button
                    key={opt.id}
                    type="button"
                    aria-pressed={destFilter === opt.id}
                    onClick={() => setDestFilter(opt.id)}
                    className={cn(
                      "tabular rounded-full px-3 py-1 text-[12px] font-semibold transition-colors",
                      destFilter === opt.id
                        ? "bg-[var(--accent)] text-[var(--accent-ink)]"
                        : "bg-[var(--bg-subtle)] text-[var(--ink-secondary)] hover:text-[var(--ink)]",
                    )}
                  >
                    {opt.label}
                  </button>
                ))}
              </div>

              <div className="divide-y divide-[var(--line)]">
                {filteredDestinations.map((d) =>
                  editingDestId === d.id ? (
                    <div
                      key={d.id}
                      className="flex flex-col gap-2.5 py-3.5 sm:flex-row sm:items-center"
                    >
                      <input
                        value={editDestName}
                        onChange={(e) => setEditDestName(e.target.value)}
                        aria-label="Destination name"
                        className="h-10 w-full rounded-[12px] bg-[var(--bg-subtle)] px-3.5 text-[14px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none sm:flex-1"
                      />
                      <div className="flex items-center gap-2">
                        <Select
                          value={editDestKind}
                          onChange={(e) =>
                            setEditDestKind(e.target.value as "ACCOUNT" | "BILLER")
                          }
                          aria-label="Destination kind"
                          wrapperClassName="flex-1 sm:w-32 sm:flex-none"
                          className="h-10 text-[13px] font-medium"
                        >
                          <option value="ACCOUNT">Account</option>
                          <option value="BILLER">Biller</option>
                        </Select>
                        <button
                          type="button"
                          aria-label="Save destination"
                          onClick={() => void saveDestination(d.id)}
                          className="flex h-9 w-9 shrink-0 items-center justify-center rounded-full bg-[var(--pastel-mint)] text-[var(--pastel-mint-ink)]"
                        >
                          <Check className="h-4 w-4" />
                        </button>
                        <button
                          type="button"
                          aria-label="Cancel edit"
                          onClick={() => setEditingDestId(null)}
                          className="flex h-9 w-9 shrink-0 items-center justify-center rounded-full text-[var(--ink-muted)] hover:bg-[var(--bg-subtle)]"
                        >
                          <X className="h-4 w-4" />
                        </button>
                      </div>
                    </div>
                  ) : (
                    <div key={d.id} className="flex items-center justify-between py-3.5">
                      <div>
                        <p className="text-[13px] font-semibold text-[var(--ink)]">{d.name}</p>
                        <p className="text-[11px] text-[var(--ink-muted)]">
                          {d.kind === "ACCOUNT" ? "Account" : "Biller"}
                        </p>
                      </div>
                      <div className="flex items-center gap-1">
                        <button
                          type="button"
                          aria-label={`Edit ${d.name}`}
                          onClick={() => {
                            setEditingDestId(d.id);
                            setEditDestName(d.name);
                            setEditDestKind(d.kind);
                          }}
                          className="flex h-8 w-8 items-center justify-center rounded-full text-[var(--ink-muted)] hover:bg-[var(--bg-subtle)] hover:text-[var(--ink)]"
                        >
                          <Pencil className="h-3.5 w-3.5" />
                        </button>
                        <button
                          type="button"
                          aria-label={`Remove ${d.name}`}
                          onClick={() => void removeDestination(d.id)}
                          className="flex h-8 w-8 items-center justify-center rounded-full text-[var(--ink-muted)] hover:bg-[var(--danger-soft)] hover:text-[var(--danger)]"
                        >
                          <Trash2 className="h-4 w-4" />
                        </button>
                      </div>
                    </div>
                  ),
                )}
              </div>
            </div>
          </motion.div>
        )}
      </AnimatePresence>

      <ResponsiveSheet
        open={paletteSheetOpen}
        onOpenChange={setPaletteSheetOpen}
        title="Color palette"
        description={`${activePalette.personality} · ${activePalette.name}`}
      >
        <div
          role="group"
          aria-label="Color palettes"
          className="grid grid-cols-6 gap-2.5 p-1 sm:grid-cols-7 sm:gap-3"
        >
          {PALETTES.map((p) => {
            const selected = paletteId === p.id;
            return (
              <button
                key={p.id}
                type="button"
                title={`${p.personality} (${p.name})`}
                aria-label={`${p.personality}, ${p.name}`}
                aria-pressed={selected}
                onClick={() => {
                  setPaletteId(p.id);
                  notify(`Switched to ${p.personality}`);
                }}
                style={{ background: p.hero }}
                className={cn(
                  "group relative flex aspect-square items-center justify-center rounded-[14px] transition-transform hover:scale-[1.06] active:scale-[0.95] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--ink)]",
                  selected
                    ? "scale-[1.05] ring-2 ring-[var(--ink)] ring-offset-2 ring-offset-[var(--bg-surface)]"
                    : "ring-1 ring-inset ring-black/10 dark:ring-white/10",
                )}
              >
                <PaletteIcon
                  name={p.icon}
                  color={p.accent}
                  className="h-[22px] w-[22px] sm:h-6 sm:w-6"
                />
              </button>
            );
          })}
        </div>
      </ResponsiveSheet>

      <UserManagement />

      {/* Always-visible session footer */}
      <div className="surface-card overflow-hidden">
        <button
          type="button"
          onClick={() => void logout()}
          className="flex w-full items-center gap-2.5 px-5 py-4 text-left text-[14px] font-semibold text-[var(--danger)] transition-colors hover:bg-[var(--danger-soft)]"
        >
          <LogOut className="h-4 w-4" strokeWidth={1.9} />
          Log out
        </button>
      </div>

      {appVersion && (
        <p className="tabular pb-2 text-center text-[12px] text-[var(--ink-muted)]">
          Kinsena v{appVersion}
        </p>
      )}

      {toast && (
        <div className="fixed bottom-24 left-1/2 z-50 -translate-x-1/2 whitespace-nowrap rounded-full bg-[var(--ink)] px-4 py-2 text-[13px] font-semibold text-[var(--bg-canvas)] shadow-[var(--shadow-popover)] md:bottom-6">
          {toast}
        </div>
      )}
    </div>
  );
}
