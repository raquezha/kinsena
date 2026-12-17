import { readFileSync } from 'node:fs';
import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vitest/config';

const { version } = JSON.parse(readFileSync('./package.json', 'utf8')) as { version: string };

export default defineConfig({
	plugins: [
		sveltekit({
			compilerOptions: { runes: true },
			adapter: adapter({ fallback: 'index.html' }),
			// Same-origin checks run in hooks.server.ts and compare against the Host header,
			// so they keep working behind an HTTPS gateway such as Tailscale Serve.
			csrf: { trustedOrigins: ['*'] }
		})
	],
	define: {
		__APP_VERSION__: JSON.stringify(version)
	},
	server: {
		host: '127.0.0.1',
		proxy: {
			// Keep the browser Host header so the Rust CSRF origin guard
			// (Origin host must match Host) still passes through the Vite proxy.
			'/api/v1': {
				target: process.env.KINSENA_API_URL || 'http://127.0.0.1:8081',
				changeOrigin: false
			},
			'/docs': {
				target: process.env.KINSENA_API_URL || 'http://127.0.0.1:8081',
				changeOrigin: false
			},
			'/openapi.json': {
				target: process.env.KINSENA_API_URL || 'http://127.0.0.1:8081',
				changeOrigin: false
			}
		}
	},
	test: {
		environment: 'node',
		include: ['src/**/*.test.ts'],
		expect: { requireAssertions: true },
		coverage: {
			provider: 'v8',
			include: ['src/lib/domain/**'],
			// Browser-only glue (fetch, history, runes state) is covered by the Playwright suite.
			exclude: ['**/*.test.ts', '**/index.ts'],
			reporter: ['text', 'text-summary', 'html'],
			thresholds: { lines: 97, functions: 97, statements: 97, branches: 97 }
		}
	}
});
