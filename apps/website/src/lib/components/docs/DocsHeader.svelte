<script lang="ts">
	import { asset, resolve } from '$app/paths';
	import { Badge } from '$lib/components/ui/badge';
	import { Button } from '$lib/components/ui/button';
	import { Kbd, KbdGroup } from '$lib/components/ui/kbd';

	import MenuIcon from '$lib/components/icons/menu.svelte';
	import MoonIcon from '$lib/components/icons/moon.svelte';
	import SearchIcon from '$lib/components/icons/search.svelte';
	import SunIcon from '$lib/components/icons/sun.svelte';

	let {
		isDark,
		onOpenSearch,
		onToggleTheme,
		onOpenMobileNav,
	}: {
		isDark: boolean;
		onOpenSearch: () => void;
		onToggleTheme: () => void;
		onOpenMobileNav: () => void;
	} = $props();
</script>

<header
	class="sticky top-0 z-40 border-b border-border/70 bg-background/90 backdrop-blur-md"
>
	<div
		class="mx-auto flex h-16 max-w-[1380px] items-center justify-between gap-4 px-4 md:px-6"
	>
		<div class="flex min-w-0 items-center gap-2.5">
			<Button
				variant="ghost"
				size="icon"
				class="rounded-full lg:hidden"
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
					class="inline-flex items-center gap-0 text-[20px] leading-none font-extrabold tracking-[-0.045em]"
				>
					<img
						src={asset('/logo.png')}
						alt=""
						width="36"
						height="36"
						class="-ml-1 size-9 shrink-0 translate-y-[0.5px]"
						aria-hidden="true"
					/>
					<span>Noura</span>
				</span>
				<Badge
					variant="secondary"
					class="rounded-full px-2.5 py-0.5 text-[11.5px] font-semibold text-brand"
				>
					Docs
				</Badge>
			</a>
		</div>

		<div class="flex shrink-0 items-center gap-2">
			<Button
				variant="ghost"
				onclick={onOpenSearch}
				aria-label="Search documentation"
				class="size-9 rounded-full bg-muted/70 px-0 text-[13.5px] font-normal text-muted-foreground hover:bg-muted hover:text-foreground md:w-52 md:justify-between md:px-4 lg:w-60"
			>
				<span class="inline-flex items-center gap-2">
					<SearchIcon data-icon="inline-start" />
					<span class="hidden md:inline">Search</span>
				</span>
				<KbdGroup class="hidden md:inline-flex" aria-hidden="true">
					<Kbd class="rounded-full bg-background text-[11px] text-brand">⌘</Kbd>
					<Kbd class="rounded-full bg-background text-[11px] text-brand">K</Kbd>
				</KbdGroup>
			</Button>

			<Button
				variant="ghost"
				size="icon"
				class="rounded-full text-muted-foreground hover:text-foreground"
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
				href={resolve('/#download')}
				class="hidden h-9 rounded-full px-4 text-[13.5px] font-semibold sm:inline-flex"
			>
				Download
			</Button>
		</div>
	</div>
</header>
