import {
	autoUpdate,
	computePosition,
	flip,
	offset,
	shift,
	size,
	type Placement,
	type Strategy
} from '@floating-ui/dom';

export type FloatingOptions = {
	placement?: Placement;
	/** Gap between reference and floating element, in px. */
	gap?: number;
	/** Match floating width to the reference element. */
	matchWidth?: boolean;
	strategy?: Strategy;
	/** Viewport padding for flip/shift collision checks. */
	padding?: number;
};

/**
 * Keeps a floating element anchored to a reference with flip/shift
 * collision handling. Returns a cleanup that stops auto-updates.
 */
export function attachFloating(
	reference: HTMLElement,
	floating: HTMLElement,
	options: FloatingOptions = {}
): () => void {
	const {
		placement = 'bottom-start',
		gap = 6,
		matchWidth = false,
		strategy = 'absolute',
		padding = 8
	} = options;

	floating.style.position = strategy;
	floating.style.top = '0';
	floating.style.left = '0';

	return autoUpdate(reference, floating, () => {
		void computePosition(reference, floating, {
			placement,
			strategy,
			middleware: [
				offset(gap),
				flip({ padding }),
				shift({ padding }),
				matchWidth
					? size({
							apply({ rects, elements }) {
								Object.assign(elements.floating.style, {
									width: `${rects.reference.width}px`
								});
							}
						})
					: undefined
			]
		}).then(({ x, y }) => {
			Object.assign(floating.style, {
				left: `${x}px`,
				top: `${y}px`
			});
		});
	});
}
