<script lang="ts">
	import type { Component } from 'svelte';
	import { Badge } from '$lib/components/ui/badge';
	import { Button } from '$lib/components/ui/button';
	import type {
		DocTab,
		PopularGuide,
		RenderedDoc,
		TabNav,
	} from '$lib/docs-types';

	import ArrowRightIcon from '@lucide/svelte/icons/arrow-right';
	import BookOpenIcon from '@lucide/svelte/icons/book-open';
	import CodeIcon from '@lucide/svelte/icons/code';
	import RocketIcon from '@lucide/svelte/icons/rocket';
	import ServerIcon from '@lucide/svelte/icons/server';

	let {
		doc,
		tabs,
		popularGuides,
	}: {
		doc: RenderedDoc | null;
		tabs: ReadonlyArray<TabNav>;
		popularGuides: ReadonlyArray<PopularGuide>;
	} = $props();

	const trackIcons: Record<DocTab, Component> = {
		'getting-started': RocketIcon,
		guide: BookOpenIcon,
		'self-hosting': ServerIcon,
		developers: CodeIcon,
	};

	const quickstartHref = $derived(
		tabs.find((tab) => tab.id === 'getting-started')?.href ?? '/docs/',
	);
	const developerHref = $derived(
		tabs.find((tab) => tab.id === 'developers')?.href ?? '/docs/',
	);
	const title = $derived(doc?.title ?? 'Noura Documentation');
	const description = $derived(
		doc?.description ||
			'Guides for using Noura, running your own encrypted sync server, and building WebAssembly plugins.',
	);
</script>

<div class="mx-auto w-full max-w-[920px] px-5 py-10 md:px-10 md:py-14">
	<header class="flex flex-col gap-5 pb-10">
		<div class="flex flex-col gap-3">
			<h1
				class="m-0 text-[clamp(30px,4vw,42px)] leading-[1.1] font-bold tracking-[-0.035em] text-balance text-foreground"
			>
				{title}
			</h1>
			<p
				class="m-0 max-w-[640px] text-[17px] leading-[1.55] text-muted-foreground"
			>
				{description}
			</p>
		</div>

		<div class="flex flex-wrap items-center gap-3">
			<Button
				href={quickstartHref}
				class="h-9 rounded-[8px] px-4 text-[13.5px] font-semibold"
			>
				Quickstart
				<ArrowRightIcon data-icon="inline-end" />
			</Button>
			<Button
				href={developerHref}
				variant="outline"
				class="h-9 rounded-[8px] px-4 text-[13.5px] font-medium"
			>
				Build a plugin
			</Button>
		</div>
	</header>

	<section class="pb-10" aria-labelledby="docs-tracks-heading">
		<h2
			id="docs-tracks-heading"
			class="m-0 mb-4 text-[14px] font-semibold text-foreground"
		>
			Browse by topic
		</h2>
		<div class="grid gap-4 sm:grid-cols-2">
			{#each tabs as tab (tab.id)}
				{@const TrackIcon = trackIcons[tab.id]}
				{@const docCount = tab.groups.reduce(
					(total, group) => total + group.items.length,
					0,
				)}
				<a
					href={tab.href}
					class="group flex flex-col gap-3 rounded-[12px] border border-border bg-card p-5 no-underline transition-colors hover:border-brand/40 hover:bg-secondary/40"
				>
					<div class="flex items-center justify-between gap-3">
						<span
							class="flex size-9 items-center justify-center rounded-[8px] border border-border bg-background text-brand"
						>
							<TrackIcon class="size-4" />
						</span>
						{#if docCount > 0}
							<span class="text-[12px] text-muted-foreground">
								{docCount}
								{docCount === 1 ? 'page' : 'pages'}
							</span>
						{/if}
					</div>
					<div class="flex flex-col gap-1">
						<h3
							class="m-0 flex items-center gap-1.5 text-[16px] font-semibold text-foreground group-hover:text-brand"
						>
							<span>{tab.label}</span>
							<ArrowRightIcon
								class="size-3.5 opacity-0 transition-all group-hover:translate-x-0.5 group-hover:opacity-100"
							/>
						</h3>
						<p class="m-0 text-[13.5px] leading-relaxed text-muted-foreground">
							{tab.description}
						</p>
					</div>
				</a>
			{/each}
		</div>
	</section>

	{#if popularGuides.length > 0}
		<section
			class="border-t border-border pt-10 pb-10"
			aria-labelledby="popular-guides-heading"
		>
			<h2
				id="popular-guides-heading"
				class="m-0 mb-4 text-[14px] font-semibold text-foreground"
			>
				Popular guides
			</h2>
			<div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
				{#each popularGuides as guide (guide.href)}
					<a
						href={guide.href}
						class="group flex flex-col justify-between gap-3 rounded-[10px] border border-border bg-background p-4 no-underline transition-colors hover:border-brand/40 hover:bg-card"
					>
						<div class="flex flex-col gap-1.5">
							<div class="flex items-center gap-2">
								<Badge
									variant="secondary"
									class="rounded-[6px] px-1.5 py-0.5 text-[10.5px] font-semibold text-brand"
								>
									{guide.tabLabel}
								</Badge>
							</div>
							<h3
								class="m-0 text-[14.5px] leading-snug font-semibold text-foreground group-hover:text-brand"
							>
								{guide.title}
							</h3>
							{#if guide.description}
								<p
									class="m-0 line-clamp-2 text-[12.5px] leading-relaxed text-muted-foreground"
								>
									{guide.description}
								</p>
							{/if}
						</div>
					</a>
				{/each}
			</div>
		</section>
	{/if}

	{#if doc?.html}
		<section class="border-t border-border pt-10">
			<div class="docs-prose max-w-[740px]">
				<!-- eslint-disable-next-line svelte/no-at-html-tags -->
				{@html doc.html}
			</div>
		</section>
	{/if}
</div>
