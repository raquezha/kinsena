"use client";

import { build, releases, serverUpdate, webUpdate } from "@/lib/updates";
import { useMotionTiming } from "@/lib/use-motion-timing";

import * as Switch from "@radix-ui/react-switch";
import { Cat, Check, ChevronRight, Contrast, Globe, KeyRound, LogOut, Monitor, Moon, Pencil, Plus, Receipt, RefreshCw, Sun, Trash2, User, Wallet, X } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useTheme } from "next-themes";
import Link from "next/link";
import { useRouter } from "next/navigation";
import {
  type FormEvent,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { PaletteIcon } from "@/components/palette-icon";
import { AmountField } from "@/components/amount-editor";
import { ResponsiveSheet } from "@/components/responsive-sheet";
import { usePalette } from "@/components/palette-provider";
import { Select } from "@/components/ui-select";
import { api, formatCentsInput, formatMoney, formatShortDate } from "@/lib/api";
import { SETTINGS_CURRENCIES as CURRENCIES } from "@/lib/currency";
import { cents } from "@/lib/spending";
import { PALETTES } from "@/lib/palettes";
import { useSpendingPreference } from "@/lib/spending-pref";
import { setTobyPref, useTobyEnabled } from "@/lib/toby-pref";
import type { Destination, Holiday, PayRule, Settings } from "@/lib/types";
import { cn } from "@/lib/utils";

type SettingsTab = "appearance" | "pay-rule" | "destinations" | "account";

const WEEKDAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

function readInitialTab(): SettingsTab {
  if (typeof window === "undefined") return "appearance";
  const param = new URLSearchParams(window.location.search).get("tab");
  if (
    param === "pay-rule" ||
    param === "destinations" ||
    param === "appearance" ||
    param === "account"
  ) {
    return param;
  }
  return "appearance";
}

export default function SettingsPage() {
  const router = useRouter();
  const timing = useMotionTiming();
  const { theme, setTheme } = useTheme();
  const { paletteId, setPaletteId } = usePalette();
  const mounted = useSyncExternalStore(
    () => () => {},
    () => true,
    () => false,
  );
  const { enabled, setEnabled } = useSpendingPreference();
  const [savingPref, setSavingPref] = useState(false);
  const tobyOn = useTobyEnabled();
  const [tab, setTab] = useState<SettingsTab>(readInitialTab);
  const tabStripRef = useRef<HTMLDivElement | null>(null);
  const tabRefs = useRef<Partial<Record<SettingsTab, HTMLButtonElement | null>>>({});

  const ensureTabVisible = useCallback((target: SettingsTab) => {
    const strip = tabStripRef.current;
    const btn = tabRefs.current[target];
    if (!strip || !btn) return;
    const stripRect = strip.getBoundingClientRect();
    const btnRect = btn.getBoundingClientRect();
    const pad = 4;
    if (btnRect.left < stripRect.left + pad) {
      strip.scrollLeft -= stripRect.left + pad - btnRect.left;
    } else if (btnRect.right > stripRect.right - pad) {
      strip.scrollLeft += btnRect.right - (stripRect.right - pad);
    }
  }, []);

  useEffect(() => {
    ensureTabVisible(tab);
    const onResize = () => ensureTabVisible(tab);
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, [tab, ensureTabVisible]);

  useEffect(() => {
    const onSettingsTab = (event: Event) => {
      const next = (event as CustomEvent<string>).detail;
      if (
        next === "pay-rule" ||
        next === "destinations" ||
        next === "appearance" ||
        next === "account"
      ) {
        setTab(next);
      }
    };
    const onPopState = () => {
      setTab(readInitialTab());
    };
    window.addEventListener("kinsena:settings-tab", onSettingsTab);
    window.addEventListener("popstate", onPopState);
    return () => {
      window.removeEventListener("kinsena:settings-tab", onSettingsTab);
      window.removeEventListener("popstate", onPopState);
    };
  }, []);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [owner, setOwner] = useState(false);
  const [checking, setChecking] = useState(false);
  const [webChanged, setWebChanged] = useState<boolean | null>();
  const [release, setRelease] = useState<Awaited<ReturnType<typeof serverUpdate>>>();
  const [checkedAt, setCheckedAt] = useState("");
  const [appVersion, setAppVersion] = useState<string | null>(null);
  const [holidays, setHolidays] = useState<Holiday[]>([]);
  const [destinations, setDestinations] = useState<Destination[]>([]);
  const [destFilter, setDestFilter] = useState<"ALL" | "ACCOUNT" | "BILLER">("ALL");
  const [toast, setToast] = useState<string | null>(null);
  const [paletteSheetOpen, setPaletteSheetOpen] = useState(false);
  const [profileSheetOpen, setProfileSheetOpen] = useState(false);
  const [passwordSheetOpen, setPasswordSheetOpen] = useState(false);

  const [holidayDate, setHolidayDate] = useState("");
  const [holidayFormOpen, setHolidayFormOpen] = useState(false);
  const [holidayName, setHolidayName] = useState("");
  const [destName, setDestName] = useState("");
  const [destKind, setDestKind] = useState<"ACCOUNT" | "BILLER">("ACCOUNT");
  const [editingDestId, setEditingDestId] = useState<number | null>(null);
  const [editDestName, setEditDestName] = useState("");
  const [editDestKind, setEditDestKind] = useState<"ACCOUNT" | "BILLER">("ACCOUNT");
  const [editDestOpening, setEditDestOpening] = useState("");
  const [transferFrom, setTransferFrom] = useState("");
  const [transferTo, setTransferTo] = useState("");
  const [transferAmount, setTransferAmount] = useState("");
  const [transferBusy, setTransferBusy] = useState(false);
  const [profileUsername, setProfileUsername] = useState("");
  const [profileDisplay, setProfileDisplay] = useState("");
  const [profileRole, setProfileRole] = useState<string>("");
  const [profileBusy, setProfileBusy] = useState(false);
  const [currentPassword, setCurrentPassword] = useState("");
  const [newPassword, setNewPassword] = useState("");
  const [pwBusy, setPwBusy] = useState(false);
  const [pwStatus, setPwStatus] = useState("");
  const [pwError, setPwError] = useState("");
  const [loggingOut, setLoggingOut] = useState(false);

  async function logout() {
    if (loggingOut) return;
    setLoggingOut(true);
    try {
      await api.post("/api/v1/auth/logout");
    } catch {
      // Redirect even if the logout request fails.
    } finally {
      router.replace("/login");
    }
  }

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
    api.get<{ username: string; displayName: string; role: string }>("/api/v1/profile")
      .then((p) => {
        setProfileUsername(p.username);
        setProfileDisplay(p.displayName);
        setProfileRole(p.role);
      })
      .catch(() => {});
  }, []);

  useEffect(() => {
    let alive = true;
    Promise.all([
      api.get<Settings>("/api/v1/settings"),
      api.get<Holiday[]>("/api/v1/holidays"),
      api.get<Destination[]>("/api/v1/destinations"),
      api.get<{ version?: string }>("/api/v1/health").catch(() => null),
      api.get<{ role: string; username: string; displayName: string }>("/api/v1/profile").catch(() => null),
    ]).then(([s, h, d, health, session]) => {
      if (!alive) return;
      if (session) {
        setOwner(session.role === "admin");
        setProfileRole(session.role);
        setProfileUsername(session.username);
        setProfileDisplay(session.displayName);
      }
      setSettings(s);
      setHolidays(h);
      setDestinations(d);
      if (health?.version) setAppVersion(health.version);
    });
    return () => {
      alive = false;
    };
  }, []);

  async function savePassword(e: FormEvent) {
    e.preventDefault();
    if (pwBusy) return;
    setPwBusy(true);
    setPwError("");
    setPwStatus("");
    try {
      await api.put("/api/v1/profile/password", { currentPassword, newPassword });
      setCurrentPassword("");
      setNewPassword("");
      setPasswordSheetOpen(false);
      setPwStatus("Password updated. Other sessions were signed out.");
      notify("Password updated. Other sessions were signed out.");
    } catch (err) {
      setPwError(err instanceof Error ? err.message : "Could not update password.");
    } finally {
      setPwBusy(false);
    }
  }

  async function checkUpdates() {
    setChecking(true);
    const [changed, latest] = await Promise.all([
      webUpdate().catch(() => null),
      owner ? serverUpdate().catch(() => null) : undefined,
    ]);
    setWebChanged(changed);
    setRelease(latest);
    if (latest) setAppVersion(latest.installed);
    setCheckedAt(new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }));
    setChecking(false);
  }

  async function saveDestination(id: number) {
    if (!editDestName.trim()) return;
    const opening =
      editDestKind === "ACCOUNT" && editDestOpening.trim() !== ""
        ? cents(editDestOpening)
        : undefined;
    if (editDestKind === "ACCOUNT" && editDestOpening.trim() !== "" && opening === null) {
      notify("Enter a valid opening balance");
      return;
    }
    await api.patch(`/api/v1/destinations/${id}`, {
      name: editDestName.trim(),
      kind: editDestKind,
      ...(opening !== undefined ? { openingBalance: opening } : {}),
    });
    setEditingDestId(null);
    await loadAll();
    notify("Updated destination");
  }

  async function recordTransfer(e: FormEvent) {
    e.preventDefault();
    if (transferBusy) return;
    const amt = cents(transferAmount);
    if (!transferFrom || !transferTo || transferFrom === transferTo) {
      notify("Pick two different accounts");
      return;
    }
    if (!amt) {
      notify("Enter a valid transfer amount");
      return;
    }
    setTransferBusy(true);
    try {
      const today = new Date();
      const iso = `${today.getFullYear()}-${String(today.getMonth() + 1).padStart(2, "0")}-${String(today.getDate()).padStart(2, "0")}`;
      await api.post("/api/v1/transactions", {
        type: "TRANSFER",
        amount: amt,
        destinationId: Number(transferFrom),
        toDestinationId: Number(transferTo),
        occurredOn: iso,
      });
      setTransferAmount("");
      await loadAll();
      notify("Transfer recorded");
    } catch (err) {
      notify(err instanceof Error ? err.message : "Could not record transfer");
    } finally {
      setTransferBusy(false);
    }
  }

  async function savePayRule(nextRule: PayRule) {
    if (!settings) return;
    setSettings({ ...settings, payRule: nextRule });
    const updated = await api.patch<Settings>("/api/v1/settings", { payRule: nextRule });
    setSettings(updated);
    notify("Pay schedule saved");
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

  async function saveProfile(e: FormEvent) {
    e.preventDefault();
    if (profileBusy || profileRole === "demo") return;
    setProfileBusy(true);
    try {
      const updated = await api.patch<{ username: string; displayName: string; role: string }>("/api/v1/profile", {
        username: profileUsername.trim(),
        displayName: profileDisplay.trim(),
      });
      setProfileUsername(updated.username);
      setProfileDisplay(updated.displayName);
      setProfileRole(updated.role);
      setProfileSheetOpen(false);
      notify("Profile saved");
    } catch (err) {
      notify(err instanceof Error ? err.message : "Could not save profile");
    } finally {
      setProfileBusy(false);
    }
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
    { id: "pay-rule", label: "Pay schedule" },
    { id: "destinations", label: "Destinations" },
    { id: "account", label: "Account" },
  ];

  return (
    <div className="space-y-6 pb-6">
      <div className="space-y-4">
        <div>
          <h1 className="page-title">
            Settings
          </h1>
        </div>

        <div
          ref={tabStripRef}
          className="surface-card flex max-w-full items-center overflow-x-auto overscroll-x-contain scroll-px-1 rounded-full p-1 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden sm:inline-flex sm:w-auto"
        >
          {tabs.map((item) => {
            const active = tab === item.id;
            return (
              <button
                key={item.id}
                ref={(el) => {
                  tabRefs.current[item.id] = el;
                }}
                type="button"
                aria-pressed={active}
                onClick={() => setTab(item.id)}
                onFocus={() => ensureTabVisible(item.id)}
                className={cn(
                  "relative shrink-0 flex-1 whitespace-nowrap rounded-full px-3 py-1.5 text-center text-[13px] font-semibold transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--accent)] sm:flex-none sm:px-5",
                  active
                    ? "text-[var(--accent-ink)]"
                    : "text-[var(--ink-secondary)] hover:text-[var(--ink)]",
                )}
              >
                {active && (
                  <motion.span
                    layoutId="settings-tab-pill"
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

      <AnimatePresence initial={false}>
        {tab === "appearance" && (
          <motion.div
            key="appearance"
            initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={timing.fade}
            className="space-y-6"
          >
            <div className="divide-y divide-[var(--line)] overflow-hidden rounded-[14px] border border-[var(--line)] bg-[var(--bg-surface)]">
              <div className="flex min-h-[72px] items-center justify-between gap-4 px-5 py-4">
                <span className="flex min-w-0 items-center gap-3">
                  <span
                    className="flex h-10 w-10 shrink-0 items-center justify-center rounded-[10px]"
                    style={{ background: activePalette.hero }}
                    aria-hidden="true"
                  >
                    <Contrast className="h-5 w-5" style={{ color: activePalette.accent }} strokeWidth={1.9} />
                  </span>
                  <span className="min-w-0">
                    <span className="block truncate text-[14px] font-semibold text-[var(--ink)]">
                      Theme
                    </span>
                    <span className="block truncate text-[12.5px] text-[var(--ink-muted)]">
                      {mounted
                        ? theme === "light"
                          ? "Light"
                          : theme === "dark"
                            ? "Dark"
                            : "System"
                        : "System"}
                    </span>
                  </span>
                </span>
                {mounted && (
                  <div className="flex shrink-0 items-center gap-0.5 rounded-full bg-[var(--bg-subtle)] p-1">
                    {themeOptions.map(({ value, label, icon: Icon }) => {
                      const active = theme === value;
                      return (
                        <button
                          key={value}
                          type="button"
                          aria-label={label}
                          title={label}
                          aria-pressed={active}
                          onClick={() => setTheme(value)}
                          className={cn(
                            "relative flex h-8 w-8 items-center justify-center rounded-full transition-colors",
                            active
                              ? "text-[var(--accent)]"
                              : "text-[var(--ink-muted)] hover:text-[var(--ink)]",
                          )}
                        >
                          {active && (
                            <motion.span
                              layoutId="theme-pill"
                              className="absolute inset-0 rounded-full bg-[var(--bg-surface)] shadow-xs"
                              transition={timing.selection}
                            />
                          )}
                          <Icon className="relative z-10 h-4 w-4" strokeWidth={1.9} />
                        </button>
                      );
                    })}
                  </div>
                )}
              </div>

              <button
                type="button"
                aria-haspopup="dialog"
                aria-expanded={paletteSheetOpen}
                aria-label={`Color palette: ${activePalette.personality}, ${activePalette.name}`}
                onClick={() => setPaletteSheetOpen(true)}
                className="flex min-h-[72px] w-full items-center justify-between gap-3 px-5 py-4 text-left transition-colors hover:bg-[var(--bg-subtle)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--accent)]"
              >
                <span className="flex min-w-0 items-center gap-3">
                  <span
                    className="flex h-10 w-10 shrink-0 items-center justify-center rounded-[10px]"
                    style={{ background: activePalette.hero }}
                    aria-hidden="true"
                  >
                    <PaletteIcon
                      name={activePalette.icon}
                      color={activePalette.accent}
                      className="h-5 w-5"
                    />
                  </span>
                  <span className="min-w-0">
                    <span className="block truncate text-[14px] font-semibold text-[var(--ink)]">
                      Color palette
                    </span>
                    <span className="block truncate text-[12.5px] text-[var(--ink-muted)]">
                      {activePalette.personality}
                    </span>
                  </span>
                </span>
                <span className="flex shrink-0 items-center gap-2.5">
                  <span className="flex items-center gap-1.5" aria-hidden="true">
                    <span
                      className="h-3.5 w-3.5 rounded-full ring-1 ring-inset ring-black/10 dark:ring-white/15"
                      style={{ background: activePalette.hero }}
                    />
                    <span
                      className="h-3.5 w-3.5 rounded-full ring-1 ring-inset ring-black/10 dark:ring-white/15"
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
            </div>

            <div className="divide-y divide-[var(--line)] overflow-hidden rounded-[14px] border border-[var(--line)] bg-[var(--bg-surface)]">
              {[
                { label: "Spending", icon: Wallet, on: enabled, disabled: savingPref, change: async (value: boolean) => {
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
                { label: "Toby companion", icon: Cat, on: mounted && tobyOn, disabled: false, change: setTobyPref },
              ].map(({ label, icon: Icon, on, disabled, change }) => (
                <div key={label} className="flex min-h-[68px] items-center justify-between gap-4 px-5 py-3.5">
                  <span className="flex min-w-0 items-center gap-3">
                    <span
                      className="flex h-10 w-10 shrink-0 items-center justify-center rounded-[10px] bg-[var(--bg-subtle)] text-[var(--ink-secondary)]"
                      aria-hidden="true"
                    >
                      <Icon className="h-5 w-5" strokeWidth={1.9} />
                    </span>
                    <span className="text-[14px] font-semibold text-[var(--ink)]">{label}</span>
                  </span>
                  <Switch.Root checked={on} disabled={disabled} onCheckedChange={change} aria-label={label}
                    className="relative h-6 w-10 shrink-0 rounded-full bg-[var(--bg-hover)] p-0.5 transition-colors after:absolute after:-inset-2.5 data-[state=checked]:bg-[var(--ink)]">
                    <Switch.Thumb className="block h-5 w-5 rounded-full bg-[var(--bg-surface)] shadow-sm transition-transform data-[state=checked]:translate-x-4" />
                  </Switch.Root>
                </div>
              ))}
            </div>
          </motion.div>
        )}

        {tab === "pay-rule" && (
          <motion.div
            key="pay-rule"
            initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={timing.fade}
            className="space-y-6"
          >
            <div className="flex items-center justify-between gap-4 rounded-[14px] border border-[var(--line)] bg-[var(--bg-surface)] px-5 py-4">
              <div className="flex min-w-0 items-center gap-3">
                <span
                  className="flex h-10 w-10 shrink-0 items-center justify-center rounded-[10px] bg-[var(--bg-subtle)] text-[var(--ink-secondary)]"
                  aria-hidden="true"
                >
                  <Globe className="h-5 w-5" strokeWidth={1.9} />
                </span>
                <div className="min-w-0">
                  <p className="text-[14px] font-semibold text-[var(--ink)]">Currency</p>
                  <p className="text-[12px] text-[var(--ink-muted)]">
                    Display symbol for amounts
                  </p>
                </div>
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
                  <h2 className="text-[15px] font-bold text-[var(--ink)]">Pay schedule</h2>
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
                                  "h-9 rounded-[10px] text-[12px] font-semibold transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)]",
                                  active
                                    ? "bg-[var(--accent)] text-[var(--accent-ink)]"
                                    : "bg-[var(--bg-subtle)] text-[var(--ink-muted)] hover:text-[var(--ink)]",
                                )}
                              >
                                {day}
                              </button>
                            );
                          })}
                        </div>
                      </div>

                      <div className="divide-y divide-[var(--line)] border-t border-[var(--line)] pt-1">
                        <div className="flex items-center justify-between gap-4 py-3">
                          <div className="min-w-0">
                            <p className="text-[13.5px] font-medium text-[var(--ink)]">National holidays</p>
                            <p className="text-[12px] text-[var(--ink-muted)]">Philippines · Automatic</p>
                          </div>
                          <Switch.Root
                            checked={rule.includeNationalHolidays}
                            onCheckedChange={(checked) =>
                              void savePayRule({ ...rule, includeNationalHolidays: checked })
                            }
                            aria-label="Include national holidays"
                            className="h-6 w-10 shrink-0 rounded-full bg-black/15 p-0.5 transition-colors data-[state=checked]:bg-[var(--accent)] dark:bg-white/15"
                          >
                            <Switch.Thumb className="block h-5 w-5 rounded-full bg-white shadow-sm transition-transform data-[state=checked]:translate-x-4" />
                          </Switch.Root>
                        </div>
                        <div className="flex items-center justify-between gap-4 py-3">
                          <div className="min-w-0">
                            <p className="text-[13.5px] font-medium text-[var(--ink)]">Local holidays</p>
                            <p className="text-[12px] text-[var(--ink-muted)]">
                              {localHolidays.length === 0
                                ? "No custom holidays added"
                                : `${localHolidays.length} custom ${localHolidays.length === 1 ? "holiday" : "holidays"}`}
                            </p>
                          </div>
                          <Switch.Root
                            checked={rule.includeLocalHolidays}
                            onCheckedChange={(checked) =>
                              void savePayRule({ ...rule, includeLocalHolidays: checked })
                            }
                            aria-label="Include local holidays"
                            className="h-6 w-10 shrink-0 rounded-full bg-black/15 p-0.5 transition-colors data-[state=checked]:bg-[var(--accent)] dark:bg-white/15"
                          >
                            <Switch.Thumb className="block h-5 w-5 rounded-full bg-white shadow-sm transition-transform data-[state=checked]:translate-x-4" />
                          </Switch.Root>
                        </div>
                      </div>
                    </>
                  )}
                </div>
              </section>
            )}

            {rule?.includeLocalHolidays && (
              <section className="space-y-2.5">
                <div className="flex items-center justify-between px-1">
                  <h2 className="text-[15px] font-bold text-[var(--ink)]">Local holidays</h2>
                  <button
                    type="button"
                    onClick={() => setHolidayFormOpen((v) => !v)}
                    className="inline-flex h-8 items-center gap-1 rounded-full bg-[var(--bg-subtle)] px-3 text-[12px] font-semibold text-[var(--ink)] hover:bg-[var(--bg-hover)]"
                  >
                    <Plus className="h-3.5 w-3.5" strokeWidth={2.2} />
                    {holidayFormOpen ? "Hide form" : "Add holiday"}
                  </button>
                </div>
                <div className="surface-card space-y-4 p-5">
                  {holidayFormOpen && (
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
                      className="flex h-11 shrink-0 items-center justify-center gap-1.5 rounded-full bg-[var(--accent)] px-5 text-[14px] font-semibold text-[var(--accent-ink)] transition-transform active:scale-[0.98] focus-visible:ring-2 focus-visible:ring-[var(--accent)] focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--bg-surface)] focus-visible:outline-none"
                    >
                      <Plus className="h-4 w-4" strokeWidth={2.2} />
                      Add
                    </button>
                  </form>
                  )}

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
            initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={timing.fade}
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
                  className="flex h-11 shrink-0 items-center justify-center gap-1.5 rounded-full bg-[var(--accent)] px-5 text-[14px] font-semibold text-[var(--accent-ink)] transition-transform active:scale-[0.98] focus-visible:ring-2 focus-visible:ring-[var(--accent)] focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--bg-surface)] focus-visible:outline-none"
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

              {accountCount >= 2 && (
                <form
                  onSubmit={(e) => void recordTransfer(e)}
                  className="flex flex-wrap items-center gap-2 rounded-[14px] bg-[var(--bg-canvas)] p-3"
                >
                  <Select
                    value={transferFrom}
                    onChange={(e) => setTransferFrom(e.target.value)}
                    aria-label="From account"
                    wrapperClassName="min-w-[120px] flex-1"
                    className="h-9 text-[12px] font-medium"
                  >
                    <option value="">From account</option>
                    {destinations
                      .filter((d) => d.kind === "ACCOUNT")
                      .map((d) => (
                        <option key={d.id} value={d.id.toString()}>
                          {d.name}
                        </option>
                      ))}
                  </Select>
                  <Select
                    value={transferTo}
                    onChange={(e) => setTransferTo(e.target.value)}
                    aria-label="To account"
                    wrapperClassName="min-w-[120px] flex-1"
                    className="h-9 text-[12px] font-medium"
                  >
                    <option value="">To account</option>
                    {destinations
                      .filter((d) => d.kind === "ACCOUNT")
                      .map((d) => (
                        <option key={d.id} value={d.id.toString()}>
                          {d.name}
                        </option>
                      ))}
                  </Select>
                  <div className="w-36">
                    <AmountField
                      compact
                      currency={settings?.currency ?? "PHP"}
                      value={transferAmount}
                      onChange={setTransferAmount}
                      placeholder="0.00"
                      label="Transfer amount"
                      subtitle="Account transfer"
                      aria-label="Transfer amount"
                    />
                  </div>
                  <button
                    type="submit"
                    disabled={transferBusy}
                    className="h-9 rounded-full bg-[var(--ink)] px-4 text-[12px] font-semibold text-[var(--bg-canvas)] disabled:opacity-50"
                  >
                    {transferBusy ? "Saving..." : "Transfer"}
                  </button>
                </form>
              )}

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
                        {editDestKind === "ACCOUNT" && (
                          <div className="w-36">
                            <AmountField
                              compact
                              allowEmpty
                              allowZero
                              currency={settings?.currency ?? "PHP"}
                              value={editDestOpening}
                              onChange={setEditDestOpening}
                              placeholder="0.00"
                              label="Opening balance"
                              subtitle={editDestName || "Account"}
                              aria-label="Opening balance"
                            />
                          </div>
                        )}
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
                    <div key={d.id} className="flex items-center justify-between gap-3 py-3.5">
                      <span
                        className="flex h-10 w-10 shrink-0 items-center justify-center rounded-[10px] bg-[var(--bg-subtle)] text-[var(--ink-secondary)]"
                        aria-hidden="true"
                      >
                        {d.kind === "ACCOUNT" ? (
                          <Wallet className="h-[18px] w-[18px]" strokeWidth={1.9} />
                        ) : (
                          <Receipt className="h-[18px] w-[18px]" strokeWidth={1.9} />
                        )}
                      </span>
                      <div className="min-w-0 flex-1">
                        <p className="truncate text-[13px] font-semibold text-[var(--ink)]">{d.name}</p>
                        <p className="text-[11px] text-[var(--ink-muted)]">
                          {d.kind === "ACCOUNT" ? "Account" : "Biller"}
                        </p>
                      </div>
                      {d.kind === "ACCOUNT" && (
                        <div className="shrink-0 text-right">
                          {d.currentBalance !== null && d.currentBalance !== undefined ? (
                            <p className="tabular text-[13px] font-semibold text-[var(--ink)]">
                              {d.currentBalanceCurrency
                                ? formatMoney(d.currentBalance, d.currentBalanceCurrency)
                                : formatCentsInput(d.currentBalance)}
                            </p>
                          ) : (
                            <>
                              {(d.balancesByCurrency ?? []).map((b) => (
                                <p key={b.currency} className="tabular text-[12px] font-semibold text-[var(--ink)]">
                                  {b.currency} {formatMoney(b.balance, b.currency)}
                                </p>
                              ))}
                              {(d.openingBalance ?? 0) !== 0 && (
                                <p className="tabular text-[11px] text-[var(--ink-muted)]">
                                  Opening {formatCentsInput(d.openingBalance ?? 0)} · unconfirmed
                                </p>
                              )}
                              {(d.balancesByCurrency ?? []).length === 0 && (d.openingBalance ?? 0) === 0 && (
                                <p className="tabular text-[13px] font-semibold text-[var(--ink-muted)]">0.00</p>
                              )}
                            </>
                          )}
                        </div>
                      )}
                      <div className="flex items-center gap-1">
                        <button
                          type="button"
                          aria-label={`Edit ${d.name}`}
                          onClick={() => {
                            setEditingDestId(d.id);
                            setEditDestName(d.name);
                            setEditDestKind(d.kind);
                            setEditDestOpening(formatCentsInput(d.openingBalance ?? 0));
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

      {tab === "account" && (
        <motion.div
          key="account"
          initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={timing.fade}
          className="space-y-6"
        >
          {owner && <Link href="/admin" className="flex min-h-12 items-center justify-between rounded-[14px] border border-[var(--line)] bg-[var(--bg-surface)] px-5 py-4 font-semibold transition-colors hover:bg-[var(--bg-subtle)]">Admin <ChevronRight size={18} aria-hidden /></Link>}
          {profileRole && (
            <section aria-label="Account settings" className="divide-y divide-[var(--line)] overflow-hidden rounded-[14px] border border-[var(--line)] bg-[var(--bg-surface)]">
              {profileRole === "demo" ? (
                <div className="flex min-h-[72px] items-center gap-3 px-5 py-4">
                  <span
                    className="flex h-10 w-10 shrink-0 items-center justify-center rounded-[10px] bg-[var(--bg-subtle)] text-[var(--ink-secondary)]"
                    aria-hidden="true"
                  >
                    <User className="h-[18px] w-[18px]" strokeWidth={1.9} />
                  </span>
                  <div className="min-w-0 flex-1">
                    <p className="text-[14px] font-semibold text-[var(--ink)]">Profile</p>
                    <p className="truncate text-[12.5px] text-[var(--ink-muted)]">
                      Demo profile cannot be changed.
                    </p>
                  </div>
                </div>
              ) : (
                <>
                  <button
                    type="button"
                    aria-haspopup="dialog"
                    aria-expanded={profileSheetOpen}
                    onClick={() => setProfileSheetOpen(true)}
                    className="flex min-h-[72px] w-full items-center justify-between gap-3 px-5 py-4 text-left transition-colors hover:bg-[var(--bg-subtle)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--accent)]"
                  >
                    <span className="flex min-w-0 items-center gap-3">
                      <span
                        className="flex h-10 w-10 shrink-0 items-center justify-center rounded-[10px] bg-[var(--bg-subtle)] text-[var(--ink-secondary)]"
                        aria-hidden="true"
                      >
                        <User className="h-[18px] w-[18px]" strokeWidth={1.9} />
                      </span>
                      <span className="min-w-0">
                        <span className="block truncate text-[14px] font-semibold text-[var(--ink)]">
                          Profile
                        </span>
                        <span className="block truncate text-[12.5px] text-[var(--ink-muted)]">
                          {profileDisplay?.trim()
                            ? `${profileDisplay.trim()} · @${profileUsername}`
                            : `@${profileUsername}`}
                        </span>
                      </span>
                    </span>
                    <ChevronRight className="h-4 w-4 shrink-0 text-[var(--ink-muted)]" strokeWidth={2} aria-hidden="true" />
                  </button>

                  <button
                    type="button"
                    aria-haspopup="dialog"
                    aria-expanded={passwordSheetOpen}
                    onClick={() => {
                      setPwError("");
                      setPwStatus("");
                      setPasswordSheetOpen(true);
                    }}
                    className="flex min-h-[72px] w-full items-center justify-between gap-3 px-5 py-4 text-left transition-colors hover:bg-[var(--bg-subtle)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--accent)]"
                  >
                    <span className="flex min-w-0 items-center gap-3">
                      <span
                        className="flex h-10 w-10 shrink-0 items-center justify-center rounded-[10px] bg-[var(--bg-subtle)] text-[var(--ink-secondary)]"
                        aria-hidden="true"
                      >
                        <KeyRound className="h-[18px] w-[18px]" strokeWidth={1.9} />
                      </span>
                      <span className="min-w-0">
                        <span className="block truncate text-[14px] font-semibold text-[var(--ink)]">
                          Change password
                        </span>
                        <span className="block truncate text-[12.5px] text-[var(--ink-muted)]">
                          Update your sign-in password.
                        </span>
                      </span>
                    </span>
                    <ChevronRight className="h-4 w-4 shrink-0 text-[var(--ink-muted)]" strokeWidth={2} aria-hidden="true" />
                  </button>
                </>
              )}
            </section>
          )}

          <ResponsiveSheet
            open={profileSheetOpen}
            onOpenChange={setProfileSheetOpen}
            title="Profile"
            description="Your username is used to sign in."
          >
            <form onSubmit={(e) => void saveProfile(e)} className="space-y-4">
              <label className="block space-y-1.5 text-[13px] font-medium text-[var(--ink-secondary)]">
                <span>Username</span>
                <input
                  required
                  maxLength={64}
                  value={profileUsername}
                  onChange={(e) => setProfileUsername(e.target.value)}
                  className="h-11 w-full rounded-[10px] bg-[var(--bg-subtle)] px-3.5 text-[14px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--accent)] focus:outline-none"
                />
              </label>
              <label className="block space-y-1.5 text-[13px] font-medium text-[var(--ink-secondary)]">
                <span>Display name</span>
                <input
                  maxLength={80}
                  value={profileDisplay}
                  onChange={(e) => setProfileDisplay(e.target.value)}
                  placeholder="Optional"
                  className="h-11 w-full rounded-[10px] bg-[var(--bg-subtle)] px-3.5 text-[14px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--accent)] focus:outline-none"
                />
              </label>
              <div className="flex items-center justify-end gap-2 pt-2">
                <button
                  type="button"
                  onClick={() => setProfileSheetOpen(false)}
                  className="h-10 rounded-[10px] border border-[var(--line)] px-4 text-[14px] font-medium text-[var(--ink-secondary)] transition-colors hover:bg-[var(--bg-subtle)]"
                >
                  Cancel
                </button>
                <button
                  type="submit"
                  disabled={profileBusy}
                  className="h-10 rounded-[10px] bg-[var(--accent)] px-4 text-[14px] font-semibold text-[var(--accent-ink)] disabled:opacity-50"
                >
                  {profileBusy ? "Saving..." : "Save profile"}
                </button>
              </div>
            </form>
          </ResponsiveSheet>

          <ResponsiveSheet
            open={passwordSheetOpen}
            onOpenChange={setPasswordSheetOpen}
            title="Change password"
            description="Minimum 8 characters. Updating your password signs out your other sessions."
          >
            <form onSubmit={(e) => void savePassword(e)} className="space-y-4">
              <label className="block space-y-1.5 text-[13px] font-medium text-[var(--ink-secondary)]">
                <span>Current password</span>
                <input
                  type="password"
                  required
                  autoComplete="current-password"
                  value={currentPassword}
                  onChange={(e) => setCurrentPassword(e.target.value)}
                  className="h-11 w-full rounded-[10px] bg-[var(--bg-subtle)] px-3.5 text-[14px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--accent)] focus:outline-none"
                />
              </label>
              <label className="block space-y-1.5 text-[13px] font-medium text-[var(--ink-secondary)]">
                <span>New password</span>
                <input
                  type="password"
                  required
                  minLength={8}
                  autoComplete="new-password"
                  value={newPassword}
                  onChange={(e) => setNewPassword(e.target.value)}
                  placeholder="At least 8 characters"
                  className="h-11 w-full rounded-[10px] bg-[var(--bg-subtle)] px-3.5 text-[14px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--accent)] focus:outline-none"
                />
              </label>
              {pwError && <p role="alert" className="text-[13px] text-[var(--danger)]">{pwError}</p>}
              {pwStatus && <p role="status" className="text-[13px] text-[var(--positive)]">{pwStatus}</p>}
              <div className="flex items-center justify-end gap-2 pt-2">
                <button
                  type="button"
                  onClick={() => setPasswordSheetOpen(false)}
                  className="h-10 rounded-[10px] border border-[var(--line)] px-4 text-[14px] font-medium text-[var(--ink-secondary)] transition-colors hover:bg-[var(--bg-subtle)]"
                >
                  Cancel
                </button>
                <button
                  type="submit"
                  disabled={pwBusy}
                  className="h-10 rounded-[10px] bg-[var(--accent)] px-4 text-[14px] font-semibold text-[var(--accent-ink)] disabled:opacity-50"
                >
                  {pwBusy ? "Updating..." : "Update password"}
                </button>
              </div>
            </form>
          </ResponsiveSheet>

          <section aria-label="Updates" className="space-y-3 rounded-[14px] border border-[var(--line)] bg-[var(--bg-surface)] px-5 py-4">
            <div className="flex items-center justify-between gap-3">
              <div className="flex min-w-0 items-center gap-3">
                <span
                  className="flex h-10 w-10 shrink-0 items-center justify-center rounded-[10px] bg-[var(--bg-subtle)] text-[var(--ink-secondary)]"
                  aria-hidden="true"
                >
                  <RefreshCw className="h-[18px] w-[18px]" strokeWidth={1.9} />
                </span>
                <div className="min-w-0">
                  <h2 className="text-[14px] font-semibold text-[var(--ink)]">Updates</h2>
                  <p className="text-[12.5px] text-[var(--ink-muted)]">Server {appVersion ? `v${appVersion}` : "unknown"}</p>
                </div>
              </div>
              <button type="button" disabled={checking} onClick={checkUpdates}
                className="min-h-11 rounded-full bg-[var(--bg-subtle)] px-4 text-sm font-semibold transition-colors hover:brightness-95 disabled:opacity-50">
                {checking ? "Checking…" : "Check for updates"}
              </button>
            </div>
            <div role="status" className="space-y-2 text-sm">
              {webChanged === true && (
                <button className="min-h-11 w-full rounded-full bg-[var(--ink)] text-sm font-semibold text-[var(--bg-canvas)] transition-transform active:scale-[0.98] focus-visible:ring-2 focus-visible:ring-[var(--accent)] focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--bg-surface)] focus-visible:outline-none"
                  onClick={() => { if (window.confirm("Reload Kinsena? Unsaved edits will be lost.")) window.location.reload(); }}>
                  Reload updated app
                </button>
              )}
              {webChanged === false && <p>Web app is current</p>}
              {webChanged === null && <p>Web check unavailable</p>}
              {owner && release === null && <p>Release check unavailable</p>}
              {owner && release && (release.order > 0 ? (
                <a className="block underline" href={releases + "/tag/" + release.tag} target="_blank" rel="noreferrer">
                  Server {release.tag} available · Release notes
                </a>
              ) : <p>{release.order === 0 ? "Server is current" : "Server is ahead of the latest release"}</p>)}
            </div>
            <p className="text-xs text-[var(--ink-muted)]">
              {build && `Web ${build.slice(0, 8)}`}{checkedAt ? ` · Checked ${checkedAt}` : owner ? " · Checks GitHub releases" : ""}
            </p>
          </section>

          <section aria-label="Session" className="surface-card p-2">
            <button
              type="button"
              disabled={loggingOut}
              onClick={() => void logout()}
              className="flex min-h-12 w-full items-center gap-3 rounded-[14px] px-3 text-left text-[15px] font-semibold text-[var(--danger)] transition-colors hover:bg-[var(--danger-soft)] active:bg-[var(--danger-soft)] disabled:opacity-50"
            >
              <LogOut className="size-4 shrink-0" strokeWidth={1.9} />
              <span>{loggingOut ? "Logging out..." : "Log out"}</span>
            </button>
          </section>
        </motion.div>
      )}

      {toast && (
        <div className="fixed bottom-24 left-1/2 z-50 -translate-x-1/2 whitespace-nowrap rounded-full bg-[var(--ink)] px-4 py-2 text-[13px] font-semibold text-[var(--bg-canvas)] shadow-[var(--shadow-popover)] md:bottom-6">
          {toast}
        </div>
      )}
    </div>
  );
}
