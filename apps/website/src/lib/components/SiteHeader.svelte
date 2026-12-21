<script lang="ts">
	import type { Component } from 'svelte';
	import { onMount } from 'svelte';
	import { asset, resolve } from '$app/paths';
	import { page } from '$app/state';
	import * as NavigationMenu from '$lib/components/ui/navigation-menu';
	import { navigationMenuTriggerStyle } from '$lib/components/ui/navigation-menu/navigation-menu-trigger.svelte';
	import * as Sheet from '$lib/components/ui/sheet';
	import { Button } from '$lib/components/ui/button';
	import { Separator } from '$lib/components/ui/separator';
	import {
		alternates,
		langTag,
		localeFromPath,
		localeLabel,
		localePrefix,
		locales,
		localeShortLabel,
		type Locale,
	} from '$lib/i18n';
	import { siteConfig } from '$lib/site-config';
	import { cn } from '$lib/utils';
	import Icon from '$lib/components/Icon.svelte';

	import ArrowUpRightIcon from '$lib/components/icons/arrow-up-right.svelte';
	import BookOpenIcon from '$lib/components/icons/book-open.svelte';
	import BriefcaseIcon from '$lib/components/icons/briefcase.svelte';
	import CalendarIcon from '$lib/components/icons/calendar.svelte';
	import CheckSquareIcon from '$lib/components/icons/check-square.svelte';
	import CodeIcon from '$lib/components/icons/code.svelte';
	import CpuIcon from '$lib/components/icons/cpu.svelte';
	import FileTextIcon from '$lib/components/icons/file-text.svelte';
	import InfoIcon from '$lib/components/icons/info.svelte';
	import KanbanIcon from '$lib/components/icons/kanban.svelte';
	import LayoutGridIcon from '$lib/components/icons/layout-grid.svelte';
	import MenuIcon from '$lib/components/icons/menu.svelte';
	import MicIcon from '$lib/components/icons/mic.svelte';
	import PlugIcon from '$lib/components/icons/plug.svelte';
	import RadioIcon from '$lib/components/icons/radio.svelte';
	import RefreshCwIcon from '$lib/components/icons/refresh-cw.svelte';
	import SearchIcon from '$lib/components/icons/search.svelte';
	import ShieldCheckIcon from '$lib/components/icons/shield-check.svelte';
	import MessageSquareIcon from '$lib/components/icons/message-square.svelte';
	import StickyNoteIcon from '$lib/components/icons/sticky-note.svelte';

	interface MenuItem {
		label: string;
		href: string;
		icon?: Component;
		external?: boolean;
	}

	interface MenuColumn {
		heading: string;
		items: ReadonlyArray<MenuItem>;
		more?: { label: string; href: string };
	}

	interface FeaturedCard {
		title: string;
		meta: string;
		body: string;
		href: string;
		icon: Component;
	}

	const locale = $derived(localeFromPath(page.url.pathname));

	const pathsByLocale = {
		en: {
			home: resolve('/'),
			product: resolve('/product/'),
			solutions: resolve('/solutions/'),
			pricing: resolve('/pricing/'),
			docs: resolve('/docs/'),
			blog: resolve('/blog/'),
			about: resolve('/about/'),
			download: resolve('/#download'),
		},
		fr: {
			home: resolve('/fr/'),
			product: resolve('/fr/product/'),
			solutions: resolve('/fr/solutions/'),
			pricing: resolve('/fr/pricing/'),
			docs: resolve('/fr/docs/'),
			blog: resolve('/fr/blog/'),
			about: resolve('/fr/about/'),
			download: resolve('/fr/#download'),
		},
		es: {
			home: resolve('/es/'),
			product: resolve('/es/product/'),
			solutions: resolve('/es/solutions/'),
			pricing: resolve('/es/pricing/'),
			docs: resolve('/es/docs/'),
			blog: resolve('/es/blog/'),
			about: resolve('/es/about/'),
			download: resolve('/es/#download'),
		},
	} satisfies Record<Locale, Record<string, string>>;

	const paths = $derived(pathsByLocale[locale]);
	const versions = $derived(alternates(page.url.pathname));
	const languageLinks = $derived(
		locales.map((code) => ({
			code,
			label: localeShortLabel[code],
			fullLabel: localeLabel[code],
			lang: langTag[code],
			href: versions?.[code] ?? pathsByLocale[code].home,
		})),
	);

	const productHref = (slug: string) =>
		`${localePrefix[locale]}/product/${slug}/`;
	const solutionHref = (slug: string) =>
		`${localePrefix[locale]}/solutions/${slug}/`;

	const words = {
		en: {
			skip: 'Skip to content',
			home: 'Noura home',
			nav: 'Primary navigation',
			product: 'Product',
			solutions: 'Solutions',
			pricing: 'Pricing',
			resources: 'Resources',
			docs: 'Docs',
			docsDesc: 'Guides, self-hosting, plugins, and workspace format.',
			blog: 'Blog',
			blogDesc: 'Product comparisons, architecture notes, and workflow essays.',
			about: 'About',
			aboutDesc: 'Mission, local-first principles, and company details.',
			account: 'Account',
			download: 'Download',
			openMenu: 'Open menu',
			menuDesc:
				'Browse Noura product features, solutions, resources, and pricing.',
			featuredHeading: 'Featured',
			language: 'Language',
		},
		fr: {
			skip: 'Aller au contenu',
			home: 'Accueil de Noura',
			nav: 'Navigation principale',
			product: 'Produit',
			solutions: 'Solutions',
			pricing: 'Tarifs',
			resources: 'Ressources',
			docs: 'Documentation',
			docsDesc: 'Guides, auto-hébergement, extensions et format de fichiers.',
			blog: 'Blogue',
			blogDesc: 'Comparatifs, notes d’architecture et guides de travail.',
			about: 'À propos',
			aboutDesc: 'Mission, principes locaux et informations sur l’entreprise.',
			account: 'Compte',
			download: 'Télécharger',
			openMenu: 'Ouvrir le menu',
			menuDesc:
				'Parcourez les fonctionnalités, solutions, ressources et tarifs de Noura.',
			featuredHeading: 'En vedette',
			language: 'Langue',
		},
		es: {
			skip: 'Ir al contenido',
			home: 'Inicio de Noura',
			nav: 'Navegación principal',
			product: 'Producto',
			solutions: 'Soluciones',
			pricing: 'Precios',
			resources: 'Recursos',
			docs: 'Documentación',
			docsDesc: 'Guías, autoalojamiento, complementos y formato de archivos.',
			blog: 'Blog',
			blogDesc:
				'Comparativas, notas de arquitectura y guías de flujo de trabajo.',
			about: 'Acerca de',
			aboutDesc: 'Misión, principios locales e información de la empresa.',
			account: 'Cuenta',
			download: 'Descargar',
			openMenu: 'Abrir menú',
			menuDesc:
				'Explora las funciones, soluciones, recursos y precios de Noura.',
			featuredHeading: 'Destacados',
			language: 'Idioma',
		},
	} satisfies Record<Locale, Record<string, string>>;

	const t = $derived(words[locale]);

	const productColumnsByLocale = $derived<Record<Locale, ReadonlyArray<MenuColumn>>>({
		en: [
			{
				heading: 'Workspace',
				items: [
					{
						label: 'Markdown notes',
						href: productHref('notes'),
						icon: StickyNoteIcon,
					},
					{
						label: 'Files & PDFs',
						href: productHref('files'),
						icon: FileTextIcon,
					},
					{
						label: 'Full-text search',
						href: productHref('search'),
						icon: SearchIcon,
					},
				],
			},
			{
				heading: 'Planning',
				items: [
					{
						label: 'Tasks & inbox',
						href: productHref('tasks'),
						icon: CheckSquareIcon,
					},
					{
						label: 'Project boards',
						href: productHref('projects'),
						icon: KanbanIcon,
					},
					{
						label: 'Calendar',
						href: productHref('calendar'),
						icon: CalendarIcon,
					},
				],
			},
			{
				heading: 'AI & voice',
				items: [
					{
						label: 'AI chat',
						href: productHref('ai'),
						icon: MessageSquareIcon,
					},
					{
						label: 'Orbs',
						href: productHref('orbs'),
						icon: CpuIcon,
					},
					{
						label: 'Local dictation',
						href: productHref('dictation'),
						icon: MicIcon,
					},
					{
						label: 'Transcription',
						href: productHref('transcription'),
						icon: RadioIcon,
					},
				],
			},
			{
				heading: 'Platform',
				items: [
					{
						label: 'All features',
						href: paths.product,
						icon: LayoutGridIcon,
					},
					{
						label: 'Wasm plugins',
						href: productHref('plugins'),
						icon: PlugIcon,
					},
					{
						label: 'MCP server',
						href: productHref('mcp'),
						icon: CodeIcon,
					},
					{
						label: 'Encrypted sync',
						href: productHref('sync'),
						icon: RefreshCwIcon,
					},
					{
						label: 'Self-hosting',
						href: siteConfig.selfHostingUrl,
						icon: ShieldCheckIcon,
						external: true,
					},
				],
			},
		],
		fr: [
			{
				heading: 'Espace',
				items: [
					{
						label: 'Notes Markdown',
						href: productHref('notes'),
						icon: StickyNoteIcon,
					},
					{
						label: 'Fichiers et PDF',
						href: productHref('files'),
						icon: FileTextIcon,
					},
					{
						label: 'Recherche plein texte',
						href: productHref('search'),
						icon: SearchIcon,
					},
				],
			},
			{
				heading: 'Planification',
				items: [
					{
						label: 'Tâches et boîte',
						href: productHref('tasks'),
						icon: CheckSquareIcon,
					},
					{
						label: 'Tableaux de projet',
						href: productHref('projects'),
						icon: KanbanIcon,
					},
					{
						label: 'Calendrier',
						href: productHref('calendar'),
						icon: CalendarIcon,
					},
				],
			},
			{
				heading: 'IA et voix',
				items: [
					{
						label: 'Clavardage IA',
						href: productHref('ai'),
						icon: MessageSquareIcon,
					},
					{
						label: 'Orbs',
						href: productHref('orbs'),
						icon: CpuIcon,
					},
					{
						label: 'Dictée locale',
						href: productHref('dictation'),
						icon: MicIcon,
					},
					{
						label: 'Transcription',
						href: productHref('transcription'),
						icon: RadioIcon,
					},
				],
			},
			{
				heading: 'Plateforme',
				items: [
					{
						label: 'Toutes les fonctions',
						href: paths.product,
						icon: LayoutGridIcon,
					},
					{
						label: 'Extensions Wasm',
						href: productHref('plugins'),
						icon: PlugIcon,
					},
					{
						label: 'Serveur MCP',
						href: productHref('mcp'),
						icon: CodeIcon,
					},
					{
						label: 'Synchro chiffrée',
						href: productHref('sync'),
						icon: RefreshCwIcon,
					},
					{
						label: 'Auto-hébergement',
						href: siteConfig.selfHostingUrl,
						icon: ShieldCheckIcon,
						external: true,
					},
				],
			},
		],
		es: [
			{
				heading: 'Espacio',
				items: [
					{
						label: 'Notas en Markdown',
						href: productHref('notes'),
						icon: StickyNoteIcon,
					},
					{
						label: 'Archivos y PDF',
						href: productHref('files'),
						icon: FileTextIcon,
					},
					{
						label: 'Búsqueda de texto',
						href: productHref('search'),
						icon: SearchIcon,
					},
				],
			},
			{
				heading: 'Planificación',
				items: [
					{
						label: 'Tareas y bandeja',
						href: productHref('tasks'),
						icon: CheckSquareIcon,
					},
					{
						label: 'Tableros de proyecto',
						href: productHref('projects'),
						icon: KanbanIcon,
					},
					{
						label: 'Calendario',
						href: productHref('calendar'),
						icon: CalendarIcon,
					},
				],
			},
			{
				heading: 'IA y voz',
				items: [
					{
						label: 'Chat de IA',
						href: productHref('ai'),
						icon: MessageSquareIcon,
					},
					{
						label: 'Orbs',
						href: productHref('orbs'),
						icon: CpuIcon,
					},
					{
						label: 'Dictado local',
						href: productHref('dictation'),
						icon: MicIcon,
					},
					{
						label: 'Transcripción',
						href: productHref('transcription'),
						icon: RadioIcon,
					},
				],
			},
			{
				heading: 'Plataforma',
				items: [
					{
						label: 'Todas las funciones',
						href: paths.product,
						icon: LayoutGridIcon,
					},
					{
						label: 'Complementos Wasm',
						href: productHref('plugins'),
						icon: PlugIcon,
					},
					{
						label: 'Servidor MCP',
						href: productHref('mcp'),
						icon: CodeIcon,
					},
					{
						label: 'Sincronización cifrada',
						href: productHref('sync'),
						icon: RefreshCwIcon,
					},
					{
						label: 'Autoalojamiento',
						href: siteConfig.selfHostingUrl,
						icon: ShieldCheckIcon,
						external: true,
					},
				],
			},
		],
	});

	const productColumns = $derived(productColumnsByLocale[locale]);

	const solutionsColumnsByLocale = $derived<Record<Locale, ReadonlyArray<MenuColumn>>>({
		en: [
			{
				heading: 'Audiences',
				items: [
					{ label: 'Students', href: solutionHref('students') },
					{
						label: 'Small businesses',
						href: solutionHref('small-business'),
					},
					{
						label: 'Solo & researchers',
						href: solutionHref('solo'),
					},
					{
						label: 'Developers & AI builders',
						href: solutionHref('developers'),
					},
					{
						label: 'Linux users',
						href: solutionHref('linux'),
					},
				],
				more: { label: 'See all solutions', href: paths.solutions },
			},
			{
				heading: 'Workflows',
				items: [
					{
						label: 'Course notes & deadlines',
						href: solutionHref('course-notes'),
					},
					{
						label: 'Team projects & boards',
						href: solutionHref('team-projects'),
					},
					{
						label: 'Voice & meeting notes',
						href: solutionHref('voice-workflows'),
					},
					{
						label: 'Local AI & MCP',
						href: solutionHref('local-ai'),
					},
				],
			},
			{
				heading: 'Ownership',
				items: [
					{
						label: 'Privacy & file ownership',
						href: solutionHref('privacy'),
					},
					{
						label: 'Self-hosted server',
						href: siteConfig.selfHostingUrl,
						external: true,
					},
					{ label: 'Sync pricing', href: paths.pricing },
				],
			},
		],
		fr: [
			{
				heading: 'Profils',
				items: [
					{ label: 'Étudiants', href: solutionHref('students') },
					{
						label: 'Petites entreprises',
						href: solutionHref('small-business'),
					},
					{
						label: 'Autonomes et recherche',
						href: solutionHref('solo'),
					},
					{
						label: 'Développeurs et IA',
						href: solutionHref('developers'),
					},
					{
						label: 'Utilisateurs Linux',
						href: solutionHref('linux'),
					},
				],
				more: { label: 'Voir toutes les solutions', href: paths.solutions },
			},
			{
				heading: 'Usages',
				items: [
					{
						label: 'Notes de cours et examens',
						href: solutionHref('course-notes'),
					},
					{
						label: 'Projets d’équipe',
						href: solutionHref('team-projects'),
					},
					{
						label: 'Dictée et réunions locales',
						href: solutionHref('voice-workflows'),
					},
					{
						label: 'IA locale et MCP',
						href: solutionHref('local-ai'),
					},
				],
			},
			{
				heading: 'Confiance',
				items: [
					{
						label: 'Propriété et confidentialité',
						href: solutionHref('privacy'),
					},
					{
						label: 'Serveur auto-hébergé',
						href: siteConfig.selfHostingUrl,
						external: true,
					},
					{
						label: 'Forfaits de synchronisation',
						href: paths.pricing,
					},
				],
			},
		],
		es: [
			{
				heading: 'Perfiles',
				items: [
					{ label: 'Estudiantes', href: solutionHref('students') },
					{
						label: 'Pequeñas empresas',
						href: solutionHref('small-business'),
					},
					{
						label: 'Autónomos e investigación',
						href: solutionHref('solo'),
					},
					{
						label: 'Desarrolladores e IA',
						href: solutionHref('developers'),
					},
					{
						label: 'Usuarios de Linux',
						href: solutionHref('linux'),
					},
				],
				more: { label: 'Ver todas las soluciones', href: paths.solutions },
			},
			{
				heading: 'Flujos de trabajo',
				items: [
					{
						label: 'Apuntes y entregas',
						href: solutionHref('course-notes'),
					},
					{
						label: 'Proyectos en equipo',
						href: solutionHref('team-projects'),
					},
					{
						label: 'Dictado y reuniones',
						href: solutionHref('voice-workflows'),
					},
					{
						label: 'IA local y MCP',
						href: solutionHref('local-ai'),
					},
				],
			},
			{
				heading: 'Control',
				items: [
					{
						label: 'Privacidad y propiedad',
						href: solutionHref('privacy'),
					},
					{
						label: 'Servidor autoalojado',
						href: siteConfig.selfHostingUrl,
						external: true,
					},
					{
						label: 'Precios de sincronización',
						href: paths.pricing,
					},
				],
			},
		],
	});

	const solutionsColumns = $derived(solutionsColumnsByLocale[locale]);

	const featuredSolutionsByLocale = $derived<Record<Locale, ReadonlyArray<FeaturedCard>>>({
		en: [
			{
				title: 'Small businesses',
				meta: 'Up to 20 members',
				body: 'Notes, project boards, and encrypted sync from $4/mo yearly.',
				href: solutionHref('small-business'),
				icon: BriefcaseIcon,
			},
			{
				title: 'Students',
				meta: 'Free',
				body: 'Offline Markdown notes, PDFs, calendar, and shared groups.',
				href: solutionHref('students'),
				icon: BookOpenIcon,
			},
		],
		fr: [
			{
				title: 'Petites entreprises',
				meta: 'Jusqu’à 20 membres',
				body: 'Notes, projets et synchro chiffrée dès 4\u00a0$ US/mois.',
				href: solutionHref('small-business'),
				icon: BriefcaseIcon,
			},
			{
				title: 'Étudiants',
				meta: 'Gratuit',
				body: 'Notes hors ligne, PDF, calendrier et travaux jusqu’à 4.',
				href: solutionHref('students'),
				icon: BookOpenIcon,
			},
		],
		es: [
			{
				title: 'Pequeñas empresas',
				meta: 'Hasta 20 miembros',
				body: 'Notas, tableros y sincronización cifrada desde 4\u00a0US$/mes.',
				href: solutionHref('small-business'),
				icon: BriefcaseIcon,
			},
			{
				title: 'Estudiantes',
				meta: 'Gratis',
				body: 'Notas en Markdown sin conexión, PDF, calendario y grupos.',
				href: solutionHref('students'),
				icon: BookOpenIcon,
			},
		],
	});

	const featuredSolutions = $derived(featuredSolutionsByLocale[locale]);

	const resourceItems = $derived([
		{
			label: t.docs,
			description: t.docsDesc,
			href: paths.docs,
			icon: FileTextIcon,
		},
		{
			label: t.blog,
			description: t.blogDesc,
			href: paths.blog,
			icon: BookOpenIcon,
		},
		{
			label: t.about,
			description: t.aboutDesc,
			href: paths.about,
			icon: InfoIcon,
		},
	]);

	let mobileOpen = $state(false);
	let scrolled = $state(false);

	onMount(() => {
		scrolled = window.scrollY > 4;
	});
</script>

<svelte:window onscroll={() => (scrolled = window.scrollY > 4)} />

<a
	class="sr-only focus:not-sr-only focus:fixed focus:top-3 focus:left-4 focus:z-50 focus:rounded-full focus:bg-primary focus:px-4 focus:py-2 focus:text-sm focus:font-semibold focus:text-primary-foreground"
	href="#main"
>
	{t.skip}
</a>

<header
	class={cn(
		'sticky top-0 z-40 border-b transition-[border-color,background-color] duration-200',
		scrolled
			? 'border-border/70 bg-background/90 backdrop-blur-md'
			: 'border-transparent bg-transparent',
	)}
>
	<div
		class="mx-auto flex h-[72px] max-w-[1040px] items-center justify-between gap-4 px-5 md:px-6"
	>
		<div class="flex items-center gap-6">
			<a
				class="inline-flex items-center gap-0 text-[22px] leading-none font-extrabold tracking-[-0.045em] text-foreground no-underline"
				href={paths.home}
				aria-label={t.home}
			>
				<img
					src={asset('/logo.png')}
					alt=""
					width="44"
					height="44"
					class="-ml-1.5 size-11 shrink-0 translate-y-[0.5px]"
					aria-hidden="true"
				/>
				<span>Noura</span>
			</a>

			<NavigationMenu.Root
				aria-label={t.nav}
				class="hidden lg:flex"
				viewport={false}
			>
				<NavigationMenu.List class="gap-1">
					<NavigationMenu.Item>
						<NavigationMenu.Trigger class="rounded-full font-semibold">
							{t.product}
						</NavigationMenu.Trigger>
						<NavigationMenu.Content
							class="rounded-2xl border border-border bg-popover p-5 shadow-xl lg:left-0 lg:w-[780px]"
						>
							<div class="grid grid-cols-4 gap-5">
								{#each productColumns as col (col.heading)}
									<div class="flex flex-col gap-2">
										<p class="px-2 text-xs font-semibold text-muted-foreground">
											{col.heading}
										</p>
										<ul class="m-0 flex list-none flex-col gap-1 p-0">
											{#each col.items as item (item.label)}
												{@const ItemIcon = item.icon}
												<li>
													<NavigationMenu.Link
														href={item.href}
														rel={item.external
															? 'noopener noreferrer'
															: undefined}
														class="flex flex-row items-center gap-2.5 rounded-lg px-2 py-1.5 text-sm font-semibold text-foreground no-underline hover:bg-muted"
													>
														{#if ItemIcon}
															<span
																class="flex size-7 shrink-0 items-center justify-center rounded-md bg-secondary text-secondary-foreground"
															>
																<ItemIcon class="size-3.5" />
															</span>
														{/if}
														<span>{item.label}</span>
													</NavigationMenu.Link>
												</li>
											{/each}
										</ul>
									</div>
								{/each}
							</div>
						</NavigationMenu.Content>
					</NavigationMenu.Item>

					<NavigationMenu.Item>
						<NavigationMenu.Trigger class="rounded-full font-semibold">
							{t.solutions}
						</NavigationMenu.Trigger>
						<NavigationMenu.Content
							class="rounded-2xl border border-border bg-popover p-5 shadow-xl lg:-left-16 lg:w-[760px]"
						>
							<div class="grid grid-cols-[1fr_1fr_1fr_1.45fr] gap-5">
								{#each solutionsColumns as col (col.heading)}
									<div class="flex flex-col gap-2">
										<p class="px-2 text-xs font-semibold text-muted-foreground">
											{col.heading}
										</p>
										<ul class="m-0 flex list-none flex-col gap-1 p-0">
											{#each col.items as item (item.label)}
												<li>
													<NavigationMenu.Link
														href={item.href}
														rel={item.external
															? 'noopener noreferrer'
															: undefined}
														class="block rounded-lg px-2 py-1.5 text-sm font-semibold text-foreground no-underline hover:bg-muted"
													>
														{item.label}
													</NavigationMenu.Link>
												</li>
											{/each}
										</ul>
										{#if col.more}
											<NavigationMenu.Link
												href={col.more.href}
												class="mt-1 inline-flex flex-row items-center gap-1 px-2 text-xs font-bold text-brand no-underline hover:bg-transparent hover:underline"
											>
												<span>{col.more.label}</span>
												<ArrowUpRightIcon class="size-3.5" />
											</NavigationMenu.Link>
										{/if}
									</div>
								{/each}

								<div class="flex flex-col gap-2">
									<p class="px-1 text-xs font-semibold text-muted-foreground">
										{t.featuredHeading}
									</p>
									<div class="flex flex-col gap-2.5">
										{#each featuredSolutions as card (card.title)}
											{@const CardIcon = card.icon}
											<NavigationMenu.Link
												href={card.href}
												class="flex flex-row items-start gap-3 rounded-xl border border-border bg-card p-3 no-underline transition-colors hover:bg-accent"
											>
												<span
													class="flex size-9 shrink-0 items-center justify-center rounded-lg bg-secondary text-secondary-foreground"
												>
													<CardIcon class="size-4" />
												</span>
												<span class="flex min-w-0 flex-col gap-0.5">
													<span class="text-xs font-semibold text-brand">
														{card.meta}
													</span>
													<strong class="text-sm font-bold text-foreground">
														{card.title}
													</strong>
													<span
														class="text-xs leading-snug text-muted-foreground"
													>
														{card.body}
													</span>
												</span>
											</NavigationMenu.Link>
										{/each}
									</div>
								</div>
							</div>
						</NavigationMenu.Content>
					</NavigationMenu.Item>

					<NavigationMenu.Item>
						<NavigationMenu.Trigger class="rounded-full font-semibold">
							{t.resources}
						</NavigationMenu.Trigger>
						<NavigationMenu.Content
							class="rounded-2xl border border-border bg-popover p-3 shadow-xl lg:left-0 lg:w-[300px]"
						>
							<ul class="m-0 flex list-none flex-col gap-1 p-0">
								{#each resourceItems as item (item.label)}
									{@const ItemIcon = item.icon}
									<li>
										<NavigationMenu.Link
											href={item.href}
											class="flex flex-row items-start gap-3 rounded-xl px-2.5 py-2.5 no-underline transition-colors hover:bg-muted"
										>
											<span
												class="mt-0.5 flex size-8 shrink-0 items-center justify-center rounded-lg bg-secondary text-secondary-foreground"
											>
												<ItemIcon class="size-4" />
											</span>
											<span class="flex min-w-0 flex-col gap-0.5">
												<span class="text-sm font-semibold text-foreground">
													{item.label}
												</span>
												<span
													class="text-xs leading-snug text-muted-foreground"
												>
													{item.description}
												</span>
											</span>
										</NavigationMenu.Link>
									</li>
								{/each}
							</ul>
						</NavigationMenu.Content>
					</NavigationMenu.Item>

					<NavigationMenu.Item>
						<NavigationMenu.Link
							href={siteConfig.githubUrl}
							class={cn(
								navigationMenuTriggerStyle(),
								'rounded-full font-semibold no-underline',
							)}
						>
							GitHub
						</NavigationMenu.Link>
					</NavigationMenu.Item>

					<NavigationMenu.Item>
						<NavigationMenu.Link
							href={paths.pricing}
							class={cn(
								navigationMenuTriggerStyle(),
								'rounded-full font-semibold no-underline',
							)}
						>
							{t.pricing}
						</NavigationMenu.Link>
					</NavigationMenu.Item>
				</NavigationMenu.List>
			</NavigationMenu.Root>
		</div>

		<div class="flex items-center gap-1.5 lg:gap-2">
			<nav
				class="hidden items-center gap-1 px-1.5 text-xs font-semibold sm:inline-flex"
				aria-label={t.language}
			>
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
						aria-current={item.code === locale ? 'page' : undefined}
						class={cn(
							'rounded px-1 py-0.5 no-underline transition-colors',
							item.code === locale
								? 'text-foreground'
								: 'text-muted-foreground hover:text-foreground',
						)}
					>
						{item.label}
					</a>
				{/each}
			</nav>

			<Button
				variant="ghost"
				size="icon"
				href={siteConfig.accountUrl}
				aria-label={t.account}
				title={t.account}
				class="rounded-full"
			>
				<Icon name="account" size={22} class="size-[22px]" />
			</Button>

			<Button
				href={paths.download}
				size="default"
				class="h-9 rounded-full px-4 text-sm font-semibold"
			>
				{t.download}
			</Button>

			<Sheet.Root bind:open={mobileOpen}>
				<Sheet.Trigger>
					{#snippet child({ props })}
						<Button
							{...props}
							variant="ghost"
							size="icon"
							aria-label={t.openMenu}
							class="rounded-full lg:hidden"
						>
							<MenuIcon />
						</Button>
					{/snippet}
				</Sheet.Trigger>
				<Sheet.Content side="right" class="w-80 overflow-y-auto">
					<Sheet.Header>
						<Sheet.Title
							class="inline-flex items-center gap-0 text-xl font-extrabold tracking-tight"
						>
							<img
								src={asset('/logo.png')}
								alt=""
								width="40"
								height="40"
								class="-ml-1.5 size-10 shrink-0 translate-y-[0.5px]"
								aria-hidden="true"
							/>
							<span>Noura</span>
						</Sheet.Title>
						<Sheet.Description class="sr-only">{t.menuDesc}</Sheet.Description>
					</Sheet.Header>

					<nav class="flex flex-col gap-5 px-4 pb-8" aria-label={t.nav}>
						<div class="flex flex-col gap-2">
							<a
								class="text-base font-bold text-foreground no-underline"
								href={paths.product}
								onclick={() => (mobileOpen = false)}
							>
								{t.product}
							</a>
							<div class="grid grid-cols-2 gap-x-3 gap-y-2">
								{#each productColumns
									.flatMap((c) => c.items)
									.filter((i) => !i.external && i.href !== paths.product) as item (item.label)}
									<a
										class="text-sm font-medium text-muted-foreground no-underline hover:text-foreground"
										href={item.href}
										onclick={() => (mobileOpen = false)}
									>
										{item.label}
									</a>
								{/each}
							</div>
						</div>

						<Separator />

						<div class="flex flex-col gap-2">
							<a
								class="text-base font-bold text-foreground no-underline"
								href={paths.solutions}
								onclick={() => (mobileOpen = false)}
							>
								{t.solutions}
							</a>
							<div class="grid grid-cols-2 gap-x-3 gap-y-2">
								{#each solutionsColumns
									.flatMap((c) => c.items)
									.filter((i) => !i.external && i.href !== paths.pricing) as item (item.label)}
									<a
										class="text-sm font-medium text-muted-foreground no-underline hover:text-foreground"
										href={item.href}
										onclick={() => (mobileOpen = false)}
									>
										{item.label}
									</a>
								{/each}
							</div>
						</div>

						<Separator />

						<div class="flex flex-col gap-2.5">
							<div class="flex flex-col gap-2">
								<span class="text-base font-bold text-foreground">
									{t.resources}
								</span>
								<div class="grid grid-cols-2 gap-x-3 gap-y-2">
									{#each resourceItems as item (item.label)}
										<a
											class="text-sm font-medium text-muted-foreground no-underline hover:text-foreground"
											href={item.href}
											onclick={() => (mobileOpen = false)}
										>
											{item.label}
										</a>
									{/each}
								</div>
							</div>
							<a
								class="text-base font-bold text-foreground no-underline"
								href={siteConfig.githubUrl}
								onclick={() => (mobileOpen = false)}
							>
								GitHub
							</a>
							<a
								class="text-base font-bold text-foreground no-underline"
								href={paths.pricing}
								onclick={() => (mobileOpen = false)}
							>
								{t.pricing}
							</a>
							<a
								class="text-base font-bold text-foreground no-underline"
								href={siteConfig.accountUrl}
								onclick={() => (mobileOpen = false)}
							>
								{t.account}
							</a>
						</div>

						<Separator />

						<div
							class="flex items-center gap-2 text-sm font-semibold"
							aria-label={t.language}
						>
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
									aria-current={item.code === locale ? 'page' : undefined}
									onclick={() => (mobileOpen = false)}
									class={cn(
										'no-underline transition-colors',
										item.code === locale
											? 'text-foreground'
											: 'text-muted-foreground hover:text-foreground',
									)}
								>
									{item.label}
								</a>
							{/each}
						</div>
					</nav>
				</Sheet.Content>
			</Sheet.Root>
		</div>
	</div>
</header>
