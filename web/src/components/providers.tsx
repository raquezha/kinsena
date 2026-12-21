"use client";

import { MotionConfig } from "motion/react";
import { ThemeProvider } from "next-themes";
import { type ReactNode, useEffect } from "react";
import { PaletteProvider } from "./palette-provider";

export function Providers({ children }: { children: ReactNode }) {
  useEffect(() => {
    if ("serviceWorker" in navigator) {
      void navigator.serviceWorker.register("/sw.js").catch(() => {
        // ignore in insecure dev origins
      });
    }
  }, []);

  return (
    <ThemeProvider attribute="class" defaultTheme="light" enableSystem disableTransitionOnChange>
      <PaletteProvider>
        <MotionConfig reducedMotion="user">{children}</MotionConfig>
      </PaletteProvider>
    </ThemeProvider>
  );
}
