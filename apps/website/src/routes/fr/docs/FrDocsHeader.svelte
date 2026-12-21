<script lang="ts">
	import { asset, resolve } from '$app/paths';
	import { Badge } from '$lib/components/ui/badge';
	import { Button } from '$lib/components/ui/button';
	import { Kbd } from '$lib/components/ui/kbd';

	import GlobeIcon from '$lib/components/icons/globe.svelte';
	import MenuIcon from '$lib/components/icons/menu.svelte';
	import MoonIcon from '$lib/components/icons/moon.svelte';
	import SearchIcon from '$lib/components/icons/search.svelte';
	import SunIcon from '$lib/components/icons/sun.svelte';

	let {
		isDark,
		languageHrefs,
		onOpenSearch,
		onToggleTheme,
		onOpenMobileNav,
	}: {
		isDark: boolean;
		languageHrefs: { en: string; fr: string; es: string };
		onOpenSearch: () => void;
		onToggleTheme: () => void;
		onOpenMobileNav: () => void;
	} = $props();

	const languageLinks = $derived([
		{ code: 'en', label: 'EN', fullLabel: 'English', lang: 'en', href: languageHrefs.en },
		{ code: 'fr', label: 'FR', fullLabel: 'Français', lang: 'fr-CA', href: languageHrefs.fr },
		{ code: 'es', label: 'ES', fullLabel: 'Español', lang: 'es', href: languageHrefs.es },
	] as const);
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
				aria-label="Ouvrir la navigation"
				onclick={onOpenMobileNav}
			>
				<MenuIcon />
			</Button>

			<a
				href="/fr/docs/"
				class="inline-flex shrink-0 items-center gap-2 text-foreground no-underline"
				aria-label="Accueil de la documentation de Noura"
			>
				<span
					class="inline-flex items-center gap-0 text-xl leading-none font-extrabold tracking-[-0.045em]"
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
					class="rounded-full px-2.5 py-0.5 text-xs font-semibold text-brand"
				>
					Docs
				</Badge>
			</a>
		</div>

		<div class="flex shrink-0 items-center gap-2">
			<Button
				variant="ghost"
				onclick={onOpenSearch}
				aria-label="Rechercher dans la documentation"
				class="size-9 rounded-full bg-muted/70 px-0 text-sm font-normal text-muted-foreground hover:bg-muted hover:text-foreground md:w-52 md:justify-between md:px-4 lg:w-60"
			>
				<span class="inline-flex items-center gap-2">
					<SearchIcon data-icon="inline-start" />
					<span class="hidden md:inline">Rechercher</span>
				</span>
				<Kbd
					class="hidden rounded-full bg-background px-2 text-xs text-brand md:inline-flex"
					aria-hidden="true"
				>
					⌘K
				</Kbd>
			</Button>

			<nav
				aria-label="Langue"
				class="inline-flex h-9 items-center gap-1 rounded-full border border-border/80 px-2.5 text-xs font-semibold text-muted-foreground"
			>
				<GlobeIcon class="mr-0.5 hidden size-3.5 shrink-0 sm:block" />
				{#each languageLinks as item, index (item.code)}
					{#if index > 0}
						<span aria-hidden="true" class="text-border">/</span>
					{/if}
					<a
						href={item.href}
						hreflang={item.lang}
						lang={item.lang}
						aria-label={item.fullLabel}
						title={item.fullLabel}
						aria-current={item.code === 'fr' ? 'page' : undefined}
						class={item.code === 'fr'
							? 'text-foreground no-underline'
							: 'text-muted-foreground no-underline transition-colors hover:text-foreground'}
					>
						{item.label}
					</a>
				{/each}
			</nav>

			<Button
				variant="ghost"
				size="icon"
				class="rounded-full text-muted-foreground hover:text-foreground"
				aria-label={isDark ? 'Passer au thème clair' : 'Passer au thème sombre'}
				onclick={onToggleTheme}
			>
				{#if isDark}
					<SunIcon />
				{:else}
					<MoonIcon />
				{/if}
			</Button>

			<Button
				href={resolve('/fr/#download')}
				class="hidden h-9 rounded-full px-4 text-sm font-semibold sm:inline-flex"
			>
				Télécharger
			</Button>
		</div>
	</div>
</header>
