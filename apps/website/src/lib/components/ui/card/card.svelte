<script lang="ts">
	import { cn, type WithElementRef } from '$lib/utils.js';
	import type { HTMLAttributes } from 'svelte/elements';

	let {
		ref = $bindable(null),
		class: className,
		children,
		size = 'default',
		...restProps
	}: WithElementRef<HTMLAttributes<HTMLDivElement>> & {
		size?: 'default' | 'sm';
	} = $props();
</script>

<div
	bind:this={ref}
	data-slot="card"
	data-size={size}
	class={cn(
		'bg-background text-card-foreground gap-(--card-spacing) overflow-hidden rounded-3xl py-(--card-spacing) text-sm shadow-[0_0_0_1px_rgba(38,34,40,0.06)] [--card-spacing:--spacing(7)] has-[>[data-card-media]:first-child]:pt-0 has-[>img:first-child]:pt-0 data-[size=sm]:[--card-spacing:--spacing(5)] *:[img:first-child]:rounded-t-3xl *:[img:last-child]:rounded-b-3xl group/card flex flex-col',
		className,
	)}
	{...restProps}
>
	{@render children?.()}
</div>
