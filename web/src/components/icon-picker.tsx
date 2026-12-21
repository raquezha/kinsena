"use client";

import {
  ChevronDown,
  CreditCard,
  Droplet,
  Gamepad2,
  Home,
  PawPrint,
  PiggyBank,
  Repeat,
  Smartphone,
  Sparkles,
  Utensils,
  Wallet,
  Wifi,
  Zap,
} from "lucide-react";
import { useState } from "react";
import { cn } from "@/lib/utils";

export const ICON_CATALOG = [
  { key: "zap", label: "Power", icon: Zap },
  { key: "droplet", label: "Water", icon: Droplet },
  { key: "wifi", label: "Internet", icon: Wifi },
  { key: "home", label: "Home", icon: Home },
  { key: "smartphone", label: "Phone", icon: Smartphone },
  { key: "credit-card", label: "Card", icon: CreditCard },
  { key: "piggy-bank", label: "Savings", icon: PiggyBank },
  { key: "wallet", label: "Wallet", icon: Wallet },
  { key: "gamepad", label: "Gaming", icon: Gamepad2 },
  { key: "paw-print", label: "Pet", icon: PawPrint },
  { key: "utensils", label: "Dining", icon: Utensils },
  { key: "repeat", label: "Recurring", icon: Repeat },
] as const;

export function IconPicker({
  value,
  onChange,
}: {
  value: string;
  onChange: (next: string) => void;
}) {
  const [open, setOpen] = useState(false);
  const currentCatalog = ICON_CATALOG.find((entry) => entry.key === value);
  const isBrand = value.startsWith("brand:");
  const summary = !value
    ? "Auto"
    : isBrand
      ? `Brand: ${value.slice(6)}`
      : currentCatalog?.label ?? value;

  return (
    <div className="rounded-[12px] border border-[var(--line)] bg-[var(--bg-subtle)]/60">
      <button
        type="button"
        onClick={() => setOpen((o) => !o)}
        aria-expanded={open}
        className="flex h-10 w-full items-center justify-between px-3 text-[13px] font-medium text-[var(--ink)]"
      >
        <span className="flex items-center gap-2">
          <Sparkles className="h-3.5 w-3.5 text-[var(--ink-muted)]" />
          <span>Icon</span>
          <span className="rounded-full bg-[var(--bg-surface)] px-2 py-0.5 text-[11px] font-semibold text-[var(--ink-secondary)]">
            {summary}
          </span>
        </span>
        <ChevronDown
          className={cn(
            "h-4 w-4 text-[var(--ink-muted)] transition-transform",
            open && "rotate-180",
          )}
        />
      </button>

      {open && (
        <div className="space-y-3 border-t border-[var(--line)] p-3">
          <div className="grid grid-cols-4 gap-1.5 sm:grid-cols-6">
            <button
              type="button"
              onClick={() => onChange("")}
              className={cn(
                "flex flex-col items-center justify-center gap-1 rounded-[10px] px-1 py-2 text-[10px] font-semibold transition-colors",
                !value
                  ? "bg-[var(--accent)] text-[var(--accent-ink)]"
                  : "bg-[var(--bg-surface)] text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)]",
              )}
            >
              <Sparkles className="h-4 w-4" />
              Auto
            </button>
            {ICON_CATALOG.map((entry) => {
              const Icon = entry.icon;
              const selected = value === entry.key;
              return (
                <button
                  key={entry.key}
                  type="button"
                  onClick={() => onChange(entry.key)}
                  title={entry.label}
                  className={cn(
                    "flex flex-col items-center justify-center gap-1 rounded-[10px] px-1 py-2 text-[10px] font-medium transition-colors",
                    selected
                      ? "bg-[var(--accent)] text-[var(--accent-ink)]"
                      : "bg-[var(--bg-surface)] text-[var(--ink-secondary)] hover:bg-[var(--bg-hover)]",
                  )}
                >
                  <Icon className="h-4 w-4" strokeWidth={1.85} />
                  <span className="truncate max-w-full">{entry.label}</span>
                </button>
              );
            })}
          </div>

          <label className="block">
            <span className="mb-1 block text-[11px] font-medium text-[var(--ink-muted)]">
              Or brand slug (for example: steam, netflix, bdo)
            </span>
            <input
              value={isBrand ? value.slice(6) : ""}
              onChange={(e) => {
                const raw = e.target.value.trim().toLowerCase();
                onChange(raw ? `brand:${raw}` : "");
              }}
              placeholder="Auto-detect from name"
              className="h-9 w-full rounded-[10px] bg-[var(--bg-surface)] px-3 text-[13px] text-[var(--ink)] focus:ring-2 focus:ring-[var(--ink)] focus:outline-none"
            />
          </label>
        </div>
      )}
    </div>
  );
}
