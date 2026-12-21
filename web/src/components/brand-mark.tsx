"use client";

import type { ResolvedBrandIcon } from "@/lib/types";
import { cn } from "@/lib/utils";

export function BrandMark({
  brand,
  size = 40,
  className,
}: {
  brand: ResolvedBrandIcon;
  size?: number;
  className?: string;
}) {
  if (brand.kind === "svg") {
    return (
      <span
        aria-hidden="true"
        style={{
          width: size,
          height: size,
          backgroundColor: "var(--tile-bg)",
          color: "var(--tile-fg)",
        }}
        className={cn(
          "flex shrink-0 items-center justify-center rounded-[13px]",
          className,
        )}
      >
        <svg viewBox="0 0 24 24" width={Math.round(size * 0.48)} height={Math.round(size * 0.48)} fill="currentColor">
          <path d={brand.path} />
        </svg>
      </span>
    );
  }

  return (
    <span
      aria-hidden="true"
      style={{
        width: size,
        height: size,
        backgroundColor: "var(--tile-bg)",
        color: "var(--tile-fg)",
      }}
      className={cn(
        "flex shrink-0 items-center justify-center rounded-[13px] px-1 text-[10px] font-semibold tracking-tight",
        className,
      )}
    >
      {brand.label.slice(0, 5)}
    </span>
  );
}
