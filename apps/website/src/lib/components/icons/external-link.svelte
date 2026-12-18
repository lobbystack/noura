<script lang="ts">
	import svg from 'heroicons/24/outline/arrow-top-right-on-square.svg?raw';
	import HeroIcon, { type HeroIconProps } from './HeroIcon.svelte';

	let props: HeroIconProps = $props();
</script>

<HeroIcon {svg} {...props} />
