"use client";

import { useEffect, useMemo, useState } from "react";
import { CreditCard, Search, Plus, EyeOff, RotateCcw } from "lucide-react";
import { ResponsiveSheet } from "@/components/responsive-sheet";
import { api } from "@/lib/api";
import type { PaymentMethodSummary } from "@/lib/types";

interface PaymentMethodSheetProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  value: string;
  onSelect: (method: string) => void;
}

export function PaymentMethodSheet({
  open,
  onOpenChange,
  value,
  onSelect,
}: PaymentMethodSheetProps) {
  return (
    <ResponsiveSheet
      open={open}
      onOpenChange={onOpenChange}
      title="Payment method"
      description="How did you pay?"
    >
      {open ? (
        <PaymentMethodBody
          key={value}
          initialValue={value}
          onSelect={onSelect}
          onClose={() => onOpenChange(false)}
        />
      ) : null}
    </ResponsiveSheet>
  );
}

function PaymentMethodBody({
  initialValue,
  onSelect,
  onClose,
}: {
  initialValue: string;
  onSelect: (method: string) => void;
  onClose: () => void;
}) {
  const [methods, setMethods] = useState<PaymentMethodSummary[]>([]);
  const [query, setQuery] = useState("");
  const [draft, setDraft] = useState(initialValue);
  const [showRetired, setShowRetired] = useState(false);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");

  async function refresh() {
    setLoading(true);
    setError("");
    try {
      const list = await api.get<PaymentMethodSummary[]>(
        "/api/v1/spending/payment-methods?includeRetired=true",
      );
      setMethods(list);
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Could not load payment methods.",
      );
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    let alive = true;
    api
      .get<PaymentMethodSummary[]>(
        "/api/v1/spending/payment-methods?includeRetired=true",
      )
      .then((list) => {
        if (alive) setMethods(list);
      })
      .catch((err) => {
        if (alive) {
          setError(
            err instanceof Error
              ? err.message
              : "Could not load payment methods.",
          );
        }
      })
      .finally(() => {
        if (alive) setLoading(false);
      });
    return () => {
      alive = false;
    };
  }, []);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return methods.filter((m) => {
      if (!showRetired && m.retired) return false;
      if (!q) return true;
      return m.name.toLowerCase().includes(q);
    });
  }, [methods, query, showRetired]);

  const trimmedQuery = query.trim();
  const canUseCustom =
    trimmedQuery.length > 0 &&
    !methods.some((m) => m.name.toLowerCase() === trimmedQuery.toLowerCase());

  async function toggleRetire(item: PaymentMethodSummary) {
    setError("");
    try {
      if (item.retired) {
        await api.post("/api/v1/spending/payment-methods/restore", {
          name: item.name,
        });
      } else {
        await api.post("/api/v1/spending/payment-methods/retire", {
          name: item.name,
        });
      }
      await refresh();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not update method.");
    }
  }

  return (
    <div className="space-y-4">
      <div className="relative">
        <Search
          className="pointer-events-none absolute top-1/2 left-3.5 size-4 -translate-y-1/2 text-[var(--ink-muted)]"
          aria-hidden="true"
        />
        <input
          type="text"
          value={query}
          maxLength={50}
          onChange={(e) => setQuery(e.target.value)}
          placeholder="Search or enter a method"
          aria-label="Search or enter a payment method"
          className="h-11 w-full rounded-[12px] bg-[var(--bg-subtle)] pr-3.5 pl-10 text-[14px] text-[var(--ink)] placeholder:text-[var(--ink-muted)] ring-1 ring-inset ring-[var(--line)] focus:outline-none focus:ring-2 focus:ring-[var(--ink)]"
        />
      </div>

      {error && (
        <p
          role="alert"
          className="rounded-[12px] bg-[var(--danger-soft)] px-3.5 py-2 text-[13px] font-medium text-[var(--danger)]"
        >
          {error}
        </p>
      )}

      {canUseCustom && (
        <button
          type="button"
          onClick={() => {
            onSelect(trimmedQuery);
            onClose();
          }}
          className="flex h-11 w-full items-center justify-center gap-2 rounded-full bg-[var(--accent)] px-4 text-[14px] font-semibold text-[var(--accent-ink)]"
        >
          <Plus className="size-4" aria-hidden="true" />
          Add &ldquo;{trimmedQuery}&rdquo;
        </button>
      )}

      <div className="space-y-2">
        <div className="flex items-center justify-between px-1">
          <span className="text-[12px] font-semibold text-[var(--ink-muted)]">
            Recently used
          </span>
          {methods.some((m) => m.retired) && (
            <button
              type="button"
              onClick={() => setShowRetired((v) => !v)}
              className="text-[12px] font-medium text-[var(--ink-secondary)] hover:text-[var(--ink)]"
            >
              {showRetired ? "Hide retired" : "Show retired"}
            </button>
          )}
        </div>

        <div className="max-h-[240px] overflow-y-auto rounded-[16px] bg-[var(--bg-surface)] ring-1 ring-inset ring-[var(--line)]">
          {loading && methods.length === 0 ? (
            <p className="px-4 py-6 text-center text-[13px] text-[var(--ink-muted)]">
              Loading methods...
            </p>
          ) : filtered.length === 0 ? (
            <p className="px-4 py-6 text-center text-[13px] text-[var(--ink-muted)]">
              No saved payment methods yet. Type one above to add it.
            </p>
          ) : (
            <ul className="divide-y divide-[var(--line)]">
              {filtered.map((m) => {
                const selected =
                  draft.trim().toLowerCase() === m.name.toLowerCase();
                return (
                  <li key={m.name} className="flex items-center gap-2 px-3 py-2">
                    <button
                      type="button"
                      onClick={() => setDraft(m.name)}
                      className="flex min-w-0 flex-1 items-center gap-3 py-1 text-left"
                    >
                      <span
                        className={`flex size-4 shrink-0 items-center justify-center rounded-full ring-1 ring-inset ${
                          selected
                            ? "bg-[var(--ink)] ring-[var(--ink)]"
                            : "ring-[var(--ink-muted)]"
                        }`}
                        aria-hidden="true"
                      >
                        {selected && (
                          <span className="size-1.5 rounded-full bg-[var(--bg-surface)]" />
                        )}
                      </span>
                      <CreditCard
                        className="size-4 shrink-0 text-[var(--ink-muted)]"
                        aria-hidden="true"
                      />
                      <div className="min-w-0 flex-1">
                        <p className="truncate text-[14px] font-semibold text-[var(--ink)]">
                          {m.name}
                          {m.retired ? " (retired)" : ""}
                        </p>
                        <p className="text-[12px] text-[var(--ink-muted)]">
                          {m.entryCount}{" "}
                          {m.entryCount === 1 ? "record" : "records"}
                        </p>
                      </div>
                    </button>
                    <button
                      type="button"
                      onClick={() => void toggleRetire(m)}
                      title={
                        m.retired
                          ? "Restore suggestion"
                          : "Retire suggestion (keeps history)"
                      }
                      aria-label={
                        m.retired
                          ? `Restore ${m.name}`
                          : `Retire ${m.name} suggestion`
                      }
                      className="flex size-8 shrink-0 items-center justify-center rounded-full text-[var(--ink-muted)] hover:bg-[var(--bg-subtle)] hover:text-[var(--ink)]"
                    >
                      {m.retired ? (
                        <RotateCcw className="size-3.5" aria-hidden="true" />
                      ) : (
                        <EyeOff className="size-3.5" aria-hidden="true" />
                      )}
                    </button>
                  </li>
                );
              })}
            </ul>
          )}
        </div>
      </div>

      <p className="rounded-[12px] bg-[var(--bg-canvas)] px-3.5 py-2.5 text-[12px] leading-relaxed text-[var(--ink-muted)] ring-1 ring-inset ring-[var(--line)]">
        Payment methods describe purchases. Payday destinations tell money where
        to go.
      </p>

      <div className="flex gap-2">
        <button
          type="button"
          onClick={() => {
            onSelect("");
            onClose();
          }}
          className="flex h-11 items-center justify-center rounded-full bg-[var(--bg-subtle)] px-4 text-[14px] font-semibold text-[var(--ink-secondary)] ring-1 ring-inset ring-[var(--line)]"
        >
          Clear
        </button>
        <button
          type="button"
          onClick={() => {
            onSelect(draft.trim() || trimmedQuery);
            onClose();
          }}
          className="flex h-11 flex-1 items-center justify-center rounded-full bg-[var(--accent)] px-4 text-[14px] font-semibold text-[var(--accent-ink)]"
        >
          {draft.trim()
            ? `Use ${draft.trim()}`
            : trimmedQuery
              ? `Use ${trimmedQuery}`
              : "Done"}
        </button>
      </div>
    </div>
  );
}
