"use client";

import { AnimatePresence, motion } from "motion/react";
import { useCallback, useEffect, useReducer, useRef, useState, useSyncExternalStore, type PointerEvent as ReactPointerEvent } from "react";
import { TobySprite, usePrefersReducedMotion } from "@/components/toby-sprite";
import {
  TOBY_INITIAL,
  tobyIdleDelayMs,
  tobyPickIdle,
  tobyReduce,
} from "@/lib/toby-behavior";
import { TOBY_REST } from "@/lib/toby-sprite";

const POS_KEY = "kinsena.toby.pos";
const DRAG_THRESHOLD = 5;
const MARGIN = 8;
const QUIPS = ["meow", "bills paid?", "payday soon?", "all good", "nap time", "hmm..."];
const DOCK_SIZE = 76;
const RAIL_SIZE = 52;
const FLOAT_SIZE = 76;

type Pos = { x: number; y: number };
type Dock = { x: number; y: number; size: number };

const noopSubscribe = () => () => {};
function subscribeDesktop(cb: () => void) {
  const mq = window.matchMedia("(min-width: 768px)");
  mq.addEventListener("change", cb);
  return () => mq.removeEventListener("change", cb);
}
const getDesktop = () => window.matchMedia("(min-width: 768px)").matches;

function readSavedPos(): Pos | null {
  try {
    const raw = window.localStorage.getItem(POS_KEY);
    if (!raw) return null;
    const p = JSON.parse(raw) as Partial<Pos>;
    if (typeof p.x === "number" && typeof p.y === "number" && Number.isFinite(p.x) && Number.isFinite(p.y)) {
      return { x: p.x, y: p.y };
    }
  } catch {}
  return null;
}

function clampPos(p: Pos, size: number): Pos {
  const w = Math.round((size * 192) / 208);
  const maxX = Math.max(MARGIN, window.innerWidth - w - MARGIN);
  const maxY = Math.max(MARGIN, window.innerHeight - size - MARGIN);
  return {
    x: Math.min(maxX, Math.max(MARGIN, p.x)),
    y: Math.min(maxY, Math.max(MARGIN, p.y)),
  };
}

/**
 * Toby, docked at the bottom of the left sidebar. Drag him anywhere; double-click
 * (or the hover "dock" control) sends him home. Clicking him makes him talk.
 *
 * Future AI chat: pass `onOpenChat` and it runs on tap instead of the quips, or pass
 * `speech` to drive the bubble from outside.
 */
export function TobyCompanion({
  collapsed = false,
  onOpenChat,
  speech,
}: {
  collapsed?: boolean;
  onOpenChat?: () => void;
  speech?: string | null;
}) {
  const mounted = useSyncExternalStore(noopSubscribe, () => true, () => false);
  const desktop = useSyncExternalStore(subscribeDesktop, getDesktop, () => false);
  const [pos, setPos] = useState<Pos | null>(() =>
    typeof window === "undefined" ? null : readSavedPos(),
  );
  const [dock, setDock] = useState<Dock | null>(null);
  const [state, dispatch] = useReducer(tobyReduce, TOBY_INITIAL);
  const reduced = usePrefersReducedMotion();
  const [bubble, setBubble] = useState<{ text: string; thinking: boolean } | null>(null);
  const [quipIdx, setQuipIdx] = useState(0);
  const drag = useRef<{ id: number; sx: number; sy: number; ox: number; oy: number; moved: boolean } | null>(null);
  const timers = useRef<number[]>([]);

  // Bubble timers: cancelled on every new click/drag/dock so they never stack, and on unmount.
  const clearTimers = useCallback(() => {
    timers.current.forEach((t) => window.clearTimeout(t));
    timers.current = [];
  }, []);
  const later = (fn: () => void, ms: number) => {
    timers.current.push(window.setTimeout(fn, ms));
  };

  useEffect(() => clearTimers, [clearTimers]);

  // Calm idle: while lying still, wait 20-35s, then play ONE brief beat. The effect cleanup
  // cancels the pending timer whenever the phase changes or Toby unmounts.
  useEffect(() => {
    if (state.phase !== "resting" || reduced) return;
    const id = window.setTimeout(() => dispatch({ type: "idle", anim: tobyPickIdle() }), tobyIdleDelayMs());
    return () => window.clearTimeout(id);
  }, [state.phase, state.epoch, reduced]);

  const settle = useCallback(() => dispatch({ type: "done" }), []);

  // Track the visible dock slot in the sidebar (expanded, collapsed, or tablet rail).
  const measureDock = useCallback(() => {
    const slots = Array.from(document.querySelectorAll<HTMLElement>("[data-toby-dock]"));
    const slot = slots.find((el) => el.getClientRects().length > 0 && getComputedStyle(el).display !== "none");
    if (!slot) {
      setDock(null);
      return;
    }
    const r = slot.getBoundingClientRect();
    const size = slot.dataset.tobyDock === "rail" || collapsed ? RAIL_SIZE : DOCK_SIZE;
    setDock({ x: r.left + (r.width - Math.round((size * 192) / 208)) / 2, y: r.bottom - size, size });
  }, [collapsed]);

  useEffect(() => {
    if (!mounted) return;
    const raf = window.requestAnimationFrame(measureDock);
    const t = window.setTimeout(measureDock, 260); // after the sidebar width transition
    window.addEventListener("resize", measureDock);
    return () => {
      window.cancelAnimationFrame(raf);
      window.clearTimeout(t);
      window.removeEventListener("resize", measureDock);
    };
  }, [mounted, measureDock, desktop]);

  // Keep a floating Toby inside the viewport on resize.
  useEffect(() => {
    const onResize = () => setPos((p) => (p ? clampPos(p, FLOAT_SIZE) : p));
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);



  const floating = pos !== null;
  const size = floating ? FLOAT_SIZE : (dock?.size ?? DOCK_SIZE);
  const at = floating ? clampPos(pos, FLOAT_SIZE) : dock ? { x: dock.x, y: dock.y } : null;

  const dockHome = useCallback(() => {
    setPos(null);
    try {
      window.localStorage.removeItem(POS_KEY);
    } catch {}
    clearTimers();
    dispatch({ type: "dockHome" });
  }, [clearTimers]);

  const talk = () => {
    if (onOpenChat) {
      onOpenChat();
      return;
    }
    const text = QUIPS[quipIdx % QUIPS.length];
    setQuipIdx((i) => i + 1);
    clearTimers();
    dispatch({ type: "click" });
    setBubble({ text: "", thinking: true });
    later(() => setBubble({ text, thinking: false }), 650);
    later(() => setBubble(null), 650 + 2400);
  };

  const onPointerDown = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (e.button !== 0 || !at) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    drag.current = { id: e.pointerId, sx: e.clientX, sy: e.clientY, ox: at.x, oy: at.y, moved: false };
  };

  const onPointerMove = (e: ReactPointerEvent<HTMLDivElement>) => {
    const d = drag.current;
    if (!d || d.id !== e.pointerId) return;
    const dx = e.clientX - d.sx;
    const dy = e.clientY - d.sy;
    if (!d.moved && Math.hypot(dx, dy) < DRAG_THRESHOLD) return;
    if (!d.moved) {
      d.moved = true;
      clearTimers();
      dispatch({ type: "dragStart" });
      setBubble(null);
    }
    setPos(clampPos({ x: d.ox + dx, y: d.oy + dy }, FLOAT_SIZE));
  };

  const onPointerUp = (e: ReactPointerEvent<HTMLDivElement>) => {
    const d = drag.current;
    if (!d || d.id !== e.pointerId) return;
    drag.current = null;
    try {
      e.currentTarget.releasePointerCapture(e.pointerId);
    } catch {}
    if (!d.moved) {
      talk();
      return;
    }
    const next = clampPos({ x: d.ox + (e.clientX - d.sx), y: d.oy + (e.clientY - d.sy) }, FLOAT_SIZE);
    setPos(next);
    try {
      window.localStorage.setItem(POS_KEY, JSON.stringify(next));
    } catch {}
    clearTimers();
    dispatch({ type: "drop" });
    setBubble({ text: "meow", thinking: false });
    later(() => setBubble(null), 2200);
  };

  if (!mounted || !desktop || !at) return null;

  const dragging = state.phase === "dragging";
  const anim = state.anim;
  const shownBubble =
    speech === undefined ? bubble : speech === null ? null : { text: speech, thinking: false };
  const bubbleBelow = at.y < 64;
  const bubbleRight = at.x > window.innerWidth - 180;

  return (
    <div
      className="group fixed z-[35] touch-none select-none"
      style={{ left: at.x, top: at.y, cursor: dragging ? "grabbing" : "grab" }}
      data-toby-companion={floating ? "floating" : "docked"}
      data-toby-state={state.phase}
    >
      <div
        role="button"
        tabIndex={0}
        aria-label="Toby. Click to talk, drag to move, double-click to send him back to the sidebar."
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={() => {
          if (drag.current?.moved) dispatch({ type: "drop" });
          drag.current = null;
        }}
        onDoubleClick={floating ? dockHome : undefined}
        onKeyDown={(e) => {
          if (e.key === "Enter" || e.key === " ") {
            e.preventDefault();
            talk();
          } else if (e.key === "Escape" && floating) {
            dockHome();
          }
        }}
        className={`relative rounded-[14px] outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)] ${
          dragging ? "drop-shadow-[0_10px_14px_rgba(0,0,0,0.22)]" : ""
        }`}
      >
        {anim ? (
          <TobySprite
            key={state.epoch}
            mood={anim.mood}
            size={size}
            fps={anim.fps}
            cycles={anim.cycles}
            restFrame={0}
            onComplete={settle}
          />
        ) : (
          <TobySprite mood={TOBY_REST.mood} size={size} staticFrame={TOBY_REST.frame} />
        )}
      </div>

      {floating && !dragging && (
        <button
          type="button"
          onClick={dockHome}
          aria-label="Send Toby back to the sidebar"
          title="Back to sidebar"
          className="absolute -top-1.5 -right-1.5 flex h-5 w-5 items-center justify-center rounded-full border border-[var(--line)] bg-[var(--bg-surface)] text-[var(--ink-muted)] opacity-0 shadow-sm transition-opacity group-hover:opacity-100 focus-visible:opacity-100"
        >
          <svg width="10" height="10" viewBox="0 0 10 10" fill="none" aria-hidden="true">
            <path d="M6.5 2 3.5 5l3 3" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round" />
          </svg>
        </button>
      )}

      <AnimatePresence>
        {shownBubble && !dragging && (
          <motion.div
            key="bubble"
            initial={{ opacity: 0, y: bubbleBelow ? -4 : 4, scale: 0.96 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, scale: 0.96 }}
            transition={{ duration: 0.18 }}
            role="status"
            aria-live="polite"
            className={`pointer-events-none absolute whitespace-nowrap rounded-full border border-[var(--line)] bg-[var(--bg-surface)] px-3 py-1.5 text-[12px] font-medium leading-none text-[var(--ink)] shadow-[var(--shadow-card)] ${
              bubbleBelow ? "top-full mt-2" : "bottom-full mb-2"
            } ${bubbleRight ? "right-0" : floating ? "left-1/2 -translate-x-1/2" : "left-0"}`}
          >
            {shownBubble.thinking ? (
              <span className="flex h-[12px] items-center gap-1" aria-label="Thinking">
                {[0, 1, 2].map((i) => (
                  <motion.span
                    key={i}
                    className="h-1.5 w-1.5 rounded-full bg-[var(--ink-muted)]"
                    animate={{ opacity: [0.3, 1, 0.3] }}
                    transition={{ duration: 0.9, repeat: Infinity, delay: i * 0.15 }}
                  />
                ))}
              </span>
            ) : (
              shownBubble.text
            )}
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}
