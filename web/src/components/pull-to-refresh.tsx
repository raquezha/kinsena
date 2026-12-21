"use client";

import { RefreshCw } from "lucide-react";
import { useRouter } from "next/navigation";
import { useEffect, useRef, useState } from "react";

const THRESHOLD = 58;
const MAX_PULL = 86;

export function PullToRefresh() {
  const router = useRouter();
  const startY = useRef<number | null>(null);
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
    const onTouchStart = (e: TouchEvent) => {
      if (refreshingRef.current || window.scrollY > 0) return;
      const target = e.target as HTMLElement | null;
      if (target?.closest('[role="dialog"], [data-vaul-drawer], input, select, textarea')) {
        return;
      }
      startY.current = e.touches[0]?.clientY ?? null;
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
      const dy = (e.touches[0]?.clientY ?? 0) - startY.current;
      if (dy <= 0) {
        if (pulling.current) {
          pulling.current = false;
          setIsDragging(false);
          updatePull(0);
        }
        return;
      }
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

    const onTouchEnd = () => {
      if (startY.current === null) return;
      const triggered = pulling.current && pullRef.current >= THRESHOLD;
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

    window.addEventListener("touchstart", onTouchStart, { passive: true });
    window.addEventListener("touchmove", onTouchMove, { passive: true });
    window.addEventListener("touchend", onTouchEnd, { passive: true });
    window.addEventListener("touchcancel", reset, { passive: true });
    return () => {
      window.removeEventListener("touchstart", onTouchStart);
      window.removeEventListener("touchmove", onTouchMove);
      window.removeEventListener("touchend", onTouchEnd);
      window.removeEventListener("touchcancel", reset);
    };
  }, [router]);

  if (pull <= 2 && !refreshing) return null;

  const ready = pull >= THRESHOLD || refreshing;
  const rotate = refreshing ? 0 : Math.min(270, pull * 4);

  return (
    <div
      aria-live="polite"
      className="pointer-events-none fixed inset-x-0 top-0 z-40 flex justify-center md:hidden"
      style={{
        transform: `translateY(${Math.max(0, pull - 28)}px)`,
        opacity: Math.min(1, pull / 32),
        transition: isDragging ? "none" : "transform 220ms ease, opacity 220ms ease",
      }}
    >
      <div className="surface-popover flex h-9 w-9 items-center justify-center rounded-full bg-[var(--bg-surface)] text-[var(--ink)]">
        <RefreshCw
          className={refreshing ? "h-4 w-4 animate-spin text-[var(--positive)]" : "h-4 w-4"}
          strokeWidth={2.1}
          style={{
            transform: refreshing ? undefined : `rotate(${rotate}deg)`,
            color: ready ? "var(--positive)" : undefined,
          }}
        />
      </div>
    </div>
  );
}
