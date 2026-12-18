<script lang="ts">
	import type { Component } from 'svelte';
	import { resolve } from '$app/paths';
	import * as Collapsible from '$lib/components/ui/collapsible';
	import * as Sheet from '$lib/components/ui/sheet';
	import Icon from '$lib/components/Icon.svelte';
	import type { SidebarItem, TabNav } from '$lib/docs-types';
	import { siteConfig } from '$lib/site-config';
	import { cn } from '$lib/utils';

	import ArrowUpRightIcon from '@lucide/svelte/icons/arrow-up-right';
	import BookOpenIcon from '@lucide/svelte/icons/book-open';
	import BracesIcon from '@lucide/svelte/icons/braces';
	import CalendarCheckIcon from '@lucide/svelte/icons/calendar-check';
	import ChevronRightIcon from '@lucide/svelte/icons/chevron-right';
	import CompassIcon from '@lucide/svelte/icons/compass';
	import FileCodeIcon from '@lucide/svelte/icons/file-code';
	import FileTextIcon from '@lucide/svelte/icons/file-text';
	import FolderTreeIcon from '@lucide/svelte/icons/folder-tree';
	import GlobeIcon from '@lucide/svelte/icons/globe';
	import KeyboardIcon from '@lucide/svelte/icons/keyboard';
	import LayersIcon from '@lucide/svelte/icons/layers';
	import LifeBuoyIcon from '@lucide/svelte/icons/life-buoy';
	import LockIcon from '@lucide/svelte/icons/lock';
	import MicIcon from '@lucide/svelte/icons/mic';
	import NotebookPenIcon from '@lucide/svelte/icons/notebook-pen';
	import PlugIcon from '@lucide/svelte/icons/plug';
	import PuzzleIcon from '@lucide/svelte/icons/puzzle';
	import RocketIcon from '@lucide/svelte/icons/rocket';
	import SearchIcon from '@lucide/svelte/icons/search';
	import ServerIcon from '@lucide/svelte/icons/server';
	import ShieldCheckIcon from '@lucide/svelte/icons/shield-check';
	import SlidersHorizontalIcon from '@lucide/svelte/icons/sliders-horizontal';
	import SparklesIcon from '@lucide/svelte/icons/sparkles';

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
		'getting-started/what-is-noura': BookOpenIcon,
		'getting-started/quickstart': RocketIcon,
		'getting-started/how-workspaces-work': FolderTreeIcon,
		'getting-started/keyboard-shortcuts': KeyboardIcon,
		'guide/notes-and-markdown': NotebookPenIcon,
		'guide/search-and-files': SearchIcon,
		'guide/tasks-projects-calendar': CalendarCheckIcon,
		'guide/ai-and-orbs': SparklesIcon,
		'guide/dictation-and-transcription': MicIcon,
		'guide/encrypted-sync': LockIcon,
		'guide/troubleshooting': LifeBuoyIcon,
		'plugins/overview': PuzzleIcon,
		'plugins/build': FileCodeIcon,
		'plugins/capabilities-and-interfaces': LayersIcon,
		'self-hosting/overview': ServerIcon,
		'self-hosting/configuration': SlidersHorizontalIcon,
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
		...(selfHostingItems.length > 0
			? [
					{
						key: 'self-hosting',
						label: 'Self-Hosting',
						items: selfHostingItems,
					},
				]
			: []),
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
)}
	{@const active = normalizedPath === href}
	{@const ItemIcon =
		slug === null ? CompassIcon : (pageIcons[slug] ?? FileTextIcon)}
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
		<ItemIcon
			class={cn(
				'size-4 shrink-0',
				active ? 'text-brand' : 'text-muted-foreground/75',
			)}
		/>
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
			class="flex w-full cursor-pointer items-center justify-between gap-2 py-1.5 text-left text-[13.5px] font-medium text-foreground transition-colors hover:text-brand"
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
			<ul
				class="m-0 ml-1 flex list-none flex-col gap-0.5 border-l border-border/70 py-1 pl-3"
			>
				{#each group.items as item (item.href)}
					<li>
						{@render pageLink(item.href, item.navLabel, item.slug, onSelect)}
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
				class="m-0 pb-1 text-[11.5px] font-semibold tracking-[0.04em] text-muted-foreground uppercase"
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
					class="m-0 pb-1 text-[11.5px] font-semibold tracking-[0.04em] text-muted-foreground uppercase"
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
					class="m-0 pb-1 text-[11.5px] font-semibold tracking-[0.04em] text-muted-foreground uppercase"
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
			<div class="flex flex-col gap-0.5">
				{@render collapsibleGroup(
					{
						key: 'self-hosting',
						label: 'Self-Hosting',
						items: selfHostingItems,
					},
					onSelect,
				)}
			</div>
		{/if}

		{#if developerGroups.length > 0}
			<div class="flex flex-col gap-1">
				<p
					class="m-0 pb-1 text-[11.5px] font-semibold tracking-[0.04em] text-muted-foreground uppercase"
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
