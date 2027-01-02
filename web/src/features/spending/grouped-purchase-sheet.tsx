"use client";

import { useEffect, useMemo, useState } from "react";
import {
  Plus,
  Trash2,
  CreditCard,
  Paperclip,
  ChevronDown,
  ChevronUp,
  Download,
} from "lucide-react";
import { ResponsiveSheet } from "@/components/responsive-sheet";
import { AmountField } from "@/components/amount-editor";
import { PaymentMethodSheet } from "@/features/spending/payment-method-sheet";
import { api, formatMoney } from "@/lib/api";
import { evaluateAmountExpression, formatCentsPlain } from "@/lib/amount-expression";
import { localTodayIso } from "@/lib/dates";
import { MEASUREMENT_UNITS } from "@/lib/spending";
import type { PurchaseGroup, SpendingSuggestions } from "@/lib/types";

interface DraftItem {
  key: string;
  type: "EXPENSE" | "REFUND";
  category: string;
  merchant: string;
  amount: string;
  includeInBudget: boolean;
  quantity: string;
  unit: string;
}

interface GroupedPurchaseSheetProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  currency: string;
  activeBudgetId: number | null;
  editingGroup?: PurchaseGroup | null;
  onSaved: () => void;
}

function makeItem(key: string): DraftItem {
  return {
    key,
    type: "EXPENSE",
    category: "",
    merchant: "",
    amount: "",
    includeInBudget: true,
    quantity: "",
    unit: "",
  };
}

export function GroupedPurchaseSheet({
  open,
  onOpenChange,
  currency,
  activeBudgetId,
  editingGroup,
  onSaved,
}: GroupedPurchaseSheetProps) {
  const [title, setTitle] = useState("");
  const [occurredOn, setOccurredOn] = useState(() => localTodayIso());
  const [paymentMethod, setPaymentMethod] = useState("");
  const [note, setNote] = useState("");
  const [checkoutTotal, setCheckoutTotal] = useState("");
  const [showContext, setShowContext] = useState(false);
  const [items, setItems] = useState<DraftItem[]>([makeItem("item-1")]);
  const [suggestions, setSuggestions] = useState<SpendingSuggestions | null>(null);
  const [pmOpen, setPmOpen] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");
  const [receiptFile, setReceiptFile] = useState<File | null>(null);
  const [existingReceipt, setExistingReceipt] = useState<PurchaseGroup["receipt"]>(null);

  useEffect(() => {
    if (!open) return;
    setError("");
    setReceiptFile(null);
    api
      .get<SpendingSuggestions>("/api/v1/spending/suggestions")
      .then(setSuggestions)
      .catch(() => setSuggestions(null));

    if (editingGroup) {
      setTitle(editingGroup.title);
      setOccurredOn(editingGroup.occurredOn);
      setPaymentMethod(editingGroup.paymentMethod ?? "");
      setNote(editingGroup.note);
      setCheckoutTotal(
        editingGroup.checkoutTotal !== null
          ? formatCentsPlain(editingGroup.checkoutTotal)
          : "",
      );
      setShowContext(
        Boolean(
          editingGroup.note ||
            editingGroup.checkoutTotal !== null ||
            editingGroup.receipt,
        ),
      );
      setExistingReceipt(editingGroup.receipt);
      setItems(
        editingGroup.items.map((it) => ({
          key: `existing-${it.id}`,
          type: it.type,
          category: it.category,
          merchant: it.merchant,
          amount: formatCentsPlain(it.amount),
          includeInBudget: it.budgetId !== null,
          quantity: it.quantity ?? "",
          unit: it.unit ?? "",
        })),
      );
    } else {
      setTitle("");
      setOccurredOn(localTodayIso());
      setPaymentMethod("");
      setNote("");
      setCheckoutTotal("");
      setShowContext(false);
      setExistingReceipt(null);
      setItems([makeItem(`item-${Date.now()}`)]);
    }
  }, [open, editingGroup]);

  const recordedCents = useMemo(() => {
    let total = 0;
    for (const item of items) {
      const parsed = evaluateAmountExpression(item.amount, { allowZero: true });
      if (!parsed.ok) continue;
      total += item.type === "REFUND" ? -parsed.cents : parsed.cents;
    }
    return total;
  }, [items]);

  const usedCategories = useMemo(
    () => (suggestions?.categories ?? []).map((c) => c.name),
    [suggestions],
  );

  function addItem() {
    setItems((prev) => [...prev, makeItem(`item-${Date.now()}-${prev.length}`)]);
  }

  function updateItem(key: string, patch: Partial<DraftItem>) {
    setItems((prev) =>
      prev.map((it) => (it.key === key ? { ...it, ...patch } : it)),
    );
  }

  function removeItem(key: string) {
    setItems((prev) => (prev.length <= 1 ? prev : prev.filter((it) => it.key !== key)));
  }

  async function uploadSelectedReceipt(groupId: number, file: File) {
    const dataUrl = await new Promise<string>((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => resolve(String(reader.result ?? ""));
      reader.onerror = () => reject(new Error("Could not read receipt file."));
      reader.readAsDataURL(file);
    });
    const base64 = dataUrl.includes(",") ? dataUrl.split(",")[1] : dataUrl;
    await api.post(`/api/v1/spending/groups/${groupId}/receipt`, {
      filename: file.name,
      mimeType: file.type || "application/octet-stream",
      dataBase64: base64,
    });
  }

  async function removeExistingReceipt() {
    if (!editingGroup) return;
    try {
      await api.del(`/api/v1/spending/groups/${editingGroup.id}/receipt`);
      setExistingReceipt(null);
      onSaved();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not remove receipt.");
    }
  }

  async function handleSave() {
    if (saving) return;
    setError("");
    if (!occurredOn) {
      setError("Choose a purchase date.");
      return;
    }

    let checkoutCents: number | null = null;
    if (checkoutTotal.trim()) {
      const parsedCt = evaluateAmountExpression(checkoutTotal, { allowZero: true });
      if (!parsedCt.ok) {
        setError(parsedCt.error);
        return;
      }
      checkoutCents = parsedCt.cents;
    }

    setSaving(true);
    try {
      if (editingGroup) {
        await api.put(`/api/v1/spending/groups/${editingGroup.id}`, {
          title: title.trim(),
          occurredOn,
          paymentMethod: paymentMethod.trim() || null,
          note: note.trim(),
          checkoutTotal: checkoutCents,
        });
        if (receiptFile) {
          await uploadSelectedReceipt(editingGroup.id, receiptFile);
        }
      } else {
        const payloadItems = [];
        for (const it of items) {
          const parsedAmt = evaluateAmountExpression(it.amount);
          if (!parsedAmt.ok) {
            setError("Enter a valid positive amount for each item.");
            setSaving(false);
            return;
          }
          payloadItems.push({
            type: it.type,
            amount: parsedAmt.cents,
            category: it.category.trim() || "Other",
            merchant: it.merchant.trim(),
            note: "",
            budgetId: it.includeInBudget && activeBudgetId ? activeBudgetId : null,
            autoBudget: it.includeInBudget ? activeBudgetId === null : false,
            quantity: it.quantity.trim() || null,
            unit: it.unit.trim() || null,
          });
        }

        const created = await api.post<PurchaseGroup>("/api/v1/spending/groups", {
          title: title.trim(),
          occurredOn,
          paymentMethod: paymentMethod.trim() || null,
          note: note.trim(),
          checkoutTotal: checkoutCents,
          currency,
          items: payloadItems,
        });
        if (receiptFile) {
          await uploadSelectedReceipt(created.id, receiptFile);
        }
      }
      onSaved();
      onOpenChange(false);
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Could not save grouped purchase.",
      );
    } finally {
      setSaving(false);
    }
  }

  async function handleDeleteGroup() {
    if (!editingGroup || saving) return;
    if (!window.confirm("Delete this purchase group and its tracked items?")) return;
    setSaving(true);
    try {
      await api.del(`/api/v1/spending/groups/${editingGroup.id}?deleteItems=true`);
      onSaved();
      onOpenChange(false);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not delete group.");
    } finally {
      setSaving(false);
    }
  }

  return (
    <>
      <ResponsiveSheet
        open={open}
        onOpenChange={onOpenChange}
        title={editingGroup ? "Edit grouped purchase" : "Add spending"}
        description={
          editingGroup
            ? "Shared date, payment method, and optional receipt context"
            : "One shared context; one or more tracked items"
        }
      >
        <div className="space-y-4">
          {error && (
            <p
              role="alert"
              className="rounded-[12px] bg-[var(--danger-soft)] px-3.5 py-2.5 text-[13px] font-medium text-[var(--danger)]"
            >
              {error}
            </p>
          )}

          {/* Shared purchase context */}
          <div className="space-y-3 rounded-[16px] bg-[var(--bg-canvas)] p-4 ring-1 ring-inset ring-[var(--line)]">
            <input
              type="text"
              value={title}
              maxLength={100}
              onChange={(e) => setTitle(e.target.value)}
              placeholder="Purchase title (optional, e.g. Grocery run)"
              className="h-10 w-full rounded-[10px] bg-[var(--surface)] px-3 text-[14px] font-medium text-[var(--ink)] placeholder:text-[var(--ink-muted)] ring-1 ring-inset ring-[var(--line)] focus:outline-none focus:ring-2 focus:ring-[var(--ink)]"
            />
            <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
              <label className="block space-y-1">
                <span className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
                  Date
                </span>
                <input
                  type="date"
                  value={occurredOn}
                  onChange={(e) => setOccurredOn(e.target.value)}
                  className="h-11 w-full rounded-[12px] bg-[var(--surface)] px-3 text-[14px] font-medium text-[var(--ink)] ring-1 ring-inset ring-[var(--line)] focus:outline-none focus:ring-2 focus:ring-[var(--ink)]"
                />
              </label>
              <div className="space-y-1">
                <span className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
                  Payment method
                </span>
                <button
                  type="button"
                  onClick={() => setPmOpen(true)}
                  className="flex h-11 w-full items-center justify-between gap-2 rounded-[12px] bg-[var(--surface)] px-3 text-left text-[14px] font-medium text-[var(--ink)] ring-1 ring-inset ring-[var(--line)]"
                >
                  <span className="flex min-w-0 items-center gap-2">
                    <CreditCard className="size-4 shrink-0 text-[var(--ink-muted)]" />
                    <span className="truncate">
                      {paymentMethod || "Choose method"}
                    </span>
                  </span>
                  <ChevronDown className="size-4 shrink-0 text-[var(--ink-muted)]" />
                </button>
              </div>
            </div>
          </div>

          {/* Individual tracked items */}
          <div className="space-y-2.5 rounded-[16px] bg-[var(--surface)] p-4 ring-1 ring-inset ring-[var(--line)]">
            <div className="flex items-center justify-between">
              <span className="text-[12px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]">
                Tracked items ({items.length})
              </span>
              {!editingGroup && (
                <button
                  type="button"
                  onClick={addItem}
                  className="inline-flex items-center gap-1 text-[13px] font-semibold text-[var(--ink)]"
                >
                  <Plus className="size-4" aria-hidden="true" />
                  Add tracked item
                </button>
              )}
            </div>

            <datalist id="kinsena-used-categories">
              {usedCategories.map((cat) => (
                <option key={cat} value={cat} />
              ))}
            </datalist>

            <div className="space-y-3">
              {items.map((it, idx) => (
                <div
                  key={it.key}
                  className="space-y-2.5 rounded-[12px] bg-[var(--bg-canvas)] p-3 ring-1 ring-inset ring-[var(--line)]"
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[12px] font-semibold text-[var(--ink-secondary)]">
                      Item {idx + 1}
                    </span>
                    {!editingGroup && items.length > 1 && (
                      <button
                        type="button"
                        onClick={() => removeItem(it.key)}
                        aria-label={`Remove item ${idx + 1}`}
                        className="text-[var(--ink-muted)] hover:text-[var(--danger)]"
                      >
                        <Trash2 className="size-4" aria-hidden="true" />
                      </button>
                    )}
                  </div>

                  <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                    <input
                      type="text"
                      list="kinsena-used-categories"
                      value={it.category}
                      disabled={Boolean(editingGroup)}
                      maxLength={50}
                      onChange={(e) =>
                        updateItem(it.key, { category: e.target.value })
                      }
                      placeholder="Category (used before)"
                      className="h-10 w-full rounded-[10px] bg-[var(--surface)] px-3 text-[14px] text-[var(--ink)] ring-1 ring-inset ring-[var(--line)] disabled:opacity-60"
                    />
                    <input
                      type="text"
                      value={it.merchant}
                      disabled={Boolean(editingGroup)}
                      maxLength={100}
                      onChange={(e) =>
                        updateItem(it.key, { merchant: e.target.value })
                      }
                      placeholder="Item or store (optional)"
                      className="h-10 w-full rounded-[10px] bg-[var(--surface)] px-3 text-[14px] text-[var(--ink)] ring-1 ring-inset ring-[var(--line)] disabled:opacity-60"
                    />
                  </div>

                  {editingGroup ? (
                    <div className="flex items-center justify-between text-[14px] font-semibold text-[var(--ink)]">
                      <span>{it.type === "REFUND" ? "Refund" : "Expense"}</span>
                      <span className="tabular">
                        {it.type === "REFUND" ? "−" : ""}
                        {formatMoney(
                          Math.round(Number(it.amount || 0) * 100),
                          currency,
                        )}
                      </span>
                    </div>
                  ) : (
                    <>
                      <AmountField
                        compact
                        currency={currency}
                        value={it.amount}
                        label={`Item ${idx + 1} amount`}
                        subtitle={it.category || "Recorded spending"}
                        onChange={(next) => updateItem(it.key, { amount: next })}
                      />
                      <div className="flex flex-wrap items-center gap-2">
                        <button
                          type="button"
                          onClick={() =>
                            updateItem(it.key, {
                              type: it.type === "EXPENSE" ? "REFUND" : "EXPENSE",
                            })
                          }
                          className={`rounded-full px-3 py-1 text-[12px] font-semibold ring-1 ring-inset ${
                            it.type === "REFUND"
                              ? "bg-[var(--bg-subtle)] text-[var(--ink)] ring-[var(--ink)]"
                              : "bg-[var(--surface)] text-[var(--ink-secondary)] ring-[var(--line)]"
                          }`}
                        >
                          {it.type === "REFUND" ? "Refund / discount" : "Expense"}
                        </button>
                        <button
                          type="button"
                          onClick={() =>
                            updateItem(it.key, {
                              includeInBudget: !it.includeInBudget,
                            })
                          }
                          className={`rounded-full px-3 py-1 text-[12px] font-semibold ring-1 ring-inset ${
                            it.includeInBudget
                              ? "bg-[var(--ink)] text-[var(--surface)] ring-[var(--ink)]"
                              : "bg-[var(--surface)] text-[var(--ink-secondary)] ring-[var(--line)]"
                          }`}
                        >
                          {it.includeInBudget ? "In budget" : "Not in budget"}
                        </button>
                        <input
                          type="text"
                          inputMode="decimal"
                          value={it.quantity}
                          onChange={(e) =>
                            updateItem(it.key, { quantity: e.target.value })
                          }
                          placeholder="Qty"
                          className="h-7 w-16 rounded-full bg-[var(--surface)] px-2.5 text-[12px] text-[var(--ink)] ring-1 ring-inset ring-[var(--line)]"
                        />
                        <select
                          value={it.unit}
                          onChange={(e) =>
                            updateItem(it.key, { unit: e.target.value })
                          }
                          aria-label="Unit"
                          className="h-7 rounded-full bg-[var(--surface)] px-2 text-[12px] text-[var(--ink)] ring-1 ring-inset ring-[var(--line)]"
                        >
                          <option value="">No unit</option>
                          {MEASUREMENT_UNITS.map((u) => (
                            <option key={u} value={u}>
                              {u}
                            </option>
                          ))}
                        </select>
                      </div>
                    </>
                  )}
                </div>
              ))}
            </div>
          </div>

          {/* Recorded total summary */}
          <div className="rounded-[16px] bg-[var(--bg-canvas)] px-4 py-3.5 ring-1 ring-inset ring-[var(--line)]">
            <p className="text-[12px] font-medium text-[var(--ink-muted)]">
              Recorded spending
            </p>
            <p className="font-display tabular mt-0.5 text-[28px] font-bold tracking-tight text-[var(--ink)]">
              {formatMoney(recordedCents, currency)}
            </p>
            <p className="text-[12px] text-[var(--ink-muted)]">
              Checkout total optional · not counted
            </p>
          </div>

          {/* Collapsible receipt & purchase context */}
          <button
            type="button"
            onClick={() => setShowContext((v) => !v)}
            className="flex w-full items-center justify-center gap-1.5 text-[13px] font-semibold text-[var(--ink-secondary)] hover:text-[var(--ink)]"
          >
            {showContext ? (
              <ChevronUp className="size-4" aria-hidden="true" />
            ) : (
              <ChevronDown className="size-4" aria-hidden="true" />
            )}
            Receipt / purchase context (optional)
          </button>

          {showContext && (
            <div className="space-y-3 rounded-[16px] bg-[var(--surface)] p-4 ring-1 ring-inset ring-[var(--line)]">
              <div className="space-y-1">
                <span className="text-[12px] font-medium text-[var(--ink-muted)]">
                  Checkout total (context only, never counted)
                </span>
                <AmountField
                  compact
                  allowEmpty
                  allowZero
                  currency={currency}
                  value={checkoutTotal}
                  label="Checkout total (optional)"
                  subtitle="Saved for context only; never added to Spending"
                  onChange={setCheckoutTotal}
                />
              </div>

              <label className="block space-y-1">
                <span className="text-[12px] font-medium text-[var(--ink-muted)]">
                  Note (optional)
                </span>
                <textarea
                  rows={2}
                  maxLength={500}
                  value={note}
                  onChange={(e) => setNote(e.target.value)}
                  placeholder="Receipt details or store note"
                  className="w-full rounded-[12px] bg-[var(--bg-subtle)] p-3 text-[14px] text-[var(--ink)] ring-1 ring-inset ring-[var(--line)] focus:outline-none focus:ring-2 focus:ring-[var(--ink)]"
                />
              </label>

              <div className="space-y-2">
                <span className="text-[12px] font-medium text-[var(--ink-muted)]">
                  Receipt attachment (private, max 5 MB, no OCR)
                </span>
                {existingReceipt && (
                  <div className="flex items-center justify-between gap-2 rounded-[10px] bg-[var(--bg-canvas)] px-3 py-2 text-[13px] ring-1 ring-inset ring-[var(--line)]">
                    <span className="flex min-w-0 items-center gap-2 truncate text-[var(--ink)]">
                      <Paperclip className="size-4 shrink-0 text-[var(--ink-muted)]" />
                      <span className="truncate">{existingReceipt.filename}</span>
                    </span>
                    <div className="flex shrink-0 items-center gap-2">
                      {editingGroup && (
                        <a
                          href={`/api/v1/spending/groups/${editingGroup.id}/receipt`}
                          className="text-[var(--ink-secondary)] hover:text-[var(--ink)]"
                          aria-label="Download receipt"
                        >
                          <Download className="size-4" />
                        </a>
                      )}
                      <button
                        type="button"
                        onClick={removeExistingReceipt}
                        className="text-[var(--danger)]"
                        aria-label="Remove receipt"
                      >
                        <Trash2 className="size-4" />
                      </button>
                    </div>
                  </div>
                )}
                <input
                  type="file"
                  accept="image/jpeg,image/png,image/webp,application/pdf"
                  onChange={(e) => setReceiptFile(e.target.files?.[0] ?? null)}
                  className="block w-full text-[13px] text-[var(--ink-secondary)]"
                />
              </div>
            </div>
          )}

          <div className="space-y-2 pt-1">
            <button
              type="button"
              disabled={saving}
              onClick={handleSave}
              className="flex h-12 w-full items-center justify-center rounded-full bg-[var(--accent)] px-5 text-[15px] font-semibold text-[var(--accent-ink)] disabled:opacity-50"
            >
              {saving
                ? "Saving..."
                : editingGroup
                  ? "Save changes"
                  : `Save ${items.length} ${items.length === 1 ? "item" : "items"}`}
            </button>
            {editingGroup && (
              <button
                type="button"
                disabled={saving}
                onClick={handleDeleteGroup}
                className="flex h-10 w-full items-center justify-center rounded-full text-[13px] font-semibold text-[var(--danger)] hover:bg-[var(--danger-soft)]"
              >
                Delete grouped purchase
              </button>
            )}
          </div>
        </div>
      </ResponsiveSheet>

      <PaymentMethodSheet
        open={pmOpen}
        onOpenChange={setPmOpen}
        value={paymentMethod}
        onSelect={setPaymentMethod}
      />
    </>
  );
}
