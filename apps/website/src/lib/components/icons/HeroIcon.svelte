<script lang="ts" module>
	import type { SVGAttributes } from 'svelte/elements';

	interface ParsedPath {
		d: string;
		fillRule?: 'nonzero' | 'evenodd' | 'inherit';
		clipRule?: 'nonzero' | 'evenodd' | 'inherit';
	}

	const pathTagPattern = /<path\b([^>]*)\/?>/g;
	const attrPattern = /([a-zA-Z-]+)\s*=\s*"([^"]*)"/g;
	const parsedCache = new Map<string, readonly ParsedPath[]>();

	function toRule(
		value: string | undefined,
	): 'nonzero' | 'evenodd' | 'inherit' | undefined {
		if (value === 'nonzero' || value === 'evenodd' || value === 'inherit') {
			return value;
		}
		return undefined;
	}

	function parsePaths(svg: string): readonly ParsedPath[] {
		const cached = parsedCache.get(svg);
		if (cached) return cached;

		const paths: ParsedPath[] = [];
		for (const match of svg.matchAll(pathTagPattern)) {
			const attrs = new Map<string, string>();
			for (const attr of match[1].matchAll(attrPattern)) {
				attrs.set(attr[1], attr[2]);
			}
			const d = attrs.get('d');
			if (!d) continue;
			paths.push({
				d,
				fillRule: toRule(attrs.get('fill-rule')),
				clipRule: toRule(attrs.get('clip-rule')),
			});
		}

		parsedCache.set(svg, paths);
		return paths;
	}

	export interface HeroIconProps extends Omit<
		SVGAttributes<SVGSVGElement>,
		'width' | 'height' | 'stroke-width'
	> {
		size?: number | string;
		strokeWidth?: number | string;
		class?: string;
	}
</script>

<script lang="ts">
	let {
		svg,
		size,
		strokeWidth = 1.65,
		class: className,
		...rest
	}: HeroIconProps & { svg: string } = $props();

	const paths = $derived(parsePaths(svg));
</script>

<svg
	xmlns="http://www.w3.org/2000/svg"
	viewBox="0 0 24 24"
	fill="none"
	stroke="currentColor"
	stroke-width={strokeWidth}
	width={size}
	height={size}
	aria-hidden="true"
	class={className}
	{...rest}
>
	{#each paths as path, index (index)}
		<path
			d={path.d}
			fill-rule={path.fillRule}
			clip-rule={path.clipRule}
			stroke-linecap="round"
			stroke-linejoin="round"
		/>
	{/each}
</svg>
