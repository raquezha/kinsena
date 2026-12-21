"use client";

import {
  CreditCard,
  Droplet,
  Gamepad2,
  Home,
  PawPrint,
  PiggyBank,
  Receipt,
  Repeat,
  Smartphone,
  Utensils,
  Wallet,
  Wifi,
  Zap,
} from "lucide-react";
import { cn } from "@/lib/utils";

interface IconSpec {
  icon: typeof Receipt;
}

const RULES: { words: string[]; spec: IconSpec }[] = [
  { words: ["electric", "power", "energy", "casureco", "meralco"], spec: { icon: Zap } },
  { words: ["water", "aqua", "beta waters", "maynilad"], spec: { icon: Droplet } },
  { words: ["internet", "wifi", "fiber", "dctv", "pldt", "converge", "globe"], spec: { icon: Wifi } },
  { words: ["rent", "housing", "home", "hoa", "condo", "mortgage"], spec: { icon: Home } },
  { words: ["phone", "mobile", "s25", "tempered", "iphone", "galaxy", "load"], spec: { icon: Smartphone } },
  { words: ["credit", "card", "bdo", "bpi", "pnb", "maya", "lazada", "paylater", "loan", "cc"], spec: { icon: CreditCard } },
  { words: ["saving", "emergency", "stash", "pag-ibig", "pagibig"], spec: { icon: PiggyBank } },
  { words: ["budget", "allowance", "grocery", "food", "cash"], spec: { icon: Wallet } },
  { words: ["game", "steam", "netflix", "spotify"], spec: { icon: Gamepad2 } },
  { words: ["litter", "pet", "dog", "vet", "cat"], spec: { icon: PawPrint } },
  { words: ["dinner", "dining", "restaurant", "coffee", "cafe", "date"], spec: { icon: Utensils } },
];

import { ICON_CATALOG } from "./icon-picker";

export function CategoryIcon({
  name,
  iconKey,
  className,
}: {
  name: string;
  iconKey?: string | null;
  className?: string;
}) {
  const explicit =
    iconKey && !iconKey.startsWith("brand:")
      ? ICON_CATALOG.find((entry) => entry.key === iconKey)
      : undefined;
  const lower = name.toLowerCase();
  const match = RULES.find((rule) =>
    rule.words.some((w) =>
      w === "cc" || w === "cat" || w === "date"
        ? new RegExp(`\\b${w}\\b`).test(lower)
        : lower.includes(w),
    ),
  );
  const Icon = explicit?.icon ?? match?.spec.icon ?? Repeat;

  return (
    <span
      style={{
        backgroundColor: "var(--tile-bg)",
        color: "var(--tile-fg)",
      }}
      className={cn(
        "flex h-9 w-9 shrink-0 items-center justify-center rounded-[11px]",
        className,
      )}
      aria-hidden="true"
    >
      <Icon className="h-[17px] w-[17px]" strokeWidth={1.75} />
    </span>
  );
}
