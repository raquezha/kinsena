import {
  Car, CreditCard, Droplet, Film, Gamepad2, HeartPulse, Home, PawPrint, PiggyBank,
  Repeat, ShoppingBag, ShoppingCart, Smartphone, Tag, Utensils, Wallet, Wifi, Zap,
  type LucideIcon,
} from "lucide-react";

type CatalogItem = {
  key: string;
  label: string;
  icon: LucideIcon;
  match?: RegExp;
  spending?: string;
};

// Payday picker keys are persisted in templates and route items. Keep them stable.
const recurring = { key: "repeat", label: "Recurring", icon: Repeat };
const other = { key: "tag", label: "Other", icon: Tag, spending: "Other" };

export const ICON_CATALOG: readonly CatalogItem[] = [
  { key: "zap", label: "Power", icon: Zap, spending: "Electricity", match: /electric|power|energy|casureco|meralco/ },
  { key: "droplet", label: "Water", icon: Droplet, spending: "Water", match: /water|aqua|beta waters|maynilad/ },
  { key: "wifi", label: "Internet", icon: Wifi, match: /internet|wifi|fiber|dctv|pldt|converge|globe/ },
  { key: "home", label: "Home", icon: Home, spending: "Home", match: /rent|housing|home|hoa|condo|mortgage/ },
  { key: "smartphone", label: "Phone", icon: Smartphone, match: /phone|mobile|s25|tempered|iphone|galaxy|load/ },
  { key: "credit-card", label: "Card", icon: CreditCard, match: /credit|card|bdo|bpi|pnb|maya|lazada|paylater|loan|\bcc\b/ },
  { key: "piggy-bank", label: "Savings", icon: PiggyBank, match: /saving|emergency|stash|pag-ibig|pagibig/ },
  { key: "wallet", label: "Wallet", icon: Wallet, match: /budget|allowance|grocery|food|cash/ },
  { key: "gamepad", label: "Gaming", icon: Gamepad2, match: /game|steam|netflix|spotify/ },
  { key: "paw-print", label: "Pet", icon: PawPrint, spending: "Pet", match: /litter|pet|dog|vet|\bcat\b/ },
  { key: "utensils", label: "Dining", icon: Utensils, spending: "Food", match: /dinner|dining|restaurant|coffee|cafe|\bdate\b/ },
  recurring,
  { key: "shopping-cart", label: "Groceries", icon: ShoppingCart, spending: "Groceries" },
  { key: "car", label: "Transport", icon: Car, spending: "Transport" },
  { key: "shopping-bag", label: "Shopping", icon: ShoppingBag, spending: "Shopping" },
  { key: "film", label: "Movies", icon: Film, spending: "Entertainment" },
  { key: "heart-pulse", label: "Health", icon: HeartPulse, spending: "Health" },
  other,
];

const EXTRA_SPENDING_PRESETS = ["Fuel", "Bills"] as const;
export const spendingCategories = [
  ...ICON_CATALOG.flatMap(item => item.spending ? [item.spending] : []),
  ...EXTRA_SPENDING_PRESETS,
];

export function resolveCategoryIcon(name: string, iconKey?: string | null, fallback: "repeat" | "tag" = "repeat") {
  const normalized = name.trim().toLowerCase();
  return ICON_CATALOG.find(item => item.key === iconKey)
    ?? ICON_CATALOG.find(item => item.spending?.toLowerCase() === normalized || item.label.toLowerCase() === normalized)
    ?? ICON_CATALOG.find(item => item.match?.test(normalized))
    ?? (fallback === "tag" ? other : recurring);
}
