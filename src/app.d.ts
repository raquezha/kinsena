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
}

export {};
