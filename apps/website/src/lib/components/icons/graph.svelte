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
	<circle cx="6" cy="7" r="2.75" />
	<circle cx="18" cy="6" r="2.75" />
	<circle cx="13" cy="18" r="2.75" />
	<path d="M8.75 6.8 15.25 6.25M7.45 9.3 11.5 15.7M16.9 8.5 14.05 15.5" />
</svg>
