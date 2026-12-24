import { useReducedMotion } from "motion/react";

export function useMotionTiming() {
  const reduced = useReducedMotion();
  return {
    selection: { duration: reduced ? 0 : 0.16, ease: "easeOut" as const },
    fade: { duration: reduced ? 0 : 0.12, ease: "easeOut" as const },
    progress: { duration: reduced ? 0 : 0.2, ease: "easeOut" as const },
  };
}
