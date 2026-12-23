/** The Kinsena mark: theme-reactive Bricolage 15 with Fraunces 30 badge. */
export function BrandLogo({ size = 32 }: { size?: number }) {
  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 256 256"
      width={size}
      height={size}
      aria-hidden="true"
      className="block shrink-0 rounded-[24%]"
    >
      <rect
        x="2"
        y="2"
        width="252"
        height="252"
        rx="60"
        fill="var(--hero-bg)"
        stroke="var(--hero-line)"
        strokeWidth="4"
      />
      <text
        x="48"
        y="146"
        fontFamily="var(--font-bricolage), 'Bricolage Grotesque', system-ui, -apple-system, sans-serif"
        fontSize="146"
        fontWeight="800"
        letterSpacing="-8"
        fill="var(--hero-ink)"
      >
        15
      </text>
      <rect x="130" y="154" width="88" height="60" rx="14" fill="var(--brand-mint)" />
      <text
        x="174"
        y="200"
        textAnchor="middle"
        fontFamily="var(--font-fraunces), 'Fraunces', Georgia, serif"
        fontSize="46"
        fontWeight="700"
        letterSpacing="-2"
        fill="var(--brand-accent-ink)"
      >
        30
      </text>
    </svg>
  );
}
