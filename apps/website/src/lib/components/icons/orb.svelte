<script lang="ts">
	import type { HeroIconProps } from './HeroIcon.svelte';

	let {
		size,
		strokeWidth = 1.5,
		class: className,
		...rest
	}: HeroIconProps = $props();
</script>

<svg
	xmlns="http://www.w3.org/2000/svg"
	viewBox="0 0 24 24"
	fill="none"
	stroke="currentColor"
	stroke-width={strokeWidth}
	stroke-linecap="round"
	stroke-linejoin="round"
	width={size}
	height={size}
	aria-hidden="true"
	class={className}
	{...rest}
>
	<circle cx="12" cy="12" r="9" />
	<path d="M7.5 10.7a5.1 5.1 0 0 1 3.2-3.2" />
	<circle cx="12.9" cy="6.95" r="0.35" fill="currentColor" stroke="none" />
</svg>
