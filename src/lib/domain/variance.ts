import type { CurrencyCode } from './currency.ts';
import { isRoutedDecision } from './decision.ts';
import { hasKnownAmount, type RouteItem } from './models.ts';
import { formatMoney } from './money.ts';

type VarianceInput = Pick<RouteItem, 'decision' | 'fullAmountExpr' | 'fullAmount' | 'chosenAmount'>;

/** Returns the active checklist display amount (full for pending/skipped, chosen when decided). */
export function resolveCardAmount(item: VarianceInput): number | null {
	if (item.decision === 'PENDING' || item.decision === 'SKIPPED') {
		return hasKnownAmount(item) ? item.fullAmount : null;
	}
	return item.chosenAmount;
}

/**
 * Returns a short variance label when a routed item differs from its full amount,
 * or null when pending, skipped, unknown, or routed at exact full amount.
 */
export function formatRouteVariance(item: VarianceInput, currency: CurrencyCode): string | null {
	if (!isRoutedDecision(item.decision) || !hasKnownAmount(item)) {
		return null;
	}
	const diff = item.chosenAmount - item.fullAmount;
	if (diff === 0) {
		return null;
	}
	if (diff < 0) {
		return `${formatMoney(Math.abs(diff), currency)} under full`;
	}
	return `+${formatMoney(diff, currency)} over full`;
}
