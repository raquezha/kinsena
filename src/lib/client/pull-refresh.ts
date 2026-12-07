/** Pure helpers for pull-to-refresh gesture math (unit-tested). */

export const PULL_THRESHOLD_PX = 72;
export const PULL_MAX_PX = 112;

type PullTarget = {
	closest?: (selectors: string) => unknown;
};

export function canStartPull(input: {
	scrollY: number;
	touches: number;
	sheetOpen: boolean;
	busy: boolean;
	target: PullTarget | EventTarget | null;
}): boolean {
	if (input.busy || input.sheetOpen || input.touches !== 1) return false;
	if (input.scrollY > 1) return false;
	const el =
		input.target && typeof (input.target as PullTarget).closest === 'function'
			? (input.target as PullTarget)
			: null;
	if (!el?.closest) return true;
	if (el.closest('dialog[open], input, textarea, select, [data-no-pull]')) return false;
	return true;
}

export function pullDistance(startY: number, currentY: number): number {
	return Math.max(0, Math.min(PULL_MAX_PX, currentY - startY));
}

export function shouldRefresh(distance: number): boolean {
	return distance >= PULL_THRESHOLD_PX;
}

export function pullProgress(distance: number): number {
	return Math.min(1, distance / PULL_THRESHOLD_PX);
}
