"use client";

import { motion } from "motion/react";

const CALM_EASE = [0.22, 1, 0.36, 1] as const;

export function EmptyRoutedArt({ done = true }: { done?: boolean }) {
  return (
    <motion.div
      initial={{ opacity: 0, scale: 0.92, y: 6 }}
      animate={{ opacity: 1, scale: 1, y: 0 }}
      transition={{ duration: 0.42, ease: CALM_EASE }}
      className="mx-auto mb-3 flex items-center justify-center"
      aria-hidden="true"
    >
      <svg
        width="160"
        height="96"
        viewBox="0 0 160 96"
        fill="none"
        xmlns="http://www.w3.org/2000/svg"
      >
        {/* Soft grounding cushion & halo */}
        <ellipse
          cx="78"
          cy="82"
          rx="52"
          ry="7"
          fill="var(--bg-subtle)"
        />
        <circle
          cx="78"
          cy="48"
          r="35"
          fill="var(--positive-soft)"
          opacity={done ? 0.55 : 0.25}
        />

        {/* Tail curling softly up behind the left side */}
        <path
          d="M46 72C33 72 28 63 29 54C30 48 34 45 36 47"
          stroke="var(--line)"
          strokeWidth="10.5"
          strokeLinecap="round"
        />
        <path
          d="M46 72C33 72 28 63 29 54C30 48 34 45 36 47"
          stroke="var(--bg-surface)"
          strokeWidth="7.5"
          strokeLinecap="round"
        />

        {/* Curled cat body */}
        <path
          d="M44 68C44 50 61 42 82 42C102 42 114 52 114 68C114 75 107 79 96 79H60C49 79 44 74 44 68Z"
          fill="var(--bg-surface)"
          stroke="var(--line)"
          strokeWidth="1.5"
        />

        {/* Back/side cozy tabby stripes */}
        <path
          d="M84 44.5C86 48 86 52 84.5 55"
          stroke="var(--bg-hover)"
          strokeWidth="3.2"
          strokeLinecap="round"
        />
        <path
          d="M93 45.5C95 49 95 52.5 93.5 55.5"
          stroke="var(--bg-hover)"
          strokeWidth="3.2"
          strokeLinecap="round"
        />

        {/* Cute ears */}
        <path
          d="M52 44L54 25C54.3 22.8 56.9 22 58.3 23.6L67 34"
          fill="var(--bg-surface)"
          stroke="var(--line)"
          strokeWidth="1.5"
          strokeLinejoin="round"
        />
        <path
          d="M55.8 39L56.9 29.2L62.5 35.5Z"
          fill="var(--brand-mint)"
          opacity={done ? 0.78 : 0.45}
        />

        <path
          d="M90 44L88 25C87.7 22.8 85.1 22 83.7 23.6L75 34"
          fill="var(--bg-surface)"
          stroke="var(--line)"
          strokeWidth="1.5"
          strokeLinejoin="round"
        />
        <path
          d="M86.2 39L85.1 29.2L79.5 35.5Z"
          fill="var(--brand-mint)"
          opacity={done ? 0.78 : 0.45}
        />

        {/* Head resting gently over front paws */}
        <ellipse
          cx="71"
          cy="49"
          rx="21"
          ry="17"
          fill="var(--bg-surface)"
          stroke="var(--line)"
          strokeWidth="1.5"
        />

        {/* Subtle forehead mark */}
        <path
          d="M68 35.5V39.5M71 34.5V40M74 35.5V39.5"
          stroke="var(--bg-hover)"
          strokeWidth="2"
          strokeLinecap="round"
        />

        {/* Rosy palette-reactive cheeks */}
        <ellipse
          cx="59"
          cy="53.5"
          rx="3.6"
          ry="2"
          fill="var(--brand-mint)"
          opacity={done ? 0.45 : 0.2}
        />
        <ellipse
          cx="83"
          cy="53.5"
          rx="3.6"
          ry="2"
          fill="var(--brand-mint)"
          opacity={done ? 0.45 : 0.2}
        />

        {/* Eyes: peaceful happy arcs when done, calm curious dots when empty */}
        {done ? (
          <>
            <path
              d="M59.5 48.5C60.8 46.2 63.7 46.2 65 48.5"
              stroke="var(--ink)"
              strokeWidth="2"
              strokeLinecap="round"
            />
            <path
              d="M77 48.5C78.3 46.2 81.2 46.2 82.5 48.5"
              stroke="var(--ink)"
              strokeWidth="2"
              strokeLinecap="round"
            />
          </>
        ) : (
          <>
            <circle cx="62.2" cy="48.5" r="2" fill="var(--ink)" />
            <circle cx="79.8" cy="48.5" r="2" fill="var(--ink)" />
          </>
        )}

        {/* Tiny nose & soft cat mouth */}
        <path
          d="M69.3 51.6C70.3 50.8 71.7 50.8 72.7 51.6C72.2 52.8 71.6 53.3 71 53.3C70.4 53.3 69.8 52.8 69.3 51.6Z"
          fill="var(--positive-bar)"
        />
        <path
          d="M67.5 54.6C68.5 55.9 70.1 55.9 71 54.2C71.9 55.9 73.5 55.9 74.5 54.6"
          stroke="var(--ink-muted)"
          strokeWidth="1.4"
          strokeLinecap="round"
        />

        {/* Whiskers */}
        <path
          d="M47 49.5L53 50.5M46.5 53.5L52.8 53M89 50.5L95 49.5M89.2 53L95.5 53.5"
          stroke="var(--line)"
          strokeWidth="1.35"
          strokeLinecap="round"
        />

        {/* Front tucked paws */}
        <ellipse
          cx="62"
          cy="76.5"
          rx="6.5"
          ry="3.6"
          fill="var(--bg-surface)"
          stroke="var(--line)"
          strokeWidth="1.4"
        />
        <ellipse
          cx="82"
          cy="76.5"
          rx="6.5"
          ry="3.6"
          fill="var(--bg-surface)"
          stroke="var(--line)"
          strokeWidth="1.4"
        />

        {/* Palette-reactive sparkles */}
        <path
          d="M27 31L28.5 35L32.5 36.5L28.5 38L27 42L25.5 38L21.5 36.5L25.5 35L27 31Z"
          fill="var(--brand-mint)"
          opacity={done ? 0.85 : 0.38}
        />
        <circle
          cx="129"
          cy="56"
          r="3"
          fill="var(--positive-bar)"
          opacity={done ? 0.55 : 0.25}
        />
        <path
          d="M126 37L127 39.6L129.6 40.6L127 41.6L126 44.2L125 41.6L122.4 40.6L125 39.6L126 37Z"
          fill="var(--positive-bar)"
          opacity={done ? 0.72 : 0.3}
        />

        {/* Top-right completion badge */}
        <circle
          cx="111"
          cy="24"
          r="11.5"
          fill={done ? "var(--brand-mint)" : "var(--bg-subtle)"}
          stroke="var(--bg-surface)"
          strokeWidth="2.5"
        />
        {done ? (
          <path
            d="M106.2 24.3L109.4 27.4L116 20.8"
            stroke="var(--brand-accent-ink)"
            strokeWidth="2.3"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        ) : (
          <path
            d="M111 20V28M107 24H115"
            stroke="var(--ink-muted)"
            strokeWidth="2"
            strokeLinecap="round"
          />
        )}
      </svg>
    </motion.div>
  );
}
