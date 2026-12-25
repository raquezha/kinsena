"use client";

import { resolveCategoryIcon } from "@/lib/icon-catalog";
import type { ResolvedBrandIcon } from "@/lib/types";
import { cn } from "@/lib/utils";
import { BrandMark } from "./brand-mark";

export function CategoryIcon({
  name, iconKey, brand, size = 36, inline = false, fallback, className,
}: {
  name: string;
  iconKey?: string | null;
  brand?: ResolvedBrandIcon | null;
  size?: 30 | 36 | 40;
  inline?: boolean;
  fallback?: "tag" | "repeat";
  className?: string;
}) {
  if (brand && (!iconKey || iconKey.startsWith("brand:"))) {
    return <BrandMark brand={brand} size={size} className={className} />;
  }
  const Icon = resolveCategoryIcon(name, iconKey, fallback).icon;
  const glyph = <Icon aria-hidden className="size-[17px]" strokeWidth={1.75} />;
  if (inline) return glyph;

  return (
    <span
      aria-hidden="true"
      style={{ width: size, height: size }}
      className={cn(
        "flex shrink-0 items-center justify-center bg-[var(--tile-bg)] text-[var(--tile-fg)]",
        size === 40 ? "rounded-[13px]" : "rounded-[11px]",
        className,
      )}
    >
      {glyph}
    </span>
  );
}
