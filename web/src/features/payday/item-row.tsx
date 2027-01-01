"use client";

import { Check, GripVertical } from "lucide-react";
import { Reorder, useDragControls } from "motion/react";
import { CategoryIcon } from "@/components/category-icon";
import { formatShortDate } from "@/lib/api";
import { dueAttention } from "@/lib/due-attention";
import type { ResolvedBrandIcon, RouteItem } from "@/lib/types";
import { cn } from "@/lib/utils";

function itemDetails(item: RouteItem, destination?: string, showDue = true) {
  const choice =
    item.decision === "MINIMUM"
      ? "Minimum"
      : item.decision === "CUSTOM"
        ? "Custom"
        : null;
  return [
    choice,
    showDue && item.dueDate ? `Due ${formatShortDate(item.dueDate)}` : null,
    destination,
  ]
    .filter(Boolean)
    .join(" · ");
}

export function DraggableItemRow({
  item,
  disabled,
  today,
  showGrip,
  brand,
  destName,
  amountLabel,
  onToggle,
  onOpen,
  onDragEnd,
  onMoveBy,
}: {
  item: RouteItem;
  disabled: boolean;
  today: string;
  showGrip: boolean;
  brand?: ResolvedBrandIcon;
  destName?: string;
  amountLabel: string;
  onToggle: () => void;
  onOpen: () => void;
  onDragEnd: () => void;
  onMoveBy?: (delta: -1 | 1) => void;
}) {
  const controls = useDragControls();
  const attention = dueAttention(item, today);
  return (
    <Reorder.Item
      value={item}
      dragListener={false}
      dragControls={controls}
      onDragEnd={onDragEnd}
      className="flex items-center gap-1.5 bg-[var(--bg-surface)] px-2.5 py-3 transition-colors hover:bg-[var(--bg-subtle)]/45 sm:gap-2.5 sm:px-4 sm:py-3.5"
    >
      {showGrip && (
        <button
          type="button"
          disabled={disabled}
          aria-label={`Reorder ${item.name}. Use Arrow Up or Arrow Down keys to move.`}
          onPointerDown={(e) => {
            if (disabled) return;
            controls.start(e);
          }}
          onKeyDown={(e) => {
            if (disabled || !onMoveBy) return;
            if (e.key === "ArrowUp") {
              e.preventDefault();
              onMoveBy(-1);
            } else if (e.key === "ArrowDown") {
              e.preventDefault();
              onMoveBy(1);
            }
          }}
          className="-ml-1 flex h-11 w-10 shrink-0 cursor-grab touch-none select-none items-center justify-center rounded-lg text-[var(--ink-muted)]/60 hover:bg-[var(--bg-subtle)] hover:text-[var(--ink)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)] active:cursor-grabbing"
        >
          <GripVertical className="h-4 w-4" strokeWidth={1.9} />
        </button>
      )}
      <button
        type="button"
        disabled={disabled}
        onClick={onOpen}
        className="flex min-w-0 flex-1 items-center gap-3 text-left"
      >
        <CategoryIcon name={item.name} iconKey={item.icon} brand={brand} size={40} />
        <div className="min-w-0 flex-1">
          <p className="truncate entry-name text-[var(--ink)]">{item.name}</p>
          {attention && (
            <span
              className={cn(
                "mt-0.5 block text-xs font-semibold",
                attention === "Past due"
                  ? "text-[var(--danger)]"
                  : "text-[var(--warning)]",
              )}
            >
              {attention}
            </span>
          )}
          <p className="truncate text-xs text-[var(--ink-muted)] empty:hidden">
            {itemDetails(item, destName, !attention)}
          </p>
        </div>
        <span className="entry-amount shrink-0 text-[var(--ink)] lg:w-[96px] lg:text-right">
          {amountLabel}
        </span>
      </button>
      <button
        type="button"
        disabled={disabled}
        onClick={onToggle}
        aria-label={`Check off ${item.name}`}
        aria-pressed={false}
        className="group -mr-2 flex h-11 w-11 shrink-0 items-center justify-center rounded-full focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)] disabled:opacity-50"
      >
        <span className="flex h-7 w-7 items-center justify-center rounded-full border-2 border-[var(--line-strong)] bg-transparent transition-colors group-hover:border-[var(--positive-bar)]" />
      </button>
    </Reorder.Item>
  );
}

export function ItemRow({
  item,
  disabled,
  brand,
  destName,
  amountLabel,
  onToggle,
  onOpen,
}: {
  item: RouteItem;
  disabled: boolean;
  brand?: ResolvedBrandIcon;
  destName?: string;
  amountLabel: string;
  onToggle: () => void;
  onOpen: () => void;
}) {
  return (
    <div className="flex items-center gap-2 px-3.5 py-3 transition-colors sm:gap-3 sm:px-4 sm:py-3.5">
      <button
        type="button"
        disabled={disabled}
        onClick={onOpen}
        className="flex min-w-0 flex-1 items-center gap-3 text-left"
      >
        <CategoryIcon name={item.name} iconKey={item.icon} brand={brand} size={40} />
        <div className="min-w-0 flex-1">
          <p
            className={cn(
              "truncate entry-name text-[var(--ink)]",
              item.isDone && "text-[var(--ink-muted)] line-through",
            )}
          >
            {item.name}
          </p>
          <p className="truncate text-xs text-[var(--ink-muted)] empty:hidden">
            {itemDetails(item, destName)}
          </p>
        </div>
        <span
          className={cn(
            "entry-amount shrink-0 lg:w-[96px] lg:text-right",
            item.isDone ? "text-[var(--positive)]" : "text-[var(--ink)]",
          )}
        >
          {amountLabel}
        </span>
      </button>

      {item.decision !== "SKIPPED" && (
        <button
          type="button"
          disabled={disabled}
          onClick={onToggle}
          aria-label={item.isDone ? `Unmark ${item.name}` : `Check off ${item.name}`}
          aria-pressed={item.isDone}
          className="group -mr-2 flex h-11 w-11 shrink-0 items-center justify-center rounded-full focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)] disabled:opacity-50"
        >
          <span
            className={cn(
              "flex h-7 w-7 items-center justify-center rounded-full border-2 transition-colors",
              item.isDone
                ? "border-[var(--positive-bar)] bg-[var(--positive-bar)] text-white"
                : "border-[var(--line-strong)] bg-transparent group-hover:border-[var(--positive-bar)]",
            )}
          >
            {item.isDone && <Check className="h-3.5 w-3.5" strokeWidth={3} />}
          </span>
        </button>
      )}
    </div>
  );
}
