<script lang="ts">
	import { asset } from '$app/paths';
	import * as Accordion from '$lib/components/ui/accordion';
	import { Badge } from '$lib/components/ui/badge';
	import { Button } from '$lib/components/ui/button';
	import * as Card from '$lib/components/ui/card';
	import { Separator } from '$lib/components/ui/separator';
	import * as Table from '$lib/components/ui/table';
	import AppPart from '$lib/components/AppPart.svelte';
	import SeoHead from '$lib/components/SeoHead.svelte';
	import { localePrefix, type Locale } from '$lib/i18n';
	import { breadcrumbSchema, faqPageSchema } from '$lib/seo';
	import { siteConfig } from '$lib/site-config';
	import { solutionPages, type SolutionDetailData } from '$lib/solution-pages';

	import ArrowLeftIcon from '$lib/components/icons/arrow-left.svelte';
	import ArrowUpRightIcon from '$lib/components/icons/arrow-up-right.svelte';

	let {
		locale,
		pageData,
		canonical,
		links,
	}: {
		locale: Locale;
		pageData: SolutionDetailData;
		canonical: string;
		links: Record<'download' | 'pricing' | 'product' | 'solutions', string>;
	} = $props();

	const uiByLocale: Record<
		Locale,
		{
			back: string;
			primaryCta: string;
			secondaryCta: string;
			syncLabel: string;
			setupKicker: string;
			guaranteeKicker: string;
			guaranteeHeading: string;
			faqKicker: string;
			faqHeading: string;
			relatedKicker: string;
			relatedHeading: string;
			ctaHeading: [string, string];
			ctaBody: string;
			pricingCta: string;
		}
	> = {
		en: {
			back: 'Solutions',
			primaryCta: 'Download Noura',
			secondaryCta: 'Explore product',
			syncLabel: 'Sync option',
			setupKicker: 'Getting started',
			guaranteeKicker: 'Guarantees',
			guaranteeHeading: 'Same plain-file foundation.',
			faqKicker: 'Questions',
			faqHeading: 'Common questions.',
			relatedKicker: 'More solutions',
			relatedHeading: 'Explore other workflows.',
			ctaHeading: [
				'Try Noura with one folder.',
				'Shape plugins as you go.',
			],
			ctaBody:
				'Install the desktop app for macOS, Windows, or Linux. Local workspaces need no account.',
			pricingCta: 'View pricing',
		},
		fr: {
			back: 'Solutions',
			primaryCta: 'Télécharger Noura',
			secondaryCta: 'Voir les fonctionnalités',
			syncLabel: 'Synchronisation',
			setupKicker: 'Démarrage',
			guaranteeKicker: 'Garanties',
			guaranteeHeading: 'Même fondation de fichiers.',
			faqKicker: 'Questions',
			faqHeading: 'Questions fréquentes.',
			relatedKicker: 'Autres solutions',
			relatedHeading: 'Explorez d’autres usages.',
			ctaHeading: [
				'Essayez Noura avec un dossier.',
				'Ajustez les extensions au besoin.',
			],
			ctaBody:
				'Installez l’application sur macOS, Windows ou Linux. Aucun compte requis en local.',
			pricingCta: 'Voir les tarifs',
		},
		es: {
			back: 'Soluciones',
			primaryCta: 'Descargar Noura',
			secondaryCta: 'Explorar producto',
			syncLabel: 'Opción de sincronización',
			setupKicker: 'Primeros pasos',
			guaranteeKicker: 'Garantías',
			guaranteeHeading: 'La misma base de archivos planos.',
			faqKicker: 'Preguntas',
			faqHeading: 'Preguntas frecuentes.',
			relatedKicker: 'Más soluciones',
			relatedHeading: 'Explora otros flujos de trabajo.',
			ctaHeading: [
				'Prueba Noura con una carpeta.',
				'Ajusta los plugins sobre la marcha.',
			],
			ctaBody:
				'Instala la aplicación de escritorio para macOS, Windows o Linux. Los espacios locales no requieren cuenta.',
			pricingCta: 'Ver precios',
		},
	};
	const homeUrlByLocale: Record<Locale, string> = {
		en: siteConfig.marketingUrl,
		fr: `${siteConfig.marketingUrl}fr/`,
		es: `${siteConfig.marketingUrl}es/`,
	};
	const solutionsIndexUrlByLocale: Record<Locale, string> = {
		en: `${siteConfig.marketingUrl}solutions/`,
		fr: `${siteConfig.marketingUrl}fr/solutions/`,
		es: `${siteConfig.marketingUrl}es/solutions/`,
	};

	const ui = $derived(uiByLocale[locale]);
	const homeUrl = $derived(homeUrlByLocale[locale]);
	const solutionsIndexUrl = $derived(solutionsIndexUrlByLocale[locale]);
	const schemas = $derived([
		faqPageSchema(pageData.faqs),
		breadcrumbSchema([
			{ name: 'Noura', url: homeUrl },
			{ name: ui.back, url: solutionsIndexUrl },
			{ name: pageData.name, url: canonical },
		]),
	]);
	const relatedPages = $derived(
		pageData.related.map((slug) => solutionPages[slug][locale]),
	);
	const detailHref = (slug: string) =>
		`${localePrefix[locale]}/solutions/${slug}/`;

	const privacyComparisonByLocale: Record<
		Locale,
		{
			heading: [string, string];
			columns: [string, string, string, string];
			rows: ReadonlyArray<{ label: string; values: [string, string, string] }>;
		}
	> = {
		en: {
			heading: [
				'Compare storage and sync modes.',
				'Same plain files everywhere.',
			],
			columns: [
				'Criteria',
				'Local-only (default)',
				'Hosted E2EE sync',
				'Self-hosted sync (MIT)',
			],
			rows: [
				{
					label: 'Account required',
					values: ['No', 'Yes', 'On your own server'],
				},
				{
					label: 'Server sees plaintext',
					values: [
						'No server involved',
						'Never (ciphertext only)',
						'Never (ciphertext only)',
					],
				},
				{
					label: 'Cost and storage',
					values: [
						'$0; limited only by your disk',
						'Free (100 MB), Standard ($4/mo), Plus ($8/mo)',
						'$0 software (your server cost)',
					],
				},
				{
					label: 'Works offline',
					values: [
						'100% offline',
						'Full offline edits; syncs when online',
						'Full offline edits; syncs when online',
					],
				},
				{
					label: 'License',
					values: [
						'MIT',
						'MIT client and hosted service',
						'MIT (self-hosted on your infrastructure)',
					],
				},
			],
		},
		fr: {
			heading: [
				'Comparer les modes de stockage.',
				'Mêmes fichiers locaux partout.',
			],
			columns: [
				'Critère',
				'Local seulement (par défaut)',
				'Synchro chiffrée hébergée',
				'Synchro auto-hébergée (MIT)',
			],
			rows: [
				{
					label: 'Compte requis',
					values: ['Non', 'Oui', 'Sur votre propre serveur'],
				},
				{
					label: 'Le serveur lit le contenu',
					values: [
						'Aucun serveur',
						'Jamais (données chiffrées seulement)',
						'Jamais (données chiffrées seulement)',
					],
				},
				{
					label: 'Coût et stockage',
					values: [
						'0\u00a0$; limité par votre disque',
						'Gratuit (100\u00a0Mo), Standard (4\u00a0$\u00a0US/mois), Plus (8\u00a0$\u00a0US/mois)',
						'0\u00a0$ pour le logiciel (votre serveur)',
					],
				},
				{
					label: 'Fonctionne hors ligne',
					values: [
						'100\u00a0% hors ligne',
						'Édition hors ligne complète; synchro au retour',
						'Édition hors ligne complète; synchro au retour',
					],
				},
				{
					label: 'Licence',
					values: [
						'MIT',
						'Client MIT et service hébergé',
						'MIT (auto-hébergé sur votre infrastructure)',
					],
				},
			],
		},
		es: {
			heading: [
				'Compara los modos de almacenamiento.',
				'Los mismos archivos planos en todas partes.',
			],
			columns: [
				'Criterio',
				'Solo local (por defecto)',
				'Sincronización cifrada alojada',
				'Sincronización autoalojada (MIT)',
			],
			rows: [
				{
					label: 'Requiere cuenta',
					values: ['No', 'Sí', 'En tu propio servidor'],
				},
				{
					label: 'El servidor lee el contenido',
					values: [
						'Sin servidor',
						'Nunca (solo datos cifrados)',
						'Nunca (solo datos cifrados)',
					],
				},
				{
					label: 'Costo y almacenamiento',
					values: [
						'$0 USD; limitado solo por tu disco',
						'Gratis (100 MB), Estándar ($4 USD/mes), Plus ($8 USD/mes)',
						'$0 USD por el software (costo de tu servidor)',
					],
				},
				{
					label: 'Funciona sin conexión',
					values: [
						'100 % sin conexión',
						'Edición completa sin conexión; sincroniza al volver',
						'Edición completa sin conexión; sincroniza al volver',
					],
				},
				{
					label: 'Licencia',
					values: [
						'MIT',
						'Cliente MIT y servicio alojado',
						'MIT (autoalojado en tu infraestructura)',
					],
				},
			],
		},
	};
	const privacyComparison = $derived(privacyComparisonByLocale[locale]);
</script>

<SeoHead
	title={pageData.title}
	description={pageData.description}
	{canonical}
	{locale}
	{schemas}
/>

<main id="main">
	<section
		class="surface-lavender-top -mt-[73px] w-full px-5 pt-32 pb-20 md:px-10 md:pt-40 md:pb-24"
		aria-labelledby="solution-hero-heading"
	>
		<div class="mx-auto max-w-[980px] text-center">
			<div class="mb-8 flex justify-center">
				<a
					class="inline-flex items-center gap-1.5 text-sm font-semibold text-muted-foreground no-underline hover:text-foreground"
					href={links.solutions}
				>
					<ArrowLeftIcon class="size-3.5" />
					<span>{ui.back} · {pageData.category}</span>
				</a>
			</div>

			<h1
				id="solution-hero-heading"
				class="mx-auto mb-5 max-w-[820px] text-[clamp(42px,5.6vw,72px)] leading-[1.05] font-[560] tracking-[-0.05em] text-balance"
			>
				{pageData.heading[0]}
				<em class="brand-gradient-text">{pageData.heading[1]}</em>
			</h1>
			<p
				class="mx-auto max-w-[620px] text-lg leading-relaxed text-muted-foreground text-pretty"
			>
				{pageData.intro}
			</p>
			<div class="mt-8 flex flex-wrap justify-center gap-3">
				<Button
					size="lg"
					href={links.download}
					class="h-12 rounded-full px-6 text-base font-bold"
				>
					{ui.primaryCta}
				</Button>
				<Button
					variant="outline"
					size="lg"
					href={links.product}
					class="h-12 rounded-full px-6 text-base font-bold"
				>
					{ui.secondaryCta}
				</Button>
			</div>
		</div>
	</section>

	<section
		class="mx-auto max-w-[1040px] px-6 py-24 md:py-28"
		aria-labelledby="workflows-heading"
	>
		<div class="grid gap-12 lg:grid-cols-[0.84fr_1.16fr] lg:items-start">
			<div class="flex flex-col items-start gap-4 lg:sticky lg:top-24">
				<p class="m-0 text-sm font-semibold text-brand">{pageData.name}</p>
				<h2
					id="workflows-heading"
					class="m-0 text-[clamp(32px,4vw,46px)] leading-[1.08] font-[550] tracking-[-0.045em] text-balance"
				>
					<span class="text-foreground">{pageData.workflowsHeading[0]}</span>
					{' '}
					<span class="font-medium text-muted-foreground"
						>{pageData.workflowsHeading[1]}</span
					>
				</h2>
				<p class="m-0 text-base leading-relaxed text-muted-foreground">
					{pageData.workflowsIntro}
				</p>

				<Card.Root size="sm" class="w-full rounded-2xl">
					<Card.Content class="flex flex-col gap-3">
						<p class="m-0 text-xs font-semibold text-foreground">
							{pageData.setupNote}
						</p>
						<div class="flex flex-wrap gap-1.5">
							{#each pageData.plugins as plugin (plugin)}
								<Badge variant="outline" class="font-mono text-[11px]">
									{plugin}
								</Badge>
							{/each}
						</div>
						<Separator />
						<div>
							<p class="m-0 text-xs font-semibold text-muted-foreground">
								{ui.syncLabel}
							</p>
							<p class="m-0 mt-1 text-xs font-medium text-foreground">
								{pageData.syncSummary}
							</p>
						</div>
					</Card.Content>
				</Card.Root>

				<Button
					size="lg"
					href={links.pricing}
					class="mt-1 h-11 rounded-full px-6 font-bold"
				>
					{ui.pricingCta}
				</Button>
			</div>

			<div class="flex flex-col gap-5">
				<div
					class="flex justify-center overflow-hidden rounded-3xl bg-card p-3"
				>
					{#if pageData.visual.kind === 'screen'}
						<img
							class="block h-auto w-full rounded-xl"
							src={asset(`/screens/${pageData.visual.file}.webp`)}
							alt={pageData.visual.alt}
							width="2400"
							height="1560"
							loading="lazy"
							decoding="async"
						/>
					{:else}
						<div class="flex w-full justify-center py-4">
							<AppPart name={pageData.visual.name} theme="light" fluid />
						</div>
					{/if}
				</div>

				<div class="grid gap-4 sm:grid-cols-2">
					{#each pageData.workflows as item (item.title)}
						<Card.Root class="rounded-3xl">
							<Card.Header class="gap-1.5">
								<Card.Title class="text-base leading-snug font-semibold">
									{item.title}
								</Card.Title>
								<Card.Description class="text-sm leading-relaxed">
									{item.body}
								</Card.Description>
							</Card.Header>
						</Card.Root>
					{/each}
				</div>
			</div>
		</div>
	</section>

	<section
		class="surface-lavender-soft w-full px-5 py-20 md:px-10 md:py-28"
		aria-labelledby="steps-heading"
	>
		<div class="mx-auto max-w-[1040px]">
			<div class="mb-10 max-w-[680px]">
				<h2
					id="steps-heading"
					class="m-0 text-[clamp(32px,4vw,46px)] leading-[1.08] font-[550] tracking-[-0.045em] text-balance"
				>
					<span class="text-foreground">{pageData.stepsHeading[0]}</span>{' '}
					<span class="font-medium text-muted-foreground"
						>{pageData.stepsHeading[1]}</span
					>
				</h2>
			</div>

			<div class="grid gap-5 md:grid-cols-3">
				{#each pageData.steps as step (step.title)}
					<Card.Root
						class="rounded-3xl bg-background shadow-[0_1px_6px_rgba(15,15,16,0.04)]"
					>
						<Card.Header class="gap-2">
							<Card.Title class="text-lg font-semibold">{step.title}</Card.Title
							>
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
		class="mx-auto max-w-[1040px] px-6 py-24 md:py-28"
		aria-labelledby="guarantees-heading"
	>
		<div class="mb-10">
			<h2
				id="guarantees-heading"
				class="m-0 text-[clamp(28px,3.4vw,40px)] leading-[1.1] font-[550] tracking-[-0.04em]"
			>
				{ui.guaranteeHeading}
			</h2>
		</div>

		<div class="grid gap-5 md:grid-cols-2">
			{#each pageData.guarantees as item (item.title)}
				<Card.Root class="rounded-3xl">
					<Card.Header class="gap-2">
						<strong
							class="text-[clamp(40px,4.8vw,56px)] leading-none font-[550] tracking-[-0.05em] text-brand"
						>
							{item.value}
						</strong>
						<Card.Title class="text-lg font-semibold">{item.title}</Card.Title>
						<Card.Description class="text-sm leading-relaxed">
							{item.body}
						</Card.Description>
					</Card.Header>
				</Card.Root>
			{/each}
		</div>
	</section>

	{#if pageData.slug === 'privacy'}
		<section
			class="mx-auto max-w-[1040px] px-6 py-16 md:py-24"
			aria-labelledby="storage-compare-heading"
		>
			<div class="mb-10 max-w-[720px]">
				<h2
					id="storage-compare-heading"
					class="m-0 text-[clamp(28px,3.6vw,42px)] leading-[1.1] font-[550] tracking-[-0.045em] text-balance"
				>
					<span class="text-foreground">{privacyComparison.heading[0]}</span>
					{' '}
					<span class="font-medium text-muted-foreground"
						>{privacyComparison.heading[1]}</span
					>
				</h2>
			</div>

			<Card.Root class="gap-0 rounded-3xl bg-background py-0">
				<Card.Content class="p-0">
					<Table.Root>
						<Table.Header>
							<Table.Row>
								{#each privacyComparison.columns as col (col)}
									<Table.Head class="font-semibold text-foreground">
										{col}
									</Table.Head>
								{/each}
							</Table.Row>
						</Table.Header>
						<Table.Body>
							{#each privacyComparison.rows as row (row.label)}
								<Table.Row>
									<Table.Cell
										class="font-medium whitespace-normal text-foreground"
									>
										{row.label}
									</Table.Cell>
									{#each row.values as val, idx (idx)}
										<Table.Cell class="whitespace-normal text-muted-foreground">
											{val}
										</Table.Cell>
									{/each}
								</Table.Row>
							{/each}
						</Table.Body>
					</Table.Root>
				</Card.Content>
			</Card.Root>
		</section>
	{/if}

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
					{ui.faqHeading}
				</h2>
			</div>

			<Accordion.Root type="single" value="sdetailfaq-0" class="w-full">
				{#each pageData.faqs as faq, index (faq.question)}
					<Accordion.Item value={`sdetailfaq-${index}`}>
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
		class="mx-auto max-w-[1040px] px-6 py-20 md:py-24"
		aria-labelledby="related-heading"
	>
		<div class="mb-8">
			<h2
				id="related-heading"
				class="m-0 text-[clamp(26px,3.2vw,36px)] leading-[1.1] font-[550] tracking-[-0.04em]"
			>
				{ui.relatedHeading}
			</h2>
		</div>

		<div class="grid gap-5 md:grid-cols-3">
			{#each relatedPages as item (item.slug)}
				<Card.Root class="flex flex-col rounded-3xl">
					<Card.Header class="gap-1.5">
						<p class="m-0 text-xs font-semibold text-brand">{item.category}</p>
						<Card.Title class="text-lg font-semibold">{item.name}</Card.Title>
						<Card.Description class="text-sm leading-relaxed">
							{item.shortSummary}
						</Card.Description>
					</Card.Header>
					<Card.Footer class="mt-auto">
						<Button
							variant="link"
							href={detailHref(item.slug)}
							class="h-auto p-0 font-semibold text-brand"
						>
							<span>{item.name}</span>
							<ArrowUpRightIcon data-icon="inline-end" />
						</Button>
					</Card.Footer>
				</Card.Root>
			{/each}
		</div>
	</section>

	<section
		class="surface-lavender-end w-full px-6 py-20 text-center md:px-10 md:py-24"
		aria-labelledby="detail-cta-heading"
	>
		<div class="mx-auto max-w-[680px]">
			<h2
				id="detail-cta-heading"
				class="mb-4 text-[clamp(34px,4.4vw,52px)] leading-[1.06] font-[550] tracking-[-0.045em] text-balance"
			>
				{ui.ctaHeading[0]}
				{ui.ctaHeading[1]}
			</h2>
			<p
				class="mx-auto mb-7 max-w-[520px] text-base leading-relaxed text-muted-foreground"
			>
				{ui.ctaBody}
			</p>
			<div class="flex flex-wrap justify-center gap-3">
				<Button
					size="lg"
					href={links.download}
					class="h-11 rounded-full px-6 font-bold"
				>
					{ui.primaryCta}
				</Button>
				<Button
					variant="outline"
					size="lg"
					href={links.product}
					class="h-11 rounded-full px-6 font-bold"
				>
					{ui.secondaryCta}
				</Button>
				<Button
					variant="ghost"
					size="lg"
					href={links.pricing}
					class="h-11 rounded-full px-6 font-bold"
				>
					{ui.pricingCta}
				</Button>
			</div>
		</div>
	</section>
</main>
