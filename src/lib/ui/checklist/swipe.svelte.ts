import { prefersReducedMotion, Spring } from 'svelte/motion';
import { springTo } from '../motion.ts';

const AXIS_LOCK_DISTANCE = 8;
const DELETE_DISTANCE = 96;
const DELETE_VELOCITY = -0.7; // px per ms, leftward
const REVEAL_OFFSET = -116;

/** Horizontal swipe-left-to-reveal-delete with a spring snap-back. Vertical drags scroll. */
export class SwipeToDelete {
	readonly offset = new Spring(0, { stiffness: 0.22, damping: 0.6, precision: 0.4 });
	#axis: 'idle' | 'pending' | 'x' | 'y' = 'idle';
	#startX = 0;
	#startY = 0;
	#lastX = 0;
	#lastTime = 0;
	#velocity = 0;
	/** True right after a swipe, so the click that follows is ignored. */
	swiped = false;
	revealed = $state(false);

	get progress(): number {
		return Math.min(1, -this.offset.current / DELETE_DISTANCE);
	}

	start(event: PointerEvent): void {
		if (event.button !== 0 || event.pointerType === 'mouse') return;
		this.#axis = 'pending';
		this.#startX = (this.#lastX = event.clientX) - (this.revealed ? REVEAL_OFFSET : 0);
		this.#startY = event.clientY;
		this.#lastTime = performance.now();
		this.swiped = false;
	}

	move(event: PointerEvent): void {
		if (this.#axis === 'pending') this.#lockAxis(event);
		if (this.#axis !== 'x') return;
		const dx = Math.min(0, event.clientX - this.#startX);
		void springTo(this.offset, dx, { instant: true });
		const now = performance.now();
		this.#velocity = (event.clientX - this.#lastX) / Math.max(1, now - this.#lastTime);
		this.#lastX = event.clientX;
		this.#lastTime = now;
	}

	#lockAxis(event: PointerEvent) {
		const dx = event.clientX - this.#startX;
		const dy = event.clientY - this.#startY;
		if (Math.hypot(dx, dy) < AXIS_LOCK_DISTANCE) return;
		this.#axis = Math.abs(dx) > Math.abs(dy) * 1.15 ? 'x' : 'y';
		if (this.#axis === 'x') {
			(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
		}
	}

	close(): void {
		this.revealed = false;
		void springTo(this.offset, 0, { instant: prefersReducedMotion.current });
	}

	/** Ends the gesture. Reveals the confirm delete button when past threshold. */
	async end(): Promise<boolean> {
		const wasSwiping = this.#axis === 'x';
		this.#axis = 'idle';
		if (!wasSwiping) return false;
		this.swiped = true;
		const shouldReveal = this.offset.current < -DELETE_DISTANCE || this.#velocity < DELETE_VELOCITY;
		if (!shouldReveal) {
			this.revealed = false;
			void springTo(this.offset, 0, { instant: prefersReducedMotion.current });
			return false;
		}
		this.revealed = true;
		await springTo(this.offset, REVEAL_OFFSET, { instant: prefersReducedMotion.current });
		return true;
	}
}
