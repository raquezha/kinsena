"use client";

import { RefreshCw } from "lucide-react";
import { useRouter } from "next/navigation";
import { useEffect, useRef, useState } from "react";
import { isIOSDevice } from "@/lib/ios-device";

const THRESHOLD = 58;
const MAX_PULL = 86;

export function PullToRefresh() {
  const router = useRouter();
  const startY = useRef<number | null>(null);
  const startX = useRef(0);
  const pulling = useRef(false);
  const pullRef = useRef(0);
  const refreshingRef = useRef(false);
  const [pull, setPull] = useState(0);
  const [isDragging, setIsDragging] = useState(false);
  const [refreshing, setRefreshing] = useState(false);

  const updatePull = (next: number) => {
    pullRef.current = next;
    setPull(next);
  };

  useEffect(() => {
    const ios = isIOSDevice(navigator);

    const onTouchStart = (e: TouchEvent) => {
      if (refreshingRef.current || window.scrollY > 0) return;
      const target = e.target as HTMLElement | null;
      if (target?.closest('[role="dialog"], [data-vaul-drawer], input, select, textarea')) {
        return;
      }
      startY.current = e.touches[0]?.clientY ?? null;
      startX.current = e.touches[0]?.clientX ?? 0;
      pulling.current = false;
    };

    const onTouchMove = (e: TouchEvent) => {
      if (startY.current === null || refreshingRef.current) return;
      if (window.scrollY > 0) {
        startY.current = null;
        pulling.current = false;
        setIsDragging(false);
        updatePull(0);
        return;
      }
      const touch = e.touches[0];
      const dy = (touch?.clientY ?? 0) - startY.current;
      const dx = (touch?.clientX ?? 0) - startX.current;
      if (dy <= 0) {
        if (pulling.current) {
          pulling.current = false;
          setIsDragging(false);
          updatePull(0);
        }
        return;
      }
      // iOS: a sideways swipe (payday pills, palette rows) is not a pull.
      if (ios && !pulling.current && Math.abs(dx) > dy) {
        startY.current = null;
        return;
      }
      // iOS rubber-bands the whole page when a drag starts at the top, which drags the
      // fixed indicator along and can cancel the touch. Holding the drag keeps it still.
      if (ios && e.cancelable) e.preventDefault();
      pulling.current = true;
      setIsDragging(true);
      updatePull(Math.min(MAX_PULL, dy * 0.48));
    };

    const reset = () => {
      startY.current = null;
      pulling.current = false;
      setIsDragging(false);
      updatePull(0);
    };

    const finish = (allowTrigger: boolean) => {
      if (startY.current === null) return;
      const triggered = allowTrigger && pulling.current && pullRef.current >= THRESHOLD;
      startY.current = null;
      pulling.current = false;
      setIsDragging(false);
      if (triggered) {
        refreshingRef.current = true;
        setRefreshing(true);
        updatePull(50);
        window.dispatchEvent(new CustomEvent("kinsena:refresh"));
        router.refresh();
        window.setTimeout(() => {
          refreshingRef.current = false;
          setRefreshing(false);
          updatePull(0);
        }, 650);
      } else {
        updatePull(0);
      }
    };

    const onTouchEnd = () => finish(true);
    // iOS can end a top-edge drag with touchcancel instead of touchend; still honour a
    // pull that already passed the threshold.
    const onTouchCancel = () => (ios ? finish(true) : reset());

    window.addEventListener("touchstart", onTouchStart, { passive: true });
    window.addEventListener("touchmove", onTouchMove, { passive: !ios });
    window.addEventListener("touchend", onTouchEnd, { passive: true });
    window.addEventListener("touchcancel", onTouchCancel, { passive: true });
    return () => {
      window.removeEventListener("touchstart", onTouchStart);
      window.removeEventListener("touchmove", onTouchMove);
      window.removeEventListener("touchend", onTouchEnd);
      window.removeEventListener("touchcancel", onTouchCancel);
    };
  }, [router]);

  if (pull <= 2 && !refreshing) return null;

  const ready = pull >= THRESHOLD || refreshing;
  const rotate = refreshing ? 0 : Math.min(270, pull * 4);

  return (
    <div
      aria-live="polite"
      data-pull-indicator=""
      className="pointer-events-none fixed inset-x-0 top-[var(--safe-top)] z-40 flex justify-center md:hidden"
      style={{
        transform: "translateY(" + Math.max(0, pull - 28) + "px)",
        opacity: Math.min(1, pull / 32),
        transition: isDragging ? "none" : "transform 220ms ease, opacity 220ms ease",
      }}
    >
      <div className="surface-popover flex h-9 w-9 items-center justify-center rounded-full bg-[var(--bg-surface)] text-[var(--ink)]">
        <RefreshCw
          className={refreshing ? "h-4 w-4 animate-spin text-[var(--positive)]" : "h-4 w-4"}
          strokeWidth={2.1}
          style={{
            transform: refreshing ? undefined : "rotate(" + rotate + "deg)",
            color: ready ? "var(--positive)" : undefined,
          }}
        />
      </div>
    </div>
  );
}
