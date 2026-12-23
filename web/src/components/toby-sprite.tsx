"use client";

import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import {
  tobyBackgroundPosition,
  tobyCycleDurationMs,
  tobyFrameAt,
  tobyFrameIndex,
  tobyTotalSteps,
  tobyWidth,
  type TobyMood,
} from "@/lib/toby-sprite";

export { TOBY_MOODS, type TobyMood } from "@/lib/toby-sprite";

const REDUCED_QUERY = "(prefers-reduced-motion: reduce)";
function subscribeReduced(cb: () => void) {
  const mq = window.matchMedia(REDUCED_QUERY);
  mq.addEventListener("change", cb);
  return () => mq.removeEventListener("change", cb);
}
const getReduced = () => window.matchMedia(REDUCED_QUERY).matches;

export function usePrefersReducedMotion(): boolean {
  return useSyncExternalStore(subscribeReduced, getReduced, () => false);
}

type Props = {
  mood: TobyMood;
  /** Height in px; width follows the 192:208 frame ratio. */
  size: number;
  fps?: number;
  /** Freeze on one frame: no interval, no animation frame, no CSS animation (0% CPU). */
  staticFrame?: number;
  paused?: boolean;
  /** How many times to play the mood before holding still. Default: endless. */
  cycles?: number;
  /** Frame to hold after the last cycle (default: the mood's last frame). */
  restFrame?: number;
  /** Fires once when a finite animation has played all its cycles. */
  onComplete?: () => void;
  className?: string;
  /** Accessible name; omitted means decorative. */
  label?: string;
};

/**
 * One Toby sprite. Endless by default for backwards compatibility, but callers should prefer
 * `staticFrame` (rest) or a finite `cycles` (a beat) so he is not animating forever.
 * Under prefers-reduced-motion it never animates; finite animations still call onComplete
 * after their normal duration so state machines keep moving.
 */
export function TobySprite(props: Props) {
  // Restart cleanly whenever the animation definition changes.
  const key = [props.mood, props.fps, props.cycles, props.staticFrame, props.restFrame].join("|");
  return <TobySpriteInner key={key} {...props} />;
}

function TobySpriteInner({
  mood,
  size,
  fps = 7,
  staticFrame,
  paused = false,
  cycles = Infinity,
  restFrame,
  onComplete,
  className,
  label,
}: Props) {
  const reduced = usePrefersReducedMotion();
  const [step, setStep] = useState(0);
  const completeRef = useRef(onComplete);
  useEffect(() => {
    completeRef.current = onComplete;
  });

  const frozen = staticFrame !== undefined || paused || reduced;
  const total = tobyTotalSteps(mood, cycles);
  const finite = Number.isFinite(total);

  useEffect(() => {
    if (staticFrame !== undefined || paused) return;
    if (reduced) {
      // No motion, but a finite beat still ends on schedule.
      if (!finite) return;
      const id = window.setTimeout(() => completeRef.current?.(), tobyCycleDurationMs(mood, fps, cycles));
      return () => window.clearTimeout(id);
    }
    let n = 0;
    const id = window.setInterval(() => {
      n += 1;
      if (finite && n >= total) {
        window.clearInterval(id);
        setStep(n);
        completeRef.current?.();
      } else {
        setStep(n);
      }
    }, 1000 / Math.max(1, fps));
    return () => window.clearInterval(id);
  }, [staticFrame, paused, reduced, finite, total, fps, mood, cycles]);

  const frame = frozen
    ? tobyFrameIndex(mood, staticFrame ?? restFrame ?? 0)
    : tobyFrameAt(mood, step, { cycles, restFrame });
  const animating = !frozen && !(finite && step >= total);

  return (
    <span
      role={label ? "img" : undefined}
      aria-label={label}
      aria-hidden={label ? undefined : true}
      className={className}
      data-toby-sprite={mood}
      data-toby-animating={animating ? "true" : "false"}
      data-toby-frame={frame}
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
