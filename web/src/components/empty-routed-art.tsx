"use client";

import { motion } from "motion/react";
import { TobySprite } from "@/components/toby-sprite";
import { useTobyEnabled } from "@/lib/toby-pref";

const CALM_EASE = [0.22, 1, 0.36, 1] as const;

export function EmptyRoutedArt({ done = true }: { done?: boolean }) {
  const tobyOn = useTobyEnabled();
  if (!tobyOn) return null;
  return (
    <motion.div
      initial={{ opacity: 0, scale: 0.92, y: 6 }}
      animate={{ opacity: 1, scale: 1, y: 0 }}
      transition={{ duration: 0.42, ease: CALM_EASE }}
      className="relative mx-auto mb-3 flex h-[112px] w-[160px] items-end justify-center"
      aria-hidden="true"
    >
      <span className="absolute bottom-0 left-1/2 h-[12px] w-[104px] -translate-x-1/2 rounded-[50%] bg-[var(--bg-subtle)]" />
      <TobySprite mood={done ? "sleep" : "tilt"} size={104} cycles={1} restFrame={0} className="relative" />
    </motion.div>
  );
}
