<script lang="ts">
	import { page } from '$app/state';
	import { paydayHref } from '../../client/sheet-route.ts';
	import { isReceived, type Payday } from '../../domain/models.ts';
	import { formatShortDate } from '../checklist/dates.ts';

	let {
		paydays,
		variant = 'rail'
	}: {
		paydays: Payday[];
		variant?: 'rail' | 'nested';
	} = $props();

	const activeId = $derived(Number(page.url.searchParams.get('p')) || paydays[0]?.id);

	function statusLabel(payday: Payday): string {
		if (isReceived(payday)) return 'Money in';
		if (payday.payDate !== payday.scheduledDate)
			return `Arrives ${formatShortDate(payday.payDate)}`;
		return 'Upcoming';
	}
</script>

{#if paydays.length > 0}
	<nav class="paydays" class:nested={variant === 'nested'} aria-label="Paydays">
		<ul>
			{#each paydays as payday (payday.id)}
				<li>
					<a
						class="payday"
						class:current={payday.id === activeId && page.url.pathname === '/'}
						href={paydayHref(payday.id)}
						title={payday.payDate !== payday.scheduledDate
							? `Arrives ${formatShortDate(payday.payDate)} · ${payday.title}`
							: payday.title}
					>
						<span class="day">{formatShortDate(payday.scheduledDate)}</span>
						<span class="payday-title">{payday.title}</span>
						<span class="status"
							><span class="dot" aria-hidden="true">·</span> {statusLabel(payday)}</span
						>
					</a>
				</li>
			{/each}
		</ul>
	</nav>
{/if}

<style>
	.paydays {
		display: block;
		width: 100%;
		min-width: 0;
		box-sizing: border-box;
	}

	ul {
		list-style: none;
		margin: 0;
		padding: 0;
		display: grid;
		gap: var(--space-1);
		min-width: 0;
	}

	li {
		min-width: 0;
	}

	a {
		text-decoration: none;
		color: inherit;
	}

	.payday-title,
	.status {
		display: none;
	}

	/* Tablet rail: short cycle labels, flat capsules, no section header */
	.payday {
		display: grid;
		place-items: center;
		width: 64px;
		min-height: 36px;
		margin: 0 auto;
		padding: var(--space-1) var(--space-2);
		border-radius: 999px;
		border: 0;
		outline: 0;
		box-shadow: none;
		background: transparent;
		color: var(--text-dim);
		font-size: var(--text-xs);
		font-weight: 700;
		letter-spacing: -0.01em;
		text-align: center;
		transition:
			color 150ms ease-out,
			background-color 150ms ease-out;
	}

	.payday.current {
		background: var(--surface-raised);
		color: var(--accent);
	}

	@media (hover: hover) {
		.payday:hover {
			color: var(--text);
			background: var(--tint-muted);
		}

		.payday.current:hover {
			color: var(--accent);
			background: var(--surface-raised);
		}
	}

	/*
	 * Nested under Active: class-driven (not viewport media) so SSR + hydration
	 * always paint the same tree pills — no border/line flash after mount.
	 */
	.nested ul {
		gap: 0.375rem;
	}

	.nested .payday {
		width: 100%;
		max-width: 100%;
		min-width: 0;
		box-sizing: border-box;
		overflow: hidden;
		min-height: auto;
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		justify-content: center;
		gap: 2px;
		margin: 0;
		padding: var(--space-2) var(--space-3);
		border-radius: var(--radius-md);
		border: 0;
		background: transparent;
		color: var(--text-muted);
		font-size: var(--text-xs);
		text-align: left;
	}

	.nested .day {
		display: none;
	}

	.nested .payday-title,
	.nested .status {
		display: block;
		max-width: 100%;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.nested .payday-title {
		font-size: var(--text-xs);
		font-weight: 700;
		line-height: 1.3;
		color: var(--text-muted);
	}

	.nested .status {
		color: var(--text-dim);
		font-size: 0.6875rem;
		font-weight: 600;
		line-height: 1.25;
	}

	.nested .dot {
		display: none;
	}

	.nested .payday.current {
		background: var(--surface-raised);
		border: 1px solid var(--border-glass-strong);
		color: var(--accent);
	}

	.nested .payday.current .payday-title {
		color: var(--accent);
	}

	.nested .payday.current .status {
		color: var(--text-dim);
	}

	@media (hover: hover) {
		.nested .payday:hover {
			color: var(--text);
			background: var(--tint-subtle);
		}

		.nested .payday:hover .payday-title {
			color: var(--text);
		}

		.nested .payday.current:hover {
			background: var(--surface-raised);
			color: var(--accent);
		}

		.nested .payday.current:hover .payday-title {
			color: var(--accent);
		}
	}
</style>
