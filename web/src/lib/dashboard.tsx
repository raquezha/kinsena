// Both screens use a period selector, a summary, and a list.
export const dashboardClass = "space-y-4 sm:space-y-5";
export const summaryClass = "surface-card p-5 sm:p-6";
export const summaryLabelClass = "font-sans text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ink-muted)]";

// Accept already formatted text so masked balances never reach the markup.
export function summaryAmount(formatted: string) {
  const parts = formatted.match(/^([^\d-]+)?(-?[\d,]+)(\.\d+)?$/);
  const [, symbol, whole, cents] = parts ?? [formatted, "", formatted, ""];
  return (
    <p className="font-display tabular mt-1 flex items-baseline leading-none font-bold tracking-[-0.035em] text-[var(--ink)]">
      {symbol && <span className="mr-0.5 text-[22px] font-semibold text-[var(--ink-muted)] sm:text-[26px]">{symbol}</span>}
      <span className="min-w-0 break-words text-[38px] sm:text-[44px]">{whole}</span>
      {cents && <span className="text-[19px] font-semibold text-[var(--ink-muted)] sm:text-[22px]">{cents}</span>}
    </p>
  );
}

export const dashboardSkeleton = (
  <div role="status" aria-label="Loading" className={dashboardClass}>
    <div aria-hidden="true" className="flex h-11 items-center justify-between">
      <div className="h-6 w-32 rounded-full bg-[var(--line)]" />
      <div className="h-9 w-24 rounded-full bg-[var(--line)]" />
    </div>
    <div aria-hidden="true" className="surface-card space-y-4 p-5 motion-safe:animate-pulse sm:p-6">
      <div className="h-3 w-24 rounded-full bg-[var(--line)]" />
      <div className="h-10 w-1/2 rounded-xl bg-[var(--line)]" />
      <div className="h-2 rounded-full bg-[var(--line)]" />
      <div className="h-6 w-2/3 rounded-lg bg-[var(--line)]" />
    </div>
    <div aria-hidden="true" className="surface-card divide-y divide-[var(--line)] px-5">
      {[0, 1, 2].map(i => (
        <div key={i} className="flex h-16 items-center justify-between">
          <div className="h-4 w-1/3 rounded-full bg-[var(--line)]" />
          <div className="h-4 w-16 rounded-full bg-[var(--line)]" />
        </div>
      ))}
    </div>
  </div>
);
