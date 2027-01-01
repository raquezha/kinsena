"use client";

import * as Switch from "@radix-ui/react-switch";
import { Bookmark, Plus, Trash2 } from "lucide-react";
import { motion } from "motion/react";
import { type FormEvent, useCallback, useEffect, useMemo, useState } from "react";
import { TobySprite } from "@/components/toby-sprite";
import { useTobyEnabled } from "@/lib/toby-pref";
import { CategoryIcon } from "@/components/category-icon";
import { IconPicker } from "@/components/icon-picker";
import { Select } from "@/components/ui-select";
import { Field } from "@/components/form-field";
import { ResponsiveSheet } from "@/components/responsive-sheet";
import { SyncDefaultsButton } from "@/components/sync-defaults-sheet";
import { api, formatCentsInput, formatMoney, formatShortDate } from "@/lib/api";
import { useBrandIcons } from "@/lib/use-brand-icons";
import { useLiveSync } from "@/lib/use-live-sync";
import {
  type Destination,
  FUND_FROM_LABELS,
  type FundFrom,
  type Payday,
  type Settings,
  type TemplateItem,
} from "@/lib/types";
import { cn } from "@/lib/utils";

const FUND_OPTIONS: FundFrom[] = ["BEFORE_DUE", "MID_MONTH", "MONTH_END", "EVERY"];

export default function DefaultsPage() {
  const tobyOn = useTobyEnabled();
  const [templates, setTemplates] = useState<TemplateItem[]>([]);
  const [destinations, setDestinations] = useState<Destination[]>([]);
  const [currency, setCurrency] = useState("PHP");
  const [openPaydays, setOpenPaydays] = useState<Payday[]>([]);
  const [loading, setLoading] = useState(true);

  const [editing, setEditing] = useState<TemplateItem | null>(null);
  const [addOpen, setAddOpen] = useState(false);
  const [name, setName] = useState("");
  const [amount, setAmount] = useState("");
  const [minAmount, setMinAmount] = useState("");
  const [dueDay, setDueDay] = useState("");
  const [fundFrom, setFundFrom] = useState<FundFrom>("EVERY");
  const [destId, setDestId] = useState("");
  const [installmentCount, setInstallmentCount] = useState("");
  const [installmentsCompleted, setInstallmentsCompleted] = useState("");
  const [perPayday, setPerPayday] = useState(false);
  const [iconKey, setIconKey] = useState("");
  const [balanceSnapshot, setBalanceSnapshot] = useState("");
  const [balanceUpdatedAt, setBalanceUpdatedAt] = useState("");
  const [addingDest, setAddingDest] = useState(false);
  const [newDestName, setNewDestName] = useState("");
  const [newDestKind, setNewDestKind] = useState<"ACCOUNT" | "BILLER">("ACCOUNT");
  const [creatingDest, setCreatingDest] = useState(false);
  const [busy, setBusy] = useState(false);
  const [toast, setToast] = useState<string | null>(null);

  const showToast = useCallback((msg: string) => {
    setToast(msg);
    window.setTimeout(() => setToast((cur) => (cur === msg ? null : cur)), 2600);
  }, []);

  const load = useCallback(async () => {
    try {
      const [t, d, s, p] = await Promise.all([
        api.get<TemplateItem[]>("/api/v1/defaults"),
        api.get<Destination[]>("/api/v1/destinations"),
        api.get<Settings>("/api/v1/settings"),
        api.get<Payday[]>("/api/v1/paydays?closed=false"),
      ]);
      setTemplates(t);
      setDestinations(d);
      setCurrency(s.currency);
      setOpenPaydays(p);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  useLiveSync(() => {
    void load();
  });

  const brandNames = useMemo(
    () => [
      ...templates.map((t) => t.name),
      ...destinations.map((d) => d.name),
    ],
    [templates, destinations],
  );
  const brandIcons = useBrandIcons(brandNames);

  function openEdit(t: TemplateItem) {
    setEditing(t);
    setName(t.name);
    setAmount(formatCentsInput(t.defaultAmount));
    setMinAmount(formatCentsInput(t.minimumAmount));
    setDueDay(t.dueDay?.toString() ?? "");
    setFundFrom(t.fundFrom);
    setDestId(t.destinationId?.toString() ?? "");
    setInstallmentCount(t.installmentCount?.toString() ?? "");
    setInstallmentsCompleted(t.installmentsCompleted.toString());
    setPerPayday(t.installmentPerPayday);
    setIconKey(t.icon ?? "");
    setBalanceSnapshot(formatCentsInput(t.balanceSnapshot));
    setBalanceUpdatedAt(t.balanceUpdatedAt ?? "");
    setAddingDest(false);
    setNewDestName("");
  }

  function openAdd() {
    setEditing(null);
    setName("");
    setAmount("");
    setMinAmount("");
    setDueDay("");
    setFundFrom("EVERY");
    setDestId("");
    setInstallmentCount("");
    setInstallmentsCompleted("0");
    setPerPayday(false);
    setIconKey("");
    setBalanceSnapshot("");
    setBalanceUpdatedAt("");
    setAddOpen(true);
  }

  async function saveTemplate(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    const payload = {
      name: name.trim(),
      defaultAmount: amount.trim() || undefined,
      minimumAmount: minAmount.trim() || undefined,
      dueDay: dueDay.trim() ? Number(dueDay) : null,
      fundFrom,
      destinationId: destId ? Number(destId) : null,
      installmentCount: installmentCount.trim() ? Number(installmentCount) : null,
      installmentsCompleted: installmentCount.trim()
        ? Number(installmentsCompleted || 0)
        : 0,
      installmentPerPayday: fundFrom === "EVERY" && installmentCount.trim() !== "" && perPayday,
      icon: iconKey.trim(),
      balanceSnapshot: balanceSnapshot.replace(/,/g, "").trim(),
      balanceUpdatedAt: balanceSnapshot.trim() ? balanceUpdatedAt.trim() : "",
    };
    try {
      if (editing) {
        await api.patch(`/api/v1/defaults/${editing.id}`, payload);
        setEditing(null);
        showToast("Saved item updated");
      } else {
        await api.post("/api/v1/defaults", { ...payload, applyToOpen: true });
        setAddOpen(false);
        showToast("Saved item added");
      }
      await load();
    } finally {
      setBusy(false);
    }
  }

  async function toggleActive(t: TemplateItem) {
    await api.post(`/api/v1/defaults/${t.id}/toggle-active`);
    await load();
  }

  async function archiveTemplate(t: TemplateItem) {
    setBusy(true);
    try {
      await api.del(`/api/v1/defaults/${t.id}`);
      setEditing(null);
      await load();
      showToast(`Removed ${t.name}`);
    } finally {
      setBusy(false);
    }
  }

  const destMap = new Map(destinations.map((d) => [d.id, d.name]));
  const sheetOpen = addOpen || editing !== null;
  const isInstallment = installmentCount.trim() !== "";
  const isEvery = fundFrom === "EVERY";

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="page-title">
            Defaults
          </h1>
          <p className="mt-1 text-[14px] text-[var(--ink-muted)]">
            Starting templates copied into upcoming paydays.
          </p>
        </div>
        <div className="flex items-center gap-2">
          <SyncDefaultsButton
            openPaydays={openPaydays}
            templates={templates}
            destinations={destinations}
            currency={currency}
            onDone={(msg) => {
              showToast(msg);
              void load();
            }}
          />
          <button
            type="button"
            onClick={openAdd}
            className="flex h-10 items-center gap-1.5 rounded-full bg-[var(--brand-mint)] px-4 text-[13px] font-semibold text-[var(--brand-accent-ink)] shadow-xs transition-transform hover:brightness-95 active:scale-95"
          >
            <Plus className="h-4 w-4" strokeWidth={2.5} />
            Add item
          </button>
        </div>
      </div>

      {loading ? (
        <div className="space-y-3">
          <div className="h-24 motion-safe:animate-pulse rounded-[20px] bg-[var(--bg-subtle)]" />
          <div className="h-24 motion-safe:animate-pulse rounded-[20px] bg-[var(--bg-subtle)]" />
        </div>
      ) : templates.length === 0 ? (
        <div className="surface-card flex flex-col items-center gap-2 px-5 py-10 text-center">
          <div className="mb-1 flex h-11 w-11 items-center justify-center rounded-full bg-[var(--bg-subtle)] text-[var(--ink-muted)]">
            <Bookmark className="h-5 w-5" strokeWidth={1.9} />
          </div>
          <p className="text-[14px] font-semibold text-[var(--ink)]">No defaults yet</p>
          <p className="max-w-sm text-[13px] text-[var(--ink-muted)]">
            Add recurring bills, savings, or installments to copy into upcoming paydays.
          </p>
          <button
            type="button"
            onClick={openAdd}
            className="mt-2 inline-flex min-h-10 items-center gap-1.5 rounded-full bg-[var(--brand-mint)] px-4 text-[13px] font-semibold text-[var(--brand-accent-ink)] transition-transform hover:brightness-95 active:scale-95"
          >
            <Plus className="h-4 w-4" strokeWidth={2.3} />
            Add item
          </button>
        </div>
      ) : (
        <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
          {templates.map((t) => {
            const pct =
              t.installmentCount && t.installmentCount > 0
                ? Math.min(100, Math.round((t.installmentsCompleted / t.installmentCount) * 100))
                : null;
            const filledBlocks = pct === null ? 0 : Math.round((pct / 100) * 10);
            const amountLabel =
              t.defaultAmount === null
                ? "Varies"
                : t.fundFrom === "EVERY" && t.installmentPerPayday && t.installmentCount
                  ? `${formatMoney(t.defaultAmount, currency)}/payday`
                  : t.fundFrom === "EVERY"
                    ? `${formatMoney(t.defaultAmount, currency)}/mo`
                    : formatMoney(t.defaultAmount, currency);
            const splitHint =
              t.defaultAmount !== null &&
              t.fundFrom === "EVERY" &&
              !(t.installmentPerPayday && t.installmentCount)
                ? `${formatMoney(Math.round(t.defaultAmount / 2), currency)} each`
                : null;
            const remaining =
              t.installmentCount !== null
                ? Math.max(0, t.installmentCount - t.installmentsCompleted)
                : 0;
            const leftAmount =
              t.installmentCount !== null && t.defaultAmount !== null
                ? remaining * t.defaultAmount
                : null;

            return (
              <motion.div
                key={t.id}
                layout
                className={cn(
                  "surface-card flex min-w-0 flex-col justify-between gap-3.5 p-4 transition-opacity",
                  !t.isActive && "opacity-55",
                )}
              >
                <div className="flex items-start justify-between gap-3">
                  <button
                    type="button"
                    onClick={() => openEdit(t)}
                    className="flex min-w-0 flex-1 items-center gap-3 text-left"
                  >
                    {(() => {
                      const dName = t.destinationId ? destMap.get(t.destinationId) : undefined;
                      const brand = brandIcons[t.name.trim()] ?? (dName ? brandIcons[dName.trim()] : undefined);
                      return <CategoryIcon name={t.name} iconKey={t.icon} brand={brand} />;
                    })()}
                    <div className="min-w-0">
                      <p className="truncate text-[15px] font-bold">
                        {t.name}
                      </p>
                      <p className="truncate text-[12px] opacity-75">
                        {t.fundFrom === "EVERY" && t.installmentPerPayday && t.installmentCount
                          ? "Every payday"
                          : FUND_FROM_LABELS[t.fundFrom]}
                        {t.dueDay ? ` · Due day ${t.dueDay}` : ""}
                      </p>
                      {t.balanceSnapshot !== null && t.balanceSnapshot > 0 && (
                        <p className="tabular mt-0.5 truncate text-[11.5px] font-medium text-[var(--ink-muted)]">
                          Balance {formatMoney(t.balanceSnapshot, currency)}
                          {t.balanceUpdatedAt ? ` · ${formatShortDate(t.balanceUpdatedAt)}` : ""}
                        </p>
                      )}
                    </div>
                  </button>

                  <Switch.Root
                    checked={t.isActive}
                    onCheckedChange={() => void toggleActive(t)}
                    aria-label={`Toggle ${t.name}`}
                    className="h-6 w-10 shrink-0 rounded-full bg-black/15 p-0.5 transition-colors data-[state=checked]:bg-[#11221b] dark:bg-white/15 dark:data-[state=checked]:bg-[#bde898]"
                  >
                    <Switch.Thumb className="block h-5 w-5 rounded-full bg-white shadow-sm transition-transform data-[state=checked]:translate-x-4 dark:data-[state=checked]:bg-[#11221b]" />
                  </Switch.Root>
                </div>

                {pct !== null && t.installmentCount !== null && (
                  <div className="space-y-1.5">
                    <div className="grid grid-cols-10 gap-1" aria-hidden="true">
                      {Array.from({ length: 10 }, (_, idx) => (
                        <span
                          key={idx}
                          className={cn(
                            "h-2 rounded-[3px]",
                            idx < filledBlocks
                              ? "bg-[var(--positive-bar)]"
                              : "bg-[var(--bg-subtle)]",
                          )}
                        />
                      ))}
                    </div>
                    <div className="flex flex-wrap items-center justify-between gap-x-2 gap-y-1 text-[12px] text-[var(--ink-secondary)]">
                      <span className="flex items-center gap-1.5">
                        <span className="tabular font-semibold text-[var(--ink)]">
                          {t.installmentsCompleted} of {t.installmentCount} paid
                        </span>
                        <span className="tabular rounded-full bg-[var(--pastel-mint)] px-1.5 py-0.5 text-[10px] font-bold text-[var(--pastel-mint-ink)]">
                          {pct}%
                        </span>
                      </span>
                      <span className="tabular font-medium text-[var(--ink-muted)]">
                        {remaining === 0
                          ? "Done"
                          : `${leftAmount !== null ? `${formatMoney(leftAmount, currency)} left · ` : ""}${remaining} ${t.installmentPerPayday ? (remaining === 1 ? "payday" : "paydays") : remaining === 1 ? "mo" : "mos"}`}
                      </span>
                    </div>
                  </div>
                )}

                <div className="flex items-end justify-between gap-2 pt-0.5">
                  <span className="min-w-0 truncate rounded-full bg-[var(--bg-subtle)] px-2.5 py-0.5 text-[12px] font-medium text-[var(--ink-secondary)]">
                    {t.destinationId ? (destMap.get(t.destinationId) ?? "Destination") : "Unassigned"}
                  </span>
                  <div className="text-right">
                    <p className="tabular text-[14px] font-bold">
                      {amountLabel}
                    </p>
                    {splitHint && (
                      <p className="tabular text-[11px] opacity-70">{splitHint}</p>
                    )}
                  </div>
                </div>
              </motion.div>
            );
          })}
        </div>
      )}

      <ResponsiveSheet
        open={sheetOpen}
        onOpenChange={(open) => {
          if (!open) {
            setAddOpen(false);
            setEditing(null);
          }
        }}
        title={editing ? editing.name : "New saved item"}
        description={FUND_FROM_LABELS[fundFrom]}
        footer={
          <div className="space-y-2">
            <button
              type="submit"
              form="template-form"
              disabled={busy}
              className="flex h-11 w-full items-center justify-center rounded-full bg-[var(--accent)] text-[14px] font-semibold text-[var(--accent-ink)] transition-transform active:scale-[0.98] focus-visible:ring-2 focus-visible:ring-[var(--accent)] focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--bg-surface)] focus-visible:outline-none disabled:opacity-50"
            >
              {editing ? "Save changes" : "Add default"}
            </button>
            {editing && (
              <button
                type="button"
                disabled={busy}
                onClick={() => void archiveTemplate(editing)}
                className="flex h-10 w-full items-center justify-center gap-1.5 rounded-full bg-[var(--danger-soft)] text-[13px] font-medium text-[var(--danger)]"
              >
                <Trash2 className="h-4 w-4" />
                Remove default
              </button>
            )}
          </div>
        }
      >
        <form id="template-form" onSubmit={saveTemplate} className="space-y-3">
          <Field label="Name">
            <input
              required
              value={name}
              onChange={(e) => setName(e.target.value)}
              className="h-11 w-full rounded-[12px] bg-[var(--bg-subtle)] px-3.5 text-[15px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
            />
          </Field>
          <Field label={isEvery && isInstallment && perPayday ? "Amount per payday" : isEvery ? "Monthly amount" : "Default amount"}>
            <input
              inputMode="decimal"
              value={amount}
              onChange={(e) => setAmount(e.target.value)}
              placeholder="Blank if varies"
              className="tabular h-11 w-full rounded-[12px] bg-[var(--bg-subtle)] px-3.5 text-[15px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
            />
          </Field>
          <div className="grid grid-cols-2 gap-3">
            <Field label={isEvery && !(isInstallment && perPayday) ? "Monthly minimum" : "Minimum"}>
              <input
                inputMode="decimal"
                value={minAmount}
                onChange={(e) => setMinAmount(e.target.value)}
                placeholder="Optional"
                className="tabular h-11 w-full rounded-[12px] bg-[var(--bg-subtle)] px-3.5 text-[15px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
              />
            </Field>
            <Field label="Due day">
              <input
                inputMode="numeric"
                value={dueDay}
                onChange={(e) => setDueDay(e.target.value)}
                placeholder="1 to 31"
                className="tabular h-11 w-full rounded-[12px] bg-[var(--bg-subtle)] px-3.5 text-[15px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
              />
            </Field>
          </div>
          <div className="grid grid-cols-2 gap-3">
            <Field label="Total payments">
              <input
                inputMode="numeric"
                value={installmentCount}
                onChange={(e) => setInstallmentCount(e.target.value)}
                placeholder="Blank if recurring"
                className="tabular h-11 w-full rounded-[12px] bg-[var(--bg-subtle)] px-3.5 text-[15px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
              />
            </Field>
            {isInstallment && (
              <Field label="Already paid">
                <input
                  inputMode="numeric"
                  value={installmentsCompleted}
                  onChange={(e) => setInstallmentsCompleted(e.target.value)}
                  className="tabular h-11 w-full rounded-[12px] bg-[var(--bg-subtle)] px-3.5 text-[15px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
                />
              </Field>
            )}
          </div>
          {isInstallment && isEvery && (
            <div className="grid grid-cols-2 gap-1.5 rounded-[12px] bg-[var(--bg-subtle)] p-1">
              {[
                { val: false, label: "Per month" },
                { val: true, label: "Per payday" },
              ].map((opt) => (
                <button
                  key={opt.label}
                  type="button"
                  onClick={() => setPerPayday(opt.val)}
                  className={cn(
                    "h-9 rounded-[9px] text-[13px] font-medium transition-colors",
                    perPayday === opt.val
                      ? "surface-card text-[var(--ink)]"
                      : "text-[var(--ink-muted)]",
                  )}
                >
                  {opt.label}
                </button>
              ))}
            </div>
          )}
          <div className="grid grid-cols-2 gap-3">
            <Field label="Balance snapshot">
              <input
                inputMode="decimal"
                value={balanceSnapshot}
                onChange={(e) => setBalanceSnapshot(e.target.value)}
                placeholder="Optional"
                className="tabular h-11 w-full rounded-[12px] bg-[var(--bg-subtle)] px-3.5 text-[15px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
              />
            </Field>
            <Field label="As of date">
              <input
                type="date"
                value={balanceUpdatedAt}
                onChange={(e) => setBalanceUpdatedAt(e.target.value)}
                className="h-11 w-full rounded-[12px] bg-[var(--bg-subtle)] px-3 text-[13px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
              />
            </Field>
          </div>
          <Field label="Fund from">
            <Select
              value={fundFrom}
              onChange={(e) => setFundFrom(e.target.value as FundFrom)}
              className="text-[15px]"
            >
              {FUND_OPTIONS.map((opt) => (
                <option key={opt} value={opt}>
                  {FUND_FROM_LABELS[opt]}
                </option>
              ))}
            </Select>
          </Field>
          <div className="block">
            <div className="mb-1.5 flex items-center justify-between">
              <span className="text-[13px] font-medium text-[var(--ink-secondary)]">
                Destination
              </span>
              {!addingDest && (
                <button
                  type="button"
                  onClick={() => setAddingDest(true)}
                  className="inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[12px] font-semibold text-[var(--ink-secondary)] hover:bg-[var(--bg-subtle)] hover:text-[var(--ink)]"
                >
                  <Plus className="h-3.5 w-3.5" strokeWidth={2.2} />
                  New
                </button>
              )}
            </div>
            {destinations.length > 0 && !addingDest && (
              <Select
                aria-label="Destination"
                value={destId}
                onChange={(e) => setDestId(e.target.value)}
                className="text-[15px]"
              >
                <option value="">None</option>
                {destinations.map((d) => (
                  <option key={d.id} value={d.id}>
                    {d.name}
                  </option>
                ))}
              </Select>
            )}
            {(addingDest || destinations.length === 0) && (
              <div className="space-y-2 rounded-[14px] bg-[var(--bg-subtle)]/70 p-3">
                {destinations.length === 0 && !addingDest && (
                  <div className="flex items-center gap-3 px-1 py-1">
                    {tobyOn && <TobySprite mood="tilt" size={56} cycles={1} restFrame={0} />}
                    <p className="text-[12px] text-[var(--ink-muted)]">
                      No destinations yet. Create one right here.
                    </p>
                  </div>
                )}
                <input
                  value={newDestName}
                  onChange={(e) => setNewDestName(e.target.value)}
                  placeholder="e.g. BDO Savings or Meralco"
                  className="h-10 w-full rounded-[10px] bg-[var(--bg-surface)] px-3 text-[14px] text-[var(--ink)] placeholder:text-[var(--ink-muted)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
                />
                <div className="flex items-center gap-2">
                  <div className="flex-1">
                    <Select
                      aria-label="Destination kind"
                      value={newDestKind}
                      onChange={(e) => setNewDestKind(e.target.value as "ACCOUNT" | "BILLER")}
                      className="h-10 text-[13px]"
                    >
                      <option value="ACCOUNT">Account</option>
                      <option value="BILLER">Biller</option>
                    </Select>
                  </div>
                  <button
                    type="button"
                    disabled={creatingDest || !newDestName.trim()}
                    onClick={async () => {
                      const trimmed = newDestName.trim();
                      if (!trimmed) return;
                      setCreatingDest(true);
                      try {
                        const created = await api.post<Destination>("/api/v1/destinations", {
                          name: trimmed,
                          kind: newDestKind,
                        });
                        setDestinations((prev) => [...prev, created]);
                        setDestId(created.id.toString());
                        setNewDestName("");
                        setAddingDest(false);
                        showToast(`Added ${created.name}`);
                      } finally {
                        setCreatingDest(false);
                      }
                    }}
                    className="h-10 shrink-0 rounded-full bg-[var(--accent)] px-4 text-[13px] font-semibold text-[var(--accent-ink)] transition-transform active:scale-[0.98] focus-visible:ring-2 focus-visible:ring-[var(--accent)] focus-visible:ring-offset-2 focus-visible:ring-offset-[var(--bg-surface)] focus-visible:outline-none disabled:opacity-45"
                  >
                    {creatingDest ? "Adding..." : "Add"}
                  </button>
                  {destinations.length > 0 && (
                    <button
                      type="button"
                      onClick={() => {
                        setAddingDest(false);
                        setNewDestName("");
                      }}
                      className="h-10 shrink-0 rounded-full px-3 text-[13px] font-medium text-[var(--ink-muted)] hover:bg-[var(--bg-hover)]"
                    >
                      Cancel
                    </button>
                  )}
                </div>
              </div>
            )}
          </div>
          <IconPicker value={iconKey} onChange={setIconKey} />
        </form>
      </ResponsiveSheet>

      {toast && (
        <div className="fixed bottom-24 left-1/2 z-50 -translate-x-1/2 whitespace-nowrap rounded-full bg-[var(--ink)] px-4 py-2 text-[13px] font-semibold text-[var(--bg-canvas)] shadow-[var(--shadow-popover)] md:bottom-6">
          {toast}
        </div>
      )}
    </div>
  );
}
