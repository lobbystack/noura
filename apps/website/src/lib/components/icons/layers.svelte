<script lang="ts">
	import svg from 'heroicons/24/outline/square-3-stack-3d.svg?raw';
	import HeroIcon, { type HeroIconProps } from './HeroIcon.svelte';

	let props: HeroIconProps = $props();
</script>

<HeroIcon {svg} {...props} />
