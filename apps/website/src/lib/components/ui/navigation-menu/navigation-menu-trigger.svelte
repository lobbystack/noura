<script lang="ts" module>
	import { tv } from 'tailwind-variants';
	import { cn } from '$lib/utils.js';

	export const navigationMenuTriggerStyle = tv({
		base: 'hover:bg-muted focus-visible:bg-muted data-open:hover:bg-muted data-open:focus-visible:bg-muted data-open:bg-muted/50 focus-visible:ring-ring/50 data-popup-open:bg-muted/50 data-popup-open:hover:bg-muted rounded-lg px-3.5 py-0 text-sm leading-none font-medium transition-all focus-visible:ring-3 focus-visible:outline-1 disabled:opacity-50 group/navigation-menu-trigger inline-flex h-9 w-max items-center justify-center outline-none disabled:pointer-events-none',
	});
</script>

<script lang="ts">
	import { NavigationMenu as NavigationMenuPrimitive } from 'bits-ui';
	import ChevronDownIcon from '$lib/components/icons/chevron-down.svelte';
	let {
		ref = $bindable(null),
		class: className,
		children,
		...restProps
	}: NavigationMenuPrimitive.TriggerProps = $props();
</script>

<NavigationMenuPrimitive.Trigger
	bind:ref
	data-slot="navigation-menu-trigger"
	class={cn(
		navigationMenuTriggerStyle(),
		'group gap-1.5 pl-3.5 pr-3',
		className,
	)}
	{...restProps}
>
	{@render children?.()}
	<ChevronDownIcon
		class="size-3.5 shrink-0 transition duration-200 group-data-open/navigation-menu-trigger:rotate-180 group-data-popup-open/navigation-menu-trigger:rotate-180"
		aria-hidden="true"
	/>
</NavigationMenuPrimitive.Trigger>
