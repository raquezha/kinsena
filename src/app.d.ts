declare global {
	const __APP_VERSION__: string;

	namespace App {
		interface Error {
			status: number;
			message: string;
		}
		interface PageState {
			sheet?: string | null;
			pushed?: boolean;
		}
	}

	namespace svelteHTML {
		interface IntrinsicElements {
			'bottom-sheet': import('svelte/elements').HTMLAttributes<HTMLElement> & {
				'swipe-to-dismiss'?: boolean | string;
				'nested-scroll'?: boolean | string;
				'nested-scroll-optimization'?: boolean | string;
				'content-height'?: boolean | string;
			};
			'bottom-sheet-dialog-manager': import('svelte/elements').HTMLAttributes<HTMLElement>;
		}
	}
}

export {};
