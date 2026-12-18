<script lang="ts">
	import type { Component } from 'svelte';
	import { resolve } from '$app/paths';
	import * as Collapsible from '$lib/components/ui/collapsible';
	import * as Sheet from '$lib/components/ui/sheet';
	import Icon from '$lib/components/Icon.svelte';
	import type { SidebarItem, TabNav } from '$lib/docs-types';
	import { siteConfig } from '$lib/site-config';
	import { cn } from '$lib/utils';

	import ArrowUpRightIcon from '$lib/components/icons/arrow-up-right.svelte';
	import BracesIcon from '$lib/components/icons/braces.svelte';
	import CalendarCheckIcon from '$lib/components/icons/calendar-check.svelte';
	import ChevronRightIcon from '$lib/components/icons/chevron-right.svelte';
	import FileTextIcon from '$lib/components/icons/file-text.svelte';
	import GlobeIcon from '$lib/components/icons/globe.svelte';
	import LifeBuoyIcon from '$lib/components/icons/life-buoy.svelte';
	import LockIcon from '$lib/components/icons/lock.svelte';
	import MicIcon from '$lib/components/icons/mic.svelte';
	import NotebookPenIcon from '$lib/components/icons/notebook-pen.svelte';
	import PlugIcon from '$lib/components/icons/plug.svelte';
	import SearchIcon from '$lib/components/icons/search.svelte';
	import ShieldCheckIcon from '$lib/components/icons/shield-check.svelte';
	import SparklesIcon from '$lib/components/icons/sparkles.svelte';

	interface NavGroup {
		key: string;
		label: string;
		items: SidebarItem[];
	}

	let {
		tabs,
		currentPath,
		mobileOpen = $bindable(false),
	}: {
		tabs: ReadonlyArray<TabNav>;
		currentPath: string;
		mobileOpen?: boolean;
	} = $props();

	const pageIcons: Record<string, Component> = {
		'guide/notes-and-markdown': NotebookPenIcon,
		'guide/search-and-files': SearchIcon,
		'guide/tasks-projects-calendar': CalendarCheckIcon,
		'guide/ai-and-orbs': SparklesIcon,
		'guide/dictation-and-transcription': MicIcon,
		'guide/encrypted-sync': LockIcon,
		'guide/troubleshooting': LifeBuoyIcon,
		'developers/mcp-server': PlugIcon,
		'developers/workspace-format': BracesIcon,
		'developers/architecture-and-security': ShieldCheckIcon,
	};

	const normalizedPath = $derived(
		currentPath.endsWith('/') ? currentPath : `${currentPath}/`,
	);

	const introItems = $derived(
		tabs
			.find((tab) => tab.id === 'getting-started')
			?.groups.flatMap((group) => group.items) ?? [],
	);

	const guideGroups = $derived<NavGroup[]>(
		(tabs.find((tab) => tab.id === 'guide')?.groups ?? []).map((group) => ({
			key: `guide:${group.label}`,
			label: group.label,
			items: group.items,
		})),
	);

	const pluginsItems = $derived(
		tabs
			.find((tab) => tab.id === 'plugins')
			?.groups.flatMap((group) => group.items) ?? [],
	);

	const selfHostingItems = $derived(
		tabs
			.find((tab) => tab.id === 'self-hosting')
			?.groups.flatMap((group) => group.items) ?? [],
	);

	const developerGroups = $derived<NavGroup[]>(
		(tabs.find((tab) => tab.id === 'developers')?.groups ?? []).map(
			(group) => ({
				key: `developers:${group.label}`,
				label: group.label,
				items: group.items,
			}),
		),
	);

	const allCollapsibleGroups = $derived<NavGroup[]>([
		...guideGroups,
		...developerGroups,
	]);

	const activeGroupKey = $derived(
		allCollapsibleGroups.find((group) =>
			group.items.some((item) => item.href === normalizedPath),
		)?.key ?? (normalizedPath === '/docs/' ? 'guide:Core Workspace' : null),
	);

	let groupOverrides = $state<Record<string, boolean>>({});
	let lastPath = '';

	$effect(() => {
		const path = normalizedPath;
		if (path !== lastPath) {
			lastPath = path;
			if (activeGroupKey) {
				groupOverrides[activeGroupKey] = true;
			}
		}
	});

	function isGroupOpen(key: string): boolean {
		return groupOverrides[key] ?? key === activeGroupKey;
	}

	function setGroupOpen(key: string, open: boolean) {
		groupOverrides[key] = open;
	}
</script>

{#snippet pageLink(
	href: string,
	label: string,
	slug: string | null,
	onSelect?: () => void,
	showIcon = false,
)}
	{@const active = normalizedPath === href}
	{@const ItemIcon =
		showIcon && slug !== null ? (pageIcons[slug] ?? FileTextIcon) : null}
	<a
		{href}
		onclick={onSelect}
		aria-current={active ? 'page' : undefined}
		class={cn(
			'flex items-center gap-2.5 py-1.5 text-[13.5px] leading-snug no-underline transition-colors',
			active
				? 'font-medium text-brand'
				: 'font-normal text-muted-foreground hover:text-foreground',
		)}
	>
		{#if ItemIcon}
			<ItemIcon
				class={cn(
					'size-4 shrink-0',
					active ? 'text-brand' : 'text-muted-foreground/75',
				)}
			/>
		{/if}
		<span class="min-w-0 leading-snug">{label}</span>
	</a>
{/snippet}

{#snippet collapsibleGroup(group: NavGroup, onSelect?: () => void)}
	{@const open = isGroupOpen(group.key)}
	<Collapsible.Root
		{open}
		onOpenChange={(next) => setGroupOpen(group.key, next)}
		class="flex flex-col"
	>
		<Collapsible.Trigger
			class="flex w-full cursor-pointer items-center justify-between gap-2 py-1.5 text-left text-[13.5px] font-normal text-muted-foreground transition-colors hover:text-foreground"
		>
			<span class="truncate">{group.label}</span>
			<ChevronRightIcon
				class={cn(
					'size-3.5 shrink-0 text-muted-foreground transition-transform duration-150',
					open && 'rotate-90',
				)}
			/>
		</Collapsible.Trigger>
		<Collapsible.Content>
			<ul class="m-0 flex list-none flex-col gap-0.5 py-0.5 pl-2.5">
				{#each group.items as item (item.href)}
					<li>
						{@render pageLink(
							item.href,
							item.navLabel,
							item.slug,
							onSelect,
							true,
						)}
					</li>
				{/each}
			</ul>
		</Collapsible.Content>
	</Collapsible.Root>
{/snippet}

{#snippet tree(onSelect?: () => void)}
	<nav class="flex flex-col gap-6" aria-label="Documentation navigation">
		<div class="flex flex-col gap-1">
			<p
				class="m-0 pb-1 text-[14px] leading-snug font-semibold text-foreground"
			>
				Introduction
			</p>
			<ul class="m-0 flex list-none flex-col gap-0.5 p-0">
				<li>
					{@render pageLink(resolve('/docs/'), 'Overview', null, onSelect)}
				</li>
				{#each introItems as item (item.href)}
					<li>
						{@render pageLink(item.href, item.navLabel, item.slug, onSelect)}
					</li>
				{/each}
			</ul>
		</div>

		{#if guideGroups.length > 0}
			<div class="flex flex-col gap-1">
				<p
					class="m-0 pb-1 text-[14px] leading-snug font-semibold text-foreground"
				>
					Using Noura
				</p>
				<div class="flex flex-col gap-0.5">
					{#each guideGroups as group (group.key)}
						{@render collapsibleGroup(group, onSelect)}
					{/each}
				</div>
			</div>
		{/if}

		{#if pluginsItems.length > 0}
			<div class="flex flex-col gap-1">
				<p
					class="m-0 pb-1 text-[14px] leading-snug font-semibold text-foreground"
				>
					Plugins
				</p>
				<ul class="m-0 flex list-none flex-col gap-0.5 p-0">
					{#each pluginsItems as item (item.href)}
						<li>
							{@render pageLink(item.href, item.navLabel, item.slug, onSelect)}
						</li>
					{/each}
				</ul>
			</div>
		{/if}

		{#if selfHostingItems.length > 0}
			<div class="flex flex-col gap-1">
				<p
					class="m-0 pb-1 text-[14px] leading-snug font-semibold text-foreground"
				>
					Self-Hosting
				</p>
				<ul class="m-0 flex list-none flex-col gap-0.5 p-0">
					{#each selfHostingItems as item (item.href)}
						<li>
							{@render pageLink(item.href, item.navLabel, item.slug, onSelect)}
						</li>
					{/each}
				</ul>
			</div>
		{/if}

		{#if developerGroups.length > 0}
			<div class="flex flex-col gap-1">
				<p
					class="m-0 pb-1 text-[14px] leading-snug font-semibold text-foreground"
				>
					Developers
				</p>
				<div class="flex flex-col gap-0.5">
					{#each developerGroups as group (group.key)}
						{@render collapsibleGroup(group, onSelect)}
					{/each}
				</div>
			</div>
		{/if}
	</nav>
{/snippet}

{#snippet quickLinks(onSelect?: () => void)}
	<nav class="flex flex-col gap-0.5" aria-label="Quick links">
		<a
			href={resolve('/llms.txt')}
			onclick={onSelect}
			class="flex items-center justify-between gap-2 py-1.5 text-[13px] text-muted-foreground no-underline transition-colors hover:text-foreground"
		>
			<span class="inline-flex items-center gap-2.5 truncate">
				<FileTextIcon class="size-4 shrink-0 text-muted-foreground/75" />
				<span>LLMs.txt</span>
			</span>
			<ArrowUpRightIcon class="size-3.5 shrink-0 text-muted-foreground/70" />
		</a>
		<a
			href={siteConfig.githubUrl}
			target="_blank"
			rel="noopener noreferrer"
			onclick={onSelect}
			class="flex items-center justify-between gap-2 py-1.5 text-[13px] text-muted-foreground no-underline transition-colors hover:text-foreground"
		>
			<span class="inline-flex items-center gap-2.5 truncate">
				<Icon name="github" size={15} class="shrink-0 text-muted-foreground" />
				<span>GitHub</span>
			</span>
			<ArrowUpRightIcon class="size-3.5 shrink-0 text-muted-foreground/70" />
		</a>
		<a
			href={resolve('/')}
			onclick={onSelect}
			class="flex items-center justify-between gap-2 py-1.5 text-[13px] text-muted-foreground no-underline transition-colors hover:text-foreground"
		>
			<span class="inline-flex items-center gap-2.5 truncate">
				<GlobeIcon class="size-4 shrink-0 text-muted-foreground/75" />
				<span>noura.app</span>
			</span>
			<ArrowUpRightIcon class="size-3.5 shrink-0 text-muted-foreground/70" />
		</a>
	</nav>
{/snippet}

<aside
	class="hidden w-[276px] shrink-0 lg:block"
	aria-label="Documentation sidebar"
>
	<div class="sticky top-16 flex h-[calc(100vh-4rem)] flex-col">
		<div
			class="min-h-0 flex-1 overflow-y-auto px-5 pt-8 pb-8 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
		>
			{@render tree()}
		</div>
		<div class="relative shrink-0 px-5 pt-3 pb-5">
			<div
				class="pointer-events-none absolute inset-x-0 -top-8 h-8 bg-gradient-to-t from-background via-background to-transparent"
				aria-hidden="true"
			></div>
			{@render quickLinks()}
		</div>
	</div>
</aside>

<Sheet.Root bind:open={mobileOpen}>
	<Sheet.Content side="left" class="flex w-80 flex-col gap-0 p-0">
		<Sheet.Header class="border-b border-border/70 px-5 py-4">
			<Sheet.Title class="text-base font-semibold tracking-tight">
				Documentation
			</Sheet.Title>
			<Sheet.Description class="sr-only">
				Browse documentation sections and quick links.
			</Sheet.Description>
		</Sheet.Header>

		<div class="min-h-0 flex-1 overflow-y-auto px-5 py-5">
			{@render tree(() => (mobileOpen = false))}
		</div>

		<div class="relative shrink-0 border-t border-border/70 px-5 py-4">
			{@render quickLinks(() => (mobileOpen = false))}
		</div>
	</Sheet.Content>
</Sheet.Root>
