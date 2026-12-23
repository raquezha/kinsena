"use client";

import { useEffect, useState } from "react";
import {
  tobyBackgroundPosition,
  tobyWidth,
  type TobyMood,
} from "@/lib/toby-sprite";

export { TOBY_MOODS, type TobyMood } from "@/lib/toby-sprite";

export function TobySprite({
  mood,
  size,
  fps = 7,
  paused = false,
  className,
  label,
}: {
  mood: TobyMood;
  /** Height in px; width follows the 192:208 frame ratio. */
  size: number;
  fps?: number;
  paused?: boolean;
  className?: string;
  /** Accessible name; omitted means decorative. */
  label?: string;
}) {
  const [tick, setTick] = useState(0);
  const [reduced, setReduced] = useState(false);

  useEffect(() => {
    const mq = window.matchMedia("(prefers-reduced-motion: reduce)");
    const update = () => setReduced(mq.matches);
    update();
    mq.addEventListener("change", update);
    return () => mq.removeEventListener("change", update);
  }, []);

  useEffect(() => {
    if (paused || reduced) return;
    const id = window.setInterval(() => setTick((t) => t + 1), 1000 / Math.max(1, fps));
    return () => window.clearInterval(id);
  }, [paused, reduced, fps, mood]);

  const frame = paused || reduced ? 0 : tick;

  return (
    <span
      role={label ? "img" : undefined}
      aria-label={label}
      aria-hidden={label ? undefined : true}
      className={className}
      style={{
        display: "inline-block",
        flexShrink: 0,
        width: tobyWidth(size),
        height: size,
        backgroundImage: 'url("/toby-sheet.webp")',
        backgroundRepeat: "no-repeat",
        backgroundSize: "800% 1100%",
        backgroundPosition: tobyBackgroundPosition(mood, frame),
      }}
    />
  );
}
