import confetti from 'canvas-confetti';

const ACCENT_PALETTE = ['#e0c48a', '#f0d9a8', '#c9c2b4', '#ffffff', '#8a8478'];

function reducedMotion(): boolean {
	return typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;
}

/** Quiet side-cannon burst — used when a payday is finished. */
export function celebrateFinish(): void {
	if (typeof window === 'undefined' || reducedMotion()) return;

	const end = Date.now() + 1600;
	const colors = ACCENT_PALETTE;

	const frame = () => {
		if (Date.now() > end) return;

		void confetti({
			particleCount: 3,
			angle: 60,
			spread: 48,
			startVelocity: 48,
			origin: { x: 0, y: 0.65 },
			colors,
			zIndex: 80,
			disableForReducedMotion: true
		});
		void confetti({
			particleCount: 3,
			angle: 120,
			spread: 48,
			startVelocity: 48,
			origin: { x: 1, y: 0.65 },
			colors,
			zIndex: 80,
			disableForReducedMotion: true
		});

		requestAnimationFrame(frame);
	};

	frame();
}
