<script lang="ts">
	import { asset } from '$app/paths';
	import { onMount } from 'svelte';
	import * as Accordion from '$lib/components/ui/accordion';
	import { Badge } from '$lib/components/ui/badge';
	import { Button } from '$lib/components/ui/button';
	import * as Card from '$lib/components/ui/card';
	import * as Table from '$lib/components/ui/table';
	import * as Tabs from '$lib/components/ui/tabs';
	import AppPart from '$lib/components/AppPart.svelte';
	import SeoHead from '$lib/components/SeoHead.svelte';
	import { localePrefix, type Locale } from '$lib/i18n';
	import type { PlatformTab, ProductCopy } from '$lib/product-copy';
	import {
		breadcrumbSchema,
		faqPageSchema,
		softwareApplicationSchema,
	} from '$lib/seo';
	import { siteConfig } from '$lib/site-config';

	import ArrowUpRightIcon from '$lib/components/icons/arrow-up-right.svelte';
	import CheckIcon from '$lib/components/icons/check.svelte';
	import CopyIcon from '$lib/components/icons/copy.svelte';

	let {
		locale,
		copy,
		canonical,
		links,
	}: {
		locale: Locale;
		copy: ProductCopy;
		canonical: string;
		links: Record<'download' | 'pricing' | 'solutions', string>;
	} = $props();

	const pluginsDocsUrl = `${siteConfig.githubUrl}/blob/main/docs/plugins/README.md`;
	const homeUrlByLocale: Record<Locale, string> = {
		en: siteConfig.marketingUrl,
		fr: `${siteConfig.marketingUrl}fr/`,
		es: `${siteConfig.marketingUrl}es/`,
	};
	const breadcrumbLabelByLocale: Record<Locale, string> = {
		en: 'Product',
		fr: 'Produit',
		es: 'Producto',
	};
	const learnMoreByLocale: Record<Locale, string> = {
		en: 'Explore',
		fr: 'Ouvrir',
		es: 'Explorar',
	};
	const homeUrl = $derived(homeUrlByLocale[locale]);
	const schemas = $derived([
		softwareApplicationSchema(locale),
		faqPageSchema(copy.faqs),
		breadcrumbSchema([
			{ name: 'Noura', url: homeUrl },
			{ name: breadcrumbLabelByLocale[locale], url: canonical },
		]),
	]);
	const detailHref = (slug: string) =>
		`${localePrefix[locale]}/product/${slug}/`;
	const learnMoreLabel = $derived(learnMoreByLocale[locale]);

	const architectureTableByLocale: Record<
		Locale,
		{
			heading: [string, string];
			headers: [string, string, string, string];
			rows: ReadonlyArray<{
				layer: string;
				included: string;
				format: string;
				boundary: string;
			}>;
		}
	> = {
		en: {
			heading: ['Architecture at a glance.', 'Three clear boundaries.'],
			headers: [
				'Layer',
				'Included capabilities',
				'Format on disk',
				'Permission boundary',
			],
			rows: [
				{
					layer: 'Rust core (always on)',
					included:
						'Files and folders, WYSIWYG Markdown editor, instant full-text search, OS keychain credentials, and on-device speech kernel.',
					format:
						'Plain .md files with YAML frontmatter and ordinary files; disposable index.sqlite cache.',
					boundary:
						'Validated workspace access only; rejects path traversal and symlink escapes.',
				},
				{
					layer: '6 built-in Wasm plugins (optional)',
					included:
						'Tasks, Projects, Calendar, AI (chat and Orbs), Dictation, and Meeting Transcription.',
					format:
						'Same canonical workspace files, written through shared core APIs rather than private tables.',
					boundary:
						'Runs inside Wasmtime sandbox with user-approved per-plugin capabilities; toggleable or replaceable.',
				},
				{
					layer: 'External AI tools (MCP)',
					included:
						'Built-in MCP server (noura-mcp) connecting Claude Desktop, Cursor, and custom AI agents.',
					format:
						'Reads and updates the same plain workspace files through shared Rust services.',
					boundary:
						'Explicit local authorization; never accesses OS keychain secrets or bypasses validation.',
				},
			],
		},
		fr: {
			heading: ['L’architecture en un coup d’œil.', 'Trois couches claires.'],
			headers: [
				'Couche',
				'Capacités incluses',
				'Format sur disque',
				'Frontière d’accès',
			],
			rows: [
				{
					layer: 'Noyau Rust (toujours actif)',
					included:
						'Fichiers, éditeur Markdown WYSIWYG, recherche plein texte locale, trousseau système et moteur vocal sur l’appareil.',
					format:
						'Fichiers .md ordinaires avec entête YAML et fichiers standards; index.sqlite jetable.',
					boundary:
						'Accès validé au dossier choisi; bloque la traversée de chemins et les liens symboliques hors dossier.',
				},
				{
					layer: '6 extensions Wasm intégrées (optionnelles)',
					included:
						'Tâches, Projets, Calendrier, IA (discussion et Orbs), Dictée et Transcription de réunions.',
					format:
						'Mêmes fichiers canoniques du dossier, écrits via les services partagés du noyau.',
					boundary:
						'Exécution dans le bac à sable Wasmtime avec autorisations approuvées par extension; remplaçables.',
				},
				{
					layer: 'Outils d’IA externes (MCP)',
					included:
						'Serveur MCP intégré (noura-mcp) pour Claude Desktop, Cursor et vos propres agents.',
					format:
						'Lecture et écriture sur les mêmes fichiers du dossier sans contourner la validation.',
					boundary:
						'Autorisation locale explicite; aucun accès aux clés enregistrées dans le trousseau.',
				},
			],
		},
		es: {
			heading: ['La arquitectura de un vistazo.', 'Tres capas claras.'],
			headers: [
				'Capa',
				'Capacidades incluidas',
				'Formato en disco',
				'Límite de permisos',
			],
			rows: [
				{
					layer: 'Núcleo Rust (siempre activo)',
					included:
						'Archivos y carpetas, editor Markdown WYSIWYG, búsqueda de texto completa, credenciales en el llavero del sistema y motor de voz en el dispositivo.',
					format:
						'Archivos .md planos con cabecera YAML y archivos comunes; caché index.sqlite desechable.',
					boundary:
						'Acceso validado solo a la carpeta elegida; rechaza rutas transversales y escapes por enlace simbólico.',
				},
				{
					layer: '6 complementos Wasm integrados (opcionales)',
					included:
						'Tareas, Proyectos, Calendario, IA (chat y Orbs), Dictado y Transcripción de reuniones.',
					format:
						'Los mismos archivos canónicos de la carpeta, escritos mediante las API compartidas del núcleo.',
					boundary:
						'Se ejecutan en el entorno aislado de Wasmtime con permisos aprobados por complemento; activables o reemplazables.',
				},
				{
					layer: 'Herramientas externas de IA (MCP)',
					included:
						'Servidor MCP integrado (noura-mcp) para Claude Desktop, Cursor y tus propios agentes.',
					format:
						'Lee y actualiza los mismos archivos planos del espacio mediante los servicios Rust compartidos.',
					boundary:
						'Autorización local explícita; nunca accede a secretos del llavero ni omite la validación.',
				},
			],
		},
	};
	const architectureTable = $derived(architectureTableByLocale[locale]);

	let activePlatform = $state<PlatformTab['id']>('plugins');
	let copied = $state(false);
	let copyTimer: ReturnType<typeof setTimeout> | undefined;

	function linkHref(target: 'pricing' | 'selfHosting' | 'pluginsDocs') {
		if (target === 'pricing') return links.pricing;
		if (target === 'selfHosting') return siteConfig.selfHostingUrl;
		return pluginsDocsUrl;
	}

	function syncHashTab() {
		const hash = window.location.hash.replace('#', '');
		if (hash === 'plugins' || hash === 'mcp' || hash === 'sync') {
			activePlatform = hash;
		}
	}

	async function copyCode(text: string) {
		try {
			await navigator.clipboard.writeText(text);
			copied = true;
			clearTimeout(copyTimer);
			copyTimer = setTimeout(() => (copied = false), 1800);
		} catch {
			copied = false;
		}
	}

	onMount(() => {
		syncHashTab();
		window.addEventListener('hashchange', syncHashTab);
		return () => {
			window.removeEventListener('hashchange', syncHashTab);
			clearTimeout(copyTimer);
		};
	});
</script>

<SeoHead
	title={copy.title}
	description={copy.description}
	{canonical}
	{locale}
	{schemas}
/>

<main id="main">
	<section
		class="surface-lavender w-full px-5 pt-20 pb-14 md:px-10 md:pt-24 md:pb-16"
		aria-labelledby="product-hero-heading"
	>
		<div class="mx-auto max-w-[1020px] text-center">
			<h1
				id="product-hero-heading"
				class="mx-auto mb-5 max-w-[820px] text-[clamp(42px,5.6vw,72px)] leading-[1.05] font-[560] tracking-[-0.05em] text-balance"
			>
				{copy.heading[0]}
				<em class="brand-gradient-text">{copy.heading[1]}</em>
			</h1>
			<p
				class="mx-auto max-w-[600px] text-lg leading-relaxed text-muted-foreground text-pretty"
			>
				{copy.intro}
			</p>
			<div class="mt-8 flex flex-wrap justify-center gap-3">
				<Button
					size="lg"
					href={links.download}
					class="h-12 rounded-full px-6 text-base font-bold"
				>
					{copy.primaryCta}
				</Button>
				<Button
					variant="outline"
					size="lg"
					href={links.pricing}
					class="h-12 rounded-full px-6 text-base font-bold"
				>
					{copy.secondaryCta}
				</Button>
			</div>

			<div
				class="mt-12 overflow-hidden rounded-3xl bg-background/85 p-2.5 shadow-[0_20px_60px_rgba(22,22,26,0.08)]"
			>
				<img
					class="block h-auto w-full rounded-xl"
					src={asset('/screens/files.webp')}
					alt={copy.heroAlt}
					width="2400"
					height="1560"
					decoding="async"
					loading="eager"
					fetchpriority="high"
				/>
			</div>

			<nav
				class="mt-7 flex flex-wrap justify-center gap-2"
				aria-label={copy.anchorsLabel}
			>
				{#each copy.anchors as item (item.id)}
					{@const AnchorIcon = item.icon}
					<Button
						variant="outline"
						size="default"
						href={`#${item.id}`}
						class="h-9 rounded-full bg-background/90 px-4 text-sm font-semibold"
					>
						<AnchorIcon data-icon="inline-start" />
						<span>{item.label}</span>
					</Button>
				{/each}
			</nav>
		</div>
	</section>

	<section
		class="mx-auto max-w-[1040px] px-6 py-24 md:py-28"
		aria-labelledby="bento-heading"
	>
		<div class="mb-12 max-w-[720px]">
			<h2
				id="bento-heading"
				class="m-0 text-[clamp(32px,4vw,48px)] leading-[1.08] font-[550] tracking-[-0.045em] text-balance"
			>
				<span class="text-foreground">{copy.bentoLead[0]}</span>
				{' '}
				<span class="font-medium text-muted-foreground"
					>{copy.bentoLead[1]}</span
				>
			</h2>
		</div>

		<div class="grid gap-5 md:grid-cols-2">
			{#each copy.bentoCards as card (card.id)}
				<Card.Root id={card.id} class="flex flex-col rounded-3xl pt-0 pb-6">
					<div
						data-card-media
						class="flex min-h-[250px] items-center justify-center bg-muted/70 px-6 pt-6 pb-4"
					>
						<div class="max-h-[215px] max-w-full overflow-hidden">
							<AppPart name={card.part} theme="light" fluid />
						</div>
					</div>
					<Card.Header class="gap-2 pt-3">
						<p class="m-0 text-xs font-semibold text-brand">
							{card.kicker}
						</p>
						<Card.Title class="text-xl leading-snug tracking-tight">
							{card.title}
						</Card.Title>
						<Card.Description class="text-sm leading-relaxed">
							{card.body}
						</Card.Description>
					</Card.Header>
					<Card.Footer
						class="mt-auto flex flex-wrap items-center justify-between gap-2 pt-2"
					>
						<div class="flex flex-wrap gap-1.5">
							{#each card.chips as chip (chip)}
								<Badge variant="outline" class="font-mono text-[11px]">
									{chip}
								</Badge>
							{/each}
						</div>
						<Button
							variant="link"
							href={detailHref(card.id)}
							class="h-auto p-0 font-semibold text-brand"
						>
							<span>{learnMoreLabel}</span>
							<ArrowUpRightIcon data-icon="inline-end" />
						</Button>
					</Card.Footer>
				</Card.Root>
			{/each}
		</div>
	</section>

	<section
		class="mx-auto max-w-[1040px] px-6 py-24 md:py-28"
		aria-labelledby="flow-heading"
	>
		<div class="grid gap-14 lg:grid-cols-[0.85fr_1.15fr] lg:items-start">
			<div class="flex flex-col items-start gap-4 lg:sticky lg:top-24">
				<h2
					id="flow-heading"
					class="m-0 text-[clamp(32px,4vw,46px)] leading-[1.08] font-[550] tracking-[-0.045em] text-balance"
				>
					<span class="text-foreground">{copy.flowHeading[0]}</span>
					{' '}
					<span class="font-medium text-muted-foreground"
						>{copy.flowHeading[1]}</span
					>
				</h2>
				<p class="m-0 text-base leading-relaxed text-muted-foreground">
					{copy.flowIntro}
				</p>
				<Button
					size="lg"
					href={links.download}
					class="mt-2 h-11 rounded-full px-6 font-bold"
				>
					{copy.primaryCta}
				</Button>
			</div>

			<div class="flex flex-col gap-6">
				{#each copy.flowSteps as step (step.id)}
					<Card.Root id={step.id} class="rounded-3xl pt-0">
						<div data-card-media class="bg-muted/70 px-4 pt-4">
							<img
								class="block h-auto w-full rounded-t-xl"
								src={asset(`/screens/${step.screen}.webp`)}
								alt={step.alt}
								width="2400"
								height="1560"
								loading="lazy"
								decoding="async"
							/>
						</div>
						<Card.Header class="gap-1.5 pt-3 pb-2">
							<p class="m-0 text-xs font-semibold text-brand">
								{step.kicker}
							</p>
							<Card.Title class="text-xl tracking-tight">
								{step.title}
							</Card.Title>
							<Card.Description class="text-sm leading-relaxed">
								{step.body}
							</Card.Description>
						</Card.Header>
					</Card.Root>
				{/each}
			</div>
		</div>
	</section>

	<section
		class="surface-lavender-soft w-full px-5 py-20 md:px-10 md:py-28"
		aria-labelledby="ai-heading"
	>
		<div class="mx-auto max-w-[1000px]">
			<div class="max-w-[680px]">
				<h2
					id="ai-heading"
					class="mb-4 text-[clamp(32px,4vw,48px)] leading-[1.08] font-[550] tracking-[-0.045em] text-balance"
				>
					<span class="text-foreground">{copy.aiHeading[0]}</span>
					{' '}
					<span class="font-medium text-muted-foreground"
						>{copy.aiHeading[1]}</span
					>
				</h2>
				<p
					class="m-0 text-base leading-relaxed text-muted-foreground md:text-lg"
				>
					{copy.aiIntro}
				</p>
			</div>

			<div
				class="my-10 flex justify-center rounded-3xl bg-background p-6 shadow-[0_1px_6px_rgba(15,15,16,0.04)]"
			>
				<AppPart name="ai-chat" theme="light" fluid />
			</div>

			<div class="grid gap-5 md:grid-cols-3">
				{#each copy.aiCards as card (card.id)}
					{@const CardIcon = card.icon}
					<Card.Root
						id={card.id}
						class="flex flex-col rounded-3xl bg-background shadow-[0_1px_6px_rgba(15,15,16,0.04)]"
					>
						<Card.Header class="gap-2.5">
							<div class="flex items-center gap-2">
								<CardIcon class="size-4 text-brand" />
								<span class="text-xs font-semibold text-brand"
									>{card.label}</span
								>
							</div>
							<Card.Title class="text-lg leading-snug">
								{card.title}
							</Card.Title>
							<Card.Description class="text-sm leading-relaxed">
								{card.body}
							</Card.Description>
						</Card.Header>
						<Card.Content class="mt-auto">
							<ul class="m-0 flex list-none flex-col gap-2.5 p-0">
								{#each card.facts as fact (fact)}
									<li class="flex items-start gap-2 text-xs leading-relaxed">
										<CheckIcon class="mt-0.5 size-4 shrink-0 text-brand" />
										<span>{fact}</span>
									</li>
								{/each}
							</ul>
						</Card.Content>
						<Card.Footer>
							<Button
								variant="link"
								href={detailHref(
									card.id === 'speech' ? 'transcription' : card.id,
								)}
								class="h-auto p-0 font-semibold text-brand"
							>
								<span>{learnMoreLabel}</span>
								<ArrowUpRightIcon data-icon="inline-end" />
							</Button>
						</Card.Footer>
					</Card.Root>
				{/each}
			</div>
		</div>
	</section>

	<section
		class="relative mx-auto max-w-[1040px] px-6 py-24 md:py-28"
		aria-labelledby="platform-heading"
	>
		<span id="plugins" class="pointer-events-none relative -top-24 block h-0"
		></span>
		<span id="mcp" class="pointer-events-none relative -top-24 block h-0"
		></span>
		<span id="sync" class="pointer-events-none relative -top-24 block h-0"
		></span>

		<div class="mb-10 max-w-[720px]">
			<h2
				id="platform-heading"
				class="mb-4 text-[clamp(32px,4vw,48px)] leading-[1.08] font-[550] tracking-[-0.045em] text-balance"
			>
				<span class="text-foreground">{copy.platformHeading[0]}</span>
				{' '}
				<span class="font-medium text-muted-foreground"
					>{copy.platformHeading[1]}</span
				>
			</h2>
			<p class="m-0 text-base leading-relaxed text-muted-foreground md:text-lg">
				{copy.platformIntro}
			</p>
		</div>

		<Tabs.Root bind:value={activePlatform} class="gap-6">
			<Tabs.List
				class="flex-wrap justify-start gap-1.5 rounded-2xl bg-card p-1.5 group-data-horizontal/tabs:h-auto sm:rounded-full"
			>
				{#each copy.platformTabs as tab (tab.id)}
					{@const TabIcon = tab.icon}
					<Tabs.Trigger
						value={tab.id}
						class="h-auto flex-none rounded-full px-4 py-2 text-sm font-medium"
					>
						<TabIcon />
						<span>{tab.label}</span>
					</Tabs.Trigger>
				{/each}
			</Tabs.List>

			{#each copy.platformTabs as tab (tab.id)}
				<Tabs.Content value={tab.id}>
					<Card.Root
						class="rounded-3xl [--card-spacing:--spacing(6)] md:[--card-spacing:--spacing(8)]"
					>
						<Card.Content
							class="grid gap-8 lg:grid-cols-[1fr_1.05fr] lg:items-center"
						>
							<div class="flex min-w-0 flex-col gap-4">
								<p class="m-0 text-xs font-semibold text-brand">
									{tab.kicker}
								</p>
								<h3
									class="m-0 text-2xl leading-tight font-semibold tracking-tight"
								>
									{tab.title}
								</h3>
								<p class="m-0 text-sm leading-relaxed text-muted-foreground">
									{tab.body}
								</p>

								<ol
									class="m-0 flex list-none flex-col divide-y divide-border border-t border-border p-0"
								>
									{#each tab.steps as step (step.title)}
										<li class="flex flex-col gap-0.5 py-3.5 last:pb-0">
											<strong class="text-sm font-semibold text-foreground">
												{step.title}
											</strong>
											<p
												class="m-0 text-xs leading-relaxed text-muted-foreground"
											>
												{step.detail}
											</p>
										</li>
									{/each}
								</ol>

								{#if tab.link}
									<div class="pt-1">
										<Button
											variant="link"
											href={linkHref(tab.link.target)}
											rel={tab.link.target === 'pricing'
												? undefined
												: 'noopener noreferrer'}
											class="h-auto p-0 font-semibold text-brand"
										>
											<span>{tab.link.label}</span>
											<ArrowUpRightIcon data-icon="inline-end" />
										</Button>
									</div>
								{/if}
							</div>

							<div class="flex min-w-0 items-center justify-center">
								{#if tab.part}
									<AppPart name={tab.part} theme="light" fluid />
								{:else if tab.code}
									<div class="w-full min-w-0">
										<Card.Root class="min-w-0 rounded-2xl bg-background">
											<Card.Header
												class="flex flex-row items-center justify-between gap-2"
											>
												<Card.Title class="text-xs font-semibold">
													{tab.codeTitle}
												</Card.Title>
												<Button
													variant="secondary"
													size="xs"
													class="rounded-full"
													onclick={() => copyCode(tab.code ?? '')}
												>
													<CopyIcon data-icon="inline-start" />
													<span>
														{copied ? copy.copiedLabel : copy.copyLabel}
													</span>
												</Button>
											</Card.Header>
											<Card.Content class="min-w-0">
												<pre
													class="m-0 overflow-x-auto rounded-xl bg-card p-4 font-mono text-xs leading-relaxed text-foreground"><code
														>{tab.code}</code
													></pre>
											</Card.Content>
										</Card.Root>
									</div>
								{/if}
							</div>
						</Card.Content>
					</Card.Root>
				</Tabs.Content>
			{/each}
		</Tabs.Root>
	</section>

	<section
		class="mx-auto max-w-[1040px] px-6 py-24 md:py-28"
		aria-labelledby="architecture-heading"
	>
		<div class="mb-10 max-w-[720px]">
			<h2
				id="architecture-heading"
				class="m-0 text-[clamp(32px,4vw,46px)] leading-[1.08] font-[550] tracking-[-0.045em] text-balance"
			>
				<span class="text-foreground">{architectureTable.heading[0]}</span>
				{' '}
				<span class="font-medium text-muted-foreground"
					>{architectureTable.heading[1]}</span
				>
			</h2>
		</div>

		<Card.Root class="gap-0 rounded-3xl bg-background py-0">
			<Card.Content class="p-0">
				<Table.Root>
					<Table.Header>
						<Table.Row>
							{#each architectureTable.headers as header (header)}
								<Table.Head class="font-semibold text-foreground">
									{header}
								</Table.Head>
							{/each}
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each architectureTable.rows as row (row.layer)}
							<Table.Row>
								<Table.Cell
									class="font-medium whitespace-normal text-foreground"
								>
									{row.layer}
								</Table.Cell>
								<Table.Cell class="whitespace-normal text-muted-foreground">
									{row.included}
								</Table.Cell>
								<Table.Cell class="whitespace-normal text-muted-foreground">
									{row.format}
								</Table.Cell>
								<Table.Cell class="whitespace-normal text-muted-foreground">
									{row.boundary}
								</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
			</Card.Content>
		</Card.Root>
	</section>

	<section
		class="mx-auto max-w-[1040px] px-6 py-24 md:py-28"
		aria-labelledby="matrix-heading"
	>
		<div class="mb-12 max-w-[720px]">
			<h2
				id="matrix-heading"
				class="m-0 text-[clamp(32px,4vw,46px)] leading-[1.08] font-[550] tracking-[-0.045em] text-balance"
			>
				<span class="text-foreground">{copy.matrixHeading[0]}</span>
				{' '}
				<span class="font-medium text-muted-foreground"
					>{copy.matrixHeading[1]}</span
				>
			</h2>
		</div>

		<div class="grid gap-8 sm:grid-cols-2 lg:grid-cols-4">
			{#each copy.matrixGroups as group (group.heading)}
				<div class="flex flex-col gap-4">
					<h3
						class="m-0 border-b border-border pb-3 text-sm font-semibold text-foreground"
					>
						{group.heading}
					</h3>
					<ul class="m-0 flex list-none flex-col gap-4 p-0">
						{#each group.items as item (item.name)}
							<li>
								<a
									class="group block no-underline"
									href={detailHref(item.slug)}
								>
									<strong
										class="block text-sm font-semibold text-foreground group-hover:text-brand"
									>
										{item.name}
									</strong>
									<span
										class="block text-xs leading-relaxed text-muted-foreground"
									>
										{item.detail}
									</span>
								</a>
							</li>
						{/each}
					</ul>
				</div>
			{/each}
		</div>
	</section>

	<section
		class="mx-auto max-w-[1040px] px-6 py-24 md:py-28"
		aria-labelledby="faq-heading"
	>
		<div class="grid gap-12 lg:grid-cols-[0.72fr_1.28fr] lg:items-start">
			<div>
				<h2
					id="faq-heading"
					class="m-0 text-[clamp(28px,3.2vw,38px)] leading-[1.1] font-[550] tracking-[-0.04em]"
				>
					{copy.faqHeading}
				</h2>
			</div>

			<Accordion.Root type="single" value="prodfaq-0" class="w-full">
				{#each copy.faqs as faq, index (faq.question)}
					<Accordion.Item value={`prodfaq-${index}`}>
						<Accordion.Trigger class="py-5 text-base font-medium">
							{faq.question}
						</Accordion.Trigger>
						<Accordion.Content
							class="text-sm leading-relaxed text-muted-foreground"
						>
							{faq.answer}
						</Accordion.Content>
					</Accordion.Item>
				{/each}
			</Accordion.Root>
		</div>
	</section>

	<section
		class="surface-lavender-end w-full px-6 py-20 text-center md:px-10 md:py-24"
		aria-labelledby="cta-heading"
	>
		<div class="mx-auto max-w-[680px]">
			<h2
				id="cta-heading"
				class="mb-4 text-[clamp(34px,4.4vw,52px)] leading-[1.06] font-[550] tracking-[-0.045em] text-balance"
			>
				{copy.ctaHeading[0]}
				{copy.ctaHeading[1]}
			</h2>
			<p
				class="mx-auto mb-7 max-w-[520px] text-base leading-relaxed text-muted-foreground"
			>
				{copy.ctaBody}
			</p>
			<div class="flex flex-wrap justify-center gap-3">
				<Button
					size="lg"
					href={links.download}
					class="h-11 rounded-full px-6 font-bold"
				>
					{copy.ctaDownload}
				</Button>
				<Button
					variant="outline"
					size="lg"
					href={links.solutions}
					class="h-11 rounded-full px-6 font-bold"
				>
					{copy.ctaSolutions}
				</Button>
				<Button
					variant="ghost"
					size="lg"
					href={links.pricing}
					class="h-11 rounded-full px-6 font-bold"
				>
					{copy.ctaPricing}
				</Button>
			</div>
		</div>
	</section>
</main>
