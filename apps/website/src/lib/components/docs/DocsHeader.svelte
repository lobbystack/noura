<script lang="ts">
	import { asset, resolve } from '$app/paths';
	import { Button } from '$lib/components/ui/button';
	import { Badge } from '$lib/components/ui/badge';
	import Icon from '$lib/components/Icon.svelte';
	import type { DocTab, TabNav } from '$lib/docs-types';
	import { siteConfig } from '$lib/site-config';
	import { cn } from '$lib/utils';

	import MenuIcon from '@lucide/svelte/icons/menu';
	import MoonIcon from '@lucide/svelte/icons/moon';
	import SearchIcon from '@lucide/svelte/icons/search';
	import SunIcon from '@lucide/svelte/icons/sun';

	let {
		tabs,
		activeTab,
		isDark,
		isLanding,
		onOpenSearch,
		onToggleTheme,
		onOpenMobileNav,
	}: {
		tabs: ReadonlyArray<TabNav>;
		activeTab: DocTab | null;
		isDark: boolean;
		isLanding: boolean;
		onOpenSearch: () => void;
		onToggleTheme: () => void;
		onOpenMobileNav: () => void;
	} = $props();
</script>

<header
	class="sticky top-0 z-40 border-b border-border bg-background/90 backdrop-blur-md"
>
	<div
		class="mx-auto flex h-14 max-w-[1440px] items-center justify-between gap-3 px-4 md:px-6"
	>
		<div class="flex min-w-0 items-center gap-4 lg:gap-6">
			<Button
				variant="ghost"
				size="icon-sm"
				class="rounded-[6px] lg:hidden"
				aria-label="Open navigation"
				onclick={onOpenMobileNav}
			>
				<MenuIcon />
			</Button>

			<a
				href={resolve('/docs/')}
				class="inline-flex shrink-0 items-center gap-2 text-foreground no-underline"
				aria-label="Noura Docs home"
			>
				<span
					class="inline-flex items-center gap-0 text-[18px] leading-none font-extrabold tracking-[-0.04em]"
				>
					<img
						src={asset('/logo.png')}
						alt=""
						width="32"
						height="32"
						class="-ml-1 size-8 shrink-0"
						aria-hidden="true"
					/>
					<span>noura</span>
				</span>
				<Badge
					variant="secondary"
					class="rounded-[6px] px-1.5 py-0.5 text-[11px] font-semibold tracking-tight text-brand"
				>
					Docs
				</Badge>
			</a>

			<nav
				class="hidden h-14 items-center gap-1 lg:flex"
				aria-label="Documentation sections"
			>
				{#each tabs as tab (tab.id)}
					{@const isActive = !isLanding && activeTab === tab.id}
					<a
						href={tab.href}
						aria-current={isActive ? 'page' : undefined}
						class={cn(
							'relative inline-flex h-14 items-center px-3 text-[13.5px] font-medium whitespace-nowrap no-underline transition-colors',
							isActive
								? 'font-semibold text-foreground'
								: 'text-muted-foreground hover:text-foreground',
						)}
					>
						{tab.label}
						{#if isActive}
							<span
								class="absolute inset-x-2 bottom-0 h-[2px] rounded-t-full bg-brand"
								aria-hidden="true"
							></span>
						{/if}
					</a>
				{/each}
			</nav>
		</div>

		<div class="flex shrink-0 items-center gap-1.5 md:gap-2">
			<button
				type="button"
				onclick={onOpenSearch}
				aria-label="Search documentation"
				class="inline-flex h-8 items-center gap-2 rounded-[8px] border border-border bg-card px-2.5 text-[13px] text-muted-foreground transition-colors hover:border-foreground/20 hover:text-foreground md:w-52 md:justify-between lg:w-60"
			>
				<span class="inline-flex items-center gap-2">
					<SearchIcon class="size-3.5 shrink-0" />
					<span class="hidden md:inline">Search docs…</span>
				</span>
				<kbd
					class="hidden rounded-[5px] border border-border bg-background px-1.5 py-0.5 font-sans text-[11px] leading-none font-medium text-muted-foreground md:inline-flex"
				>
					⌘K
				</kbd>
			</button>

			<Button
				variant="ghost"
				size="icon-sm"
				class="rounded-[8px] text-muted-foreground hover:text-foreground"
				aria-label={isDark ? 'Switch to light theme' : 'Switch to dark theme'}
				onclick={onToggleTheme}
			>
				{#if isDark}
					<SunIcon />
				{:else}
					<MoonIcon />
				{/if}
			</Button>

			<Button
				variant="ghost"
				size="icon-sm"
				href={siteConfig.githubUrl}
				target="_blank"
				rel="noopener noreferrer"
				aria-label="Noura on GitHub"
				class="hidden rounded-[8px] text-muted-foreground hover:text-foreground sm:inline-flex"
			>
				<Icon name="github" size={16} />
			</Button>

			<Button
				href={resolve('/#download')}
				size="sm"
				class="hidden h-8 rounded-[8px] px-3 text-[13px] font-semibold sm:inline-flex"
			>
				Download
			</Button>
		</div>
	</div>
</header>
