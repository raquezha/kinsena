<script lang="ts">
	import { goto } from '$app/navigation';
	import { prefersReducedMotion } from 'svelte/motion';
	import { fly } from 'svelte/transition';
	import { api, ApiError } from '#lib/client/api.ts';
	import Logo from '#lib/ui/brand/Logo.svelte';
	import DotPattern from '#lib/ui/motion/DotPattern.svelte';
	import LightRays from '#lib/ui/motion/LightRays.svelte';

	let password = $state('');
	let errorMsg: string | null = $state(null);
	let submitting = $state(false);
	let attempt = $state(0);

	async function onSubmit(event: SubmitEvent) {
		event.preventDefault();
		submitting = true;
		errorMsg = null;
		try {
			await api.post('/api/v1/auth/login', { passphrase: password });
			await goto('/', { invalidateAll: true });
		} catch (err) {
			if (err instanceof ApiError) {
				errorMsg =
					err.status === 429
						? 'Too many attempts. Wait a minute, then try again.'
						: err.status === 401
							? 'That passphrase did not match.'
							: err.message || `Sign-in failed (${err.status}).`;
			} else {
				errorMsg = 'You seem to be offline.';
			}
			attempt += 1;
		} finally {
			submitting = false;
		}
	}
</script>

<svelte:head>
	<title>Kinsena · Sign in</title>
</svelte:head>

<main class="login">
	<div class="glow" aria-hidden="true"></div>
	<DotPattern width={18} height={18} cr={1} glow mask="radial" />
	<LightRays count={5} opacity={0.45} speed={16} blur={32} />
	<section class="card" in:fly={{ y: 12, duration: prefersReducedMotion.current ? 0 : 320 }}>
		<div class="card-body">
			<Logo size={72} animate />
			<h1>Kinsena</h1>
			<p class="tagline">Your payday routing checklist</p>
			<form onsubmit={onSubmit}>
				<label class="field">
					<span>Passphrase</span>
					<input
						class="input"
						type="password"
						name="password"
						bind:value={password}
						autocomplete="current-password"
						autocapitalize="off"
						autocorrect="off"
						spellcheck="false"
						required
						aria-invalid={errorMsg ? 'true' : undefined}
						aria-describedby={errorMsg ? 'login-error' : undefined}
					/>
				</label>
				{#if errorMsg}
					{#key attempt}
						<p id="login-error" class="form-error shake" role="alert">{errorMsg}</p>
					{/key}
				{/if}
				<button class="button primary block" type="submit" disabled={submitting}>
					{submitting ? 'Signing in…' : 'Sign in'}
				</button>
			</form>
			<p class="hint">One private passphrase, set on your server.</p>
		</div>
	</section>
</main>

<style>
	.login {
		position: relative;
		min-height: 100dvh;
		display: grid;
		place-items: center;
		padding: calc(var(--safe-top) + var(--space-6)) var(--space-5)
			calc(var(--safe-bottom) + var(--space-6));
		overflow: hidden;
	}

	.glow {
		position: absolute;
		inset: -15%;
		background: radial-gradient(ellipse 70% 55% at 50% 35%, var(--accent-soft), transparent 70%);
		animation: breathe 7s ease-in-out infinite alternate;
		pointer-events: none;
	}

	.card {
		position: relative;
		z-index: 1;
		width: min(100%, 380px);
		padding: var(--space-8) var(--space-6);
		background: rgb(27 26 22 / 0.86);
		border: 1px solid var(--border);
		border-radius: var(--radius-xl);
		box-shadow: var(--shadow-card);
		backdrop-filter: blur(12px);
	}

	.card-body {
		position: relative;
		z-index: 1;
		display: grid;
		justify-items: center;
		gap: var(--space-2);
	}

	h1 {
		margin-top: var(--space-3);
		font-size: 1.75rem;
		font-weight: 800;
		letter-spacing: -0.03em;
	}

	.tagline {
		color: var(--text-muted);
	}

	form {
		width: 100%;
		display: grid;
		gap: var(--space-4);
		margin-top: var(--space-5);
	}

	.hint {
		margin-top: var(--space-3);
		color: var(--text-dim);
		font-size: var(--text-xs);
	}

	.shake {
		animation: shake 360ms var(--ease-out);
	}

	@keyframes shake {
		20%,
		60% {
			transform: translateX(-6px);
		}
		40%,
		80% {
			transform: translateX(6px);
		}
	}

	@keyframes breathe {
		to {
			transform: scale(1.12);
			opacity: 0.7;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.glow,
		.shake {
			animation: none;
		}
	}
</style>
