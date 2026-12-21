"use client";

import { useTheme } from "next-themes";
import { createContext, type ReactNode, useCallback, useContext, useEffect, useState } from "react";
import { DEFAULT_PALETTE_ID, PALETTE_STORAGE_KEY, findPalette } from "@/lib/palettes";

interface PaletteCtx {
  paletteId: string;
  setPaletteId: (id: string) => void;
}

const PaletteContext = createContext<PaletteCtx>({
  paletteId: DEFAULT_PALETTE_ID,
  setPaletteId: () => {},
});

export function usePalette() {
  return useContext(PaletteContext);
}

function isLightHex(hex: string): boolean {
  const clean = hex.replace("#", "");
  if (clean.length !== 6) return false;
  const r = parseInt(clean.slice(0, 2), 16);
  const g = parseInt(clean.slice(2, 4), 16);
  const b = parseInt(clean.slice(4, 6), 16);
  return (0.299 * r + 0.587 * g + 0.114 * b) / 255 > 0.58;
}

function applyPaletteVars(paletteId: string, isDark: boolean) {
  const p = findPalette(paletteId);
  const root = document.documentElement;
  root.dataset.palette = p.id;
  if (isDark) {
    const heroIsLight = isLightHex(p.darkHero);
    root.style.setProperty("--bg-canvas", p.darkCanvas);
    root.style.setProperty("--bg-surface", p.darkSurface);
    root.style.setProperty("--bg-subtle", p.darkSubtle);
    root.style.setProperty("--bg-hover", p.darkHover);
    root.style.setProperty("--hero-bg", p.darkHero);
    root.style.setProperty("--hero-ink", heroIsLight ? "#18181b" : "#f5f9f6");
    root.style.setProperty(
      "--hero-muted",
      heroIsLight ? "rgba(24, 24, 27, 0.68)" : "rgba(245, 249, 246, 0.66)",
    );
    root.style.setProperty(
      "--hero-line",
      heroIsLight ? "rgba(24, 24, 27, 0.14)" : "rgba(255, 255, 255, 0.12)",
    );
    root.style.setProperty("--brand-mint", p.darkAccent);
    root.style.setProperty("--brand-mint-strong", p.darkAccent);
    root.style.setProperty("--brand-accent-ink", p.darkAccentInk);
    root.style.setProperty("--accent", p.darkAccent);
    root.style.setProperty("--accent-ink", p.darkAccentInk);
    root.style.setProperty("--positive", p.darkPositive);
    root.style.setProperty("--positive-soft", p.darkPositiveSoft);
    root.style.setProperty("--positive-bar", p.darkPositive);
    root.style.setProperty("--pastel-mint", p.darkPositiveSoft);
    root.style.setProperty("--pastel-mint-ink", p.darkAccent);
    root.style.setProperty("--mint-pill", p.darkPositiveSoft);
    root.style.setProperty("--tile-bg", p.darkSubtle);
    root.style.setProperty("--tile-fg", `color-mix(in srgb, ${p.darkAccent} 32%, #a8b3ad)`);
  } else {
    const heroIsLight = isLightHex(p.hero);
    root.style.setProperty("--bg-canvas", p.canvas);
    root.style.setProperty("--bg-surface", "#ffffff");
    root.style.setProperty("--bg-subtle", p.subtle);
    root.style.setProperty("--bg-hover", p.hover);
    root.style.setProperty("--hero-bg", p.hero);
    root.style.setProperty("--hero-ink", p.heroInk);
    root.style.setProperty(
      "--hero-muted",
      heroIsLight ? "rgba(33, 24, 5, 0.68)" : "rgba(250, 251, 246, 0.66)",
    );
    root.style.setProperty(
      "--hero-line",
      heroIsLight ? "rgba(33, 24, 5, 0.14)" : "rgba(250, 251, 246, 0.12)",
    );
    root.style.setProperty("--brand-mint", p.accent);
    root.style.setProperty("--brand-mint-strong", p.positive);
    root.style.setProperty("--brand-accent-ink", p.accentInk);
    root.style.setProperty("--accent", p.hero);
    root.style.setProperty("--accent-ink", p.heroInk);
    root.style.setProperty("--positive", p.positive);
    root.style.setProperty("--positive-soft", p.positiveSoft);
    root.style.setProperty("--positive-bar", p.positive);
    root.style.setProperty("--pastel-mint", p.chipBg);
    root.style.setProperty("--pastel-mint-ink", p.chipInk);
    root.style.setProperty("--mint-pill", p.chipBg);
    root.style.setProperty("--tile-bg", p.subtle);
    root.style.setProperty("--tile-fg", `color-mix(in srgb, ${p.tileFg} 62%, ${p.subtle})`);
  }
}

export function PaletteProvider({ children }: { children: ReactNode }) {
  const { resolvedTheme } = useTheme();
  const [paletteId, setPaletteState] = useState<string>(() => {
    if (typeof window === "undefined") return DEFAULT_PALETTE_ID;
    return findPalette(window.localStorage.getItem(PALETTE_STORAGE_KEY)).id;
  });

  const setPaletteId = useCallback((id: string) => {
    const valid = findPalette(id).id;
    setPaletteState(valid);
    try {
      window.localStorage.setItem(PALETTE_STORAGE_KEY, valid);
    } catch {
      // Ignore storage quota / privacy mode errors
    }
  }, []);

  useEffect(() => {
    applyPaletteVars(paletteId, resolvedTheme === "dark");
  }, [paletteId, resolvedTheme]);

  return (
    <PaletteContext.Provider value={{ paletteId, setPaletteId }}>
      {children}
    </PaletteContext.Provider>
  );
}
