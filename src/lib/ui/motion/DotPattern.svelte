<script lang="ts">
	let {
		width = 16,
		height = 16,
		cx = 1,
		cy = 1,
		cr = 1,
		glow = false,
		mask = 'radial'
	}: {
		width?: number;
		height?: number;
		cx?: number;
		cy?: number;
		cr?: number;
		glow?: boolean;
		/** Fade mask: radial center, linear corner, or none. */
		mask?: 'radial' | 'linear' | 'none';
	} = $props();

	// Stable unique id so multiple instances don't clash pattern defs.
	const uid = $props.id();
</script>

<svg
	class="dots"
	class:glow
	class:mask-radial={mask === 'radial'}
	class:mask-linear={mask === 'linear'}
	aria-hidden="true"
>
	<defs>
		<pattern id={uid} {width} {height} patternUnits="userSpaceOnUse" x="0" y="0">
			<circle {cx} {cy} r={cr} fill="currentColor" class="cell" />
		</pattern>
	</defs>
	<rect width="100%" height="100%" fill={`url(#${uid})`} />
</svg>

<style>
	.dots {
		pointer-events: none;
		position: absolute;
		inset: 0;
		width: 100%;
		height: 100%;
		color: color-mix(in srgb, var(--accent) 28%, transparent);
		z-index: 0;
	}

	.dots.glow .cell {
		filter: blur(0.4px);
		opacity: 0.9;
	}

	.dots.mask-radial {
		-webkit-mask-image: radial-gradient(ellipse 55% 50% at 50% 40%, #000 20%, transparent 75%);
		mask-image: radial-gradient(ellipse 55% 50% at 50% 40%, #000 20%, transparent 75%);
	}

	.dots.mask-linear {
		-webkit-mask-image: linear-gradient(to bottom right, #000 10%, transparent 70%);
		mask-image: linear-gradient(to bottom right, #000 10%, transparent 70%);
	}
</style>
