import { mkdirSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import * as simpleIcons from 'simple-icons';
import { ALIASES, LOCAL_BRAND_REGISTRY, STOP_WORDS } from './brand-icon-roster.ts';

const SI_SEARCH_KEYS = [
	'shopee',
	'tiktok',
	'visa',
	'mastercard',
	'jcb',
	'grab',
	'americanexpress',
	'paypal',
	'netflix',
	'spotify',
	'youtube',
	'apple',
	'google',
	'amazon',
	'steam'
];

/** @type {Record<string, string>} */
const HEX_OVERRIDES = {
	steam: '66c0f4'
};

/** @type {Record<string, { path: string; hex: string; title: string }>} */
const svgs = {};
for (const value of Object.values(simpleIcons)) {
	if (!value || typeof value !== 'object' || !('slug' in value) || !('path' in value)) continue;
	const slug = value.slug.toLowerCase();
	if (SI_SEARCH_KEYS.includes(slug)) {
		svgs[slug] = { path: value.path, hex: HEX_OVERRIDES[slug] ?? value.hex, title: value.title };
	}
}

mkdirSync(resolve('backend/assets'), { recursive: true });
writeFileSync(
	resolve('backend/assets/brands.json'),
	JSON.stringify({
		localBrands: LOCAL_BRAND_REGISTRY,
		aliases: ALIASES,
		stopWords: Array.from(STOP_WORDS),
		svgs
	})
);
const brandCount = Object.keys(LOCAL_BRAND_REGISTRY).length;
const svgCount = Object.keys(svgs).length;
console.log(`Exported ${brandCount} local brands and ${svgCount} SVG icons.`);
