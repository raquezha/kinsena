#!/usr/bin/env node
/**
 * Extracts exact SVG geometry from the installed `lucide-react` package into
 * `backend/assets/lucide-icons.json` so Web, Rune, and any future client share
 * one bundled icon source.
 */
import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

const root = path.resolve(import.meta.dirname, "..");
const iconsDir = path.join(root, "web/node_modules/lucide-react/dist/esm/icons");
const outPath = path.join(root, "backend/assets/lucide-icons.json");
const pkg = JSON.parse(
  fs.readFileSync(path.join(root, "web/node_modules/lucide-react/package.json"), "utf8"),
);

// Map of canonical key used by Kinsena/Rune -> lucide-react icon filename (without .mjs).
const ICON_MAP = {
  plus: "plus",
  "check-square": "square-check-big",
  "grip-vertical": "grip-vertical",
  shield: "shield",
  users: "users",
  server: "server",
  database: "database",
  wallet: "wallet",
  clock: "clock",
  bookmark: "bookmark",
  calendar: "calendar",
  settings: "settings",
  plug: "plug",
  "log-out": "log-out",
  x: "x",
  check: "check",
  sun: "sun",
  moon: "moon",
  "chevron-left": "chevron-left",
  "chevron-right": "chevron-right",
  "arrow-right": "arrow-right",
  home: "house",
  zap: "zap",
  wifi: "wifi",
  smartphone: "smartphone",
  "credit-card": "credit-card",
  "piggy-bank": "piggy-bank",
  utensils: "utensils",
  car: "car",
  "shopping-bag": "shopping-bag",
  receipt: "receipt",
  tag: "tag",
  search: "search",
  eye: "eye",
  "eye-off": "eye-off",
  "refresh-cw": "refresh-cw",
  "trash-2": "trash",
  monitor: "monitor",
};

function nodeToSvg([tag, attrs]) {
  const cleaned = Object.entries(attrs)
    .filter(([k]) => k !== "key")
    .map(([k, v]) => `${k}="${v}"`)
    .join(" ");
  return `<${tag} ${cleaned} fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>`;
}

const icons = {};
for (const [key, file] of Object.entries(ICON_MAP)) {
  const modPath = path.join(iconsDir, `${file}.mjs`);
  if (!fs.existsSync(modPath)) {
    throw new Error(`Missing lucide-react icon file for ${key}: ${modPath}`);
  }
  const mod = await import(pathToFileURL(modPath).href);
  const data = mod.__iconData;
  if (!data || !Array.isArray(data.node)) {
    throw new Error(`Unexpected module format for ${key}: ${modPath}`);
  }
  icons[key] = {
    source: data.name,
    view: data.size ?? 24,
    body: data.node.map(nodeToSvg).join(""),
  };
}

const payload = {
  package: "lucide-react",
  version: pkg.version,
  icons,
};
fs.writeFileSync(outPath, JSON.stringify(payload, null, 2) + "\n", "utf8");
console.log(`Wrote ${Object.keys(icons).length} icons from lucide-react@${pkg.version} to ${outPath}`);
