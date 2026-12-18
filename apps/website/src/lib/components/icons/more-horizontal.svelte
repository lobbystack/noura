<script lang="ts">
	import svg from 'heroicons/24/outline/ellipsis-horizontal.svg?raw';
	import HeroIcon, { type HeroIconProps } from './HeroIcon.svelte';

	let props: HeroIconProps = $props();
</script>

<HeroIcon {svg} {...props} />
