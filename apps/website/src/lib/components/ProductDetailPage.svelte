<script lang="ts">
	import { asset } from '$app/paths';
	import { onDestroy } from 'svelte';
	import * as Accordion from '$lib/components/ui/accordion';
	import { Button } from '$lib/components/ui/button';
	import * as Card from '$lib/components/ui/card';
	import AppPart from '$lib/components/AppPart.svelte';
	import SeoHead from '$lib/components/SeoHead.svelte';
	import { localePrefix, type Locale } from '$lib/i18n';
	import { productPages, type ProductDetailData } from '$lib/product-pages';
	import { breadcrumbSchema, faqPageSchema } from '$lib/seo';
	import { siteConfig } from '$lib/site-config';

	import ArrowLeftIcon from '$lib/components/icons/arrow-left.svelte';
	import ArrowUpRightIcon from '$lib/components/icons/arrow-up-right.svelte';
	import CheckIcon from '$lib/components/icons/check.svelte';
	import CopyIcon from '$lib/components/icons/copy.svelte';

	let {
		locale,
		pageData,
		canonical,
		links,
	}: {
		locale: Locale;
		pageData: ProductDetailData;
		canonical: string;
		links: Record<'download' | 'pricing' | 'product' | 'solutions', string>;
	} = $props();

	const uiByLocale: Record<
		Locale,
		{
			back: string;
			primaryCta: string;
			secondaryCta: string;
			howKicker: string;
			proofKicker: string;
			faqKicker: string;
			faqHeading: string;
			relatedKicker: string;
			relatedHeading: string;
			ctaHeading: [string, string];
			ctaBody: string;
			ctaSolutions: string;
			copy: string;
			copied: string;
		}
	> = {
		en: {
			back: 'Product',
			primaryCta: 'Download Noura',
			secondaryCta: 'See sync plans',
			howKicker: 'How it works',
			proofKicker: 'Local-first design',
			faqKicker: 'Questions',
			faqHeading: 'Details before you install.',
			relatedKicker: 'Keep exploring',
			relatedHeading: 'More tools in the same workspace.',
			ctaHeading: ['Start with a folder.', 'Add modules as you grow.'],
			ctaBody:
				'Download Noura free for macOS, Windows, or Linux. Local workspaces need no account.',
			ctaSolutions: 'Explore solutions',
			copy: 'Copy',
			copied: 'Copied',
		},
		fr: {
			back: 'Produit',
			primaryCta: 'Télécharger Noura',
			secondaryCta: 'Voir les tarifs',
			howKicker: 'Fonctionnement',
			proofKicker: 'Architecture locale',
			faqKicker: 'Questions',
			faqHeading: 'Détails avant d’installer.',
			relatedKicker: 'À découvrir aussi',
			relatedHeading: 'Autres outils du même espace.',
			ctaHeading: ['Commencez avec un dossier.', 'Ajoutez au besoin.'],
			ctaBody:
				'Téléchargez Noura gratuitement sur macOS, Windows ou Linux. Aucun compte requis en local.',
			ctaSolutions: 'Voir les solutions',
			copy: 'Copier',
			copied: 'Copié',
		},
		es: {
			back: 'Producto',
			primaryCta: 'Descargar Noura',
			secondaryCta: 'Ver planes de sincronización',
			howKicker: 'Cómo funciona',
			proofKicker: 'Diseño local primero',
			faqKicker: 'Preguntas',
			faqHeading: 'Detalles antes de instalar.',
			relatedKicker: 'Sigue explorando',
			relatedHeading: 'Más herramientas en el mismo espacio.',
			ctaHeading: ['Empieza con una carpeta.', 'Añade módulos según creces.'],
			ctaBody:
				'Descarga Noura gratis para macOS, Windows o Linux. Los espacios locales no requieren cuenta.',
			ctaSolutions: 'Explorar soluciones',
			copy: 'Copiar',
			copied: 'Copiado',
		},
	};
	const homeUrlByLocale: Record<Locale, string> = {
		en: siteConfig.marketingUrl,
		fr: `${siteConfig.marketingUrl}fr/`,
		es: `${siteConfig.marketingUrl}es/`,
	};
	const productIndexUrlByLocale: Record<Locale, string> = {
		en: `${siteConfig.marketingUrl}product/`,
		fr: `${siteConfig.marketingUrl}fr/product/`,
		es: `${siteConfig.marketingUrl}es/product/`,
	};

	const ui = $derived(uiByLocale[locale]);
	const homeUrl = $derived(homeUrlByLocale[locale]);
	const productIndexUrl = $derived(productIndexUrlByLocale[locale]);
	const schemas = $derived([
		faqPageSchema(pageData.faqs),
		breadcrumbSchema([
			{ name: 'Noura', url: homeUrl },
			{ name: ui.back, url: productIndexUrl },
			{ name: pageData.name, url: canonical },
		]),
	]);
	const relatedPages = $derived(
		pageData.related.map((slug) => productPages[slug][locale]),
	);
	const detailHref = (slug: string) =>
		`${localePrefix[locale]}/product/${slug}/`;

	let copied = $state(false);
	let copyTimer: ReturnType<typeof setTimeout> | undefined;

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

	onDestroy(() => clearTimeout(copyTimer));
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
		class="surface-lavender w-full px-5 pt-16 pb-16 md:px-10 md:pt-20 md:pb-20"
		aria-labelledby="detail-hero-heading"
	>
		<div class="mx-auto max-w-[1040px]">
			<div class="mb-8 flex justify-center">
				<a
					class="inline-flex items-center gap-1.5 text-sm font-semibold text-muted-foreground no-underline hover:text-foreground"
					href={links.product}
				>
					<ArrowLeftIcon class="size-3.5" />
					<span>{ui.back} · {pageData.category}</span>
				</a>
			</div>

			<div class="mx-auto max-w-[820px] text-center">
				<h1
					id="detail-hero-heading"
					class="mx-auto mb-5 text-[clamp(42px,5.6vw,72px)] leading-[1.12] font-[560] tracking-[-0.05em] text-balance"
				>
					{pageData.heading[0]}
					<em class="brand-gradient-text">{pageData.heading[1]}</em>
				</h1>
				<p
					class="mx-auto max-w-[600px] text-lg leading-relaxed text-muted-foreground text-pretty"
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
						href={links.pricing}
						class="h-12 rounded-full px-6 text-base font-bold"
					>
						{ui.secondaryCta}
					</Button>
				</div>
			</div>

			<div
				class="mx-auto mt-12 flex max-w-[960px] justify-center overflow-hidden rounded-3xl bg-background/85 p-2.5 shadow-[0_20px_60px_rgba(22,22,26,0.08)]"
			>
				{#if pageData.visual.kind === 'screen'}
					<img
						class="block h-auto w-full rounded-xl"
						src={asset(`/screens/${pageData.visual.file}.webp`)}
						alt={pageData.visual.alt}
						width="2400"
						height="1560"
						decoding="async"
						loading="eager"
						fetchpriority="high"
					/>
				{:else}
					<div class="flex w-full justify-center py-4">
						<AppPart name={pageData.visual.name} theme="light" fluid />
					</div>
				{/if}
			</div>
		</div>
	</section>

	<section class="mx-auto max-w-[1040px] px-6 py-24 md:py-28">
		<div class="grid gap-5 md:grid-cols-3">
			{#each pageData.pillars as pillar (pillar.title)}
				<Card.Root class="rounded-3xl">
					<Card.Header class="gap-2">
						<Card.Title class="text-lg font-semibold">{pillar.title}</Card.Title
						>
						<Card.Description class="text-sm leading-relaxed">
							{pillar.body}
						</Card.Description>
					</Card.Header>
				</Card.Root>
			{/each}
		</div>
	</section>

	<section
		class="mx-auto max-w-[1040px] px-6 py-24 md:py-28"
		aria-labelledby="how-heading"
	>
		<div class="grid gap-12 lg:grid-cols-[0.85fr_1.15fr] lg:items-start">
			<div class="flex flex-col items-start gap-4 lg:sticky lg:top-24">
				<h2
					id="how-heading"
					class="m-0 text-[clamp(32px,4vw,46px)] leading-[1.08] font-[550] tracking-[-0.045em] text-balance"
				>
					<span class="text-foreground">{pageData.howHeading[0]}</span>
					{' '}
					<span class="font-medium text-muted-foreground"
						>{pageData.howHeading[1]}</span
					>
				</h2>
				<p class="m-0 text-base leading-relaxed text-muted-foreground">
					{pageData.howIntro}
				</p>
			</div>

			<div class="flex min-w-0 flex-col gap-4">
				{#each pageData.steps as step (step.title)}
					<Card.Root class="rounded-3xl">
						<Card.Content class="flex flex-col gap-1">
							<h3 class="m-0 text-base font-semibold text-foreground">
								{step.title}
							</h3>
							<p class="m-0 text-sm leading-relaxed text-muted-foreground">
								{step.body}
							</p>
						</Card.Content>
					</Card.Root>
				{/each}

				{#if pageData.code}
					<div class="mt-2 min-w-0">
						<Card.Root class="min-w-0 rounded-3xl">
							<Card.Header
								class="flex flex-row items-center justify-between gap-2"
							>
								<Card.Title class="text-xs font-semibold">
									{pageData.codeTitle}
								</Card.Title>
								<Button
									variant="secondary"
									size="xs"
									class="rounded-full"
									onclick={() => copyCode(pageData.code ?? '')}
								>
									<CopyIcon data-icon="inline-start" />
									<span>{copied ? ui.copied : ui.copy}</span>
								</Button>
							</Card.Header>
							<Card.Content class="min-w-0">
								<pre
									class="m-0 overflow-x-auto rounded-2xl bg-card p-4 font-mono text-xs leading-relaxed text-foreground"><code
										>{pageData.code}</code
									></pre>
							</Card.Content>
						</Card.Root>
					</div>
				{/if}
			</div>
		</div>
	</section>

	<section
		class="surface-lavender-soft w-full px-5 py-20 md:px-10 md:py-28"
		aria-labelledby="proof-heading"
	>
		<div class="mx-auto max-w-[1040px]">
			<div class="grid gap-10 lg:grid-cols-[1fr_1fr] lg:items-center">
				<div class="flex flex-col gap-4">
					<h2
						id="proof-heading"
						class="m-0 text-[clamp(32px,4vw,46px)] leading-[1.08] font-[550] tracking-[-0.045em] text-balance"
					>
						<span class="text-foreground">{pageData.darkHeading[0]}</span>{' '}
						<span class="font-medium text-muted-foreground"
							>{pageData.darkHeading[1]}</span
						>
					</h2>
					<p class="m-0 text-base leading-relaxed text-muted-foreground">
						{pageData.darkBody}
					</p>
					<ul class="m-0 flex list-none flex-col gap-3 p-0 pt-2">
						{#each pageData.darkFacts as fact (fact)}
							<li class="flex items-start gap-2.5 text-sm leading-relaxed">
								<CheckIcon class="mt-0.5 size-4 shrink-0 text-brand" />
								<span>{fact}</span>
							</li>
						{/each}
					</ul>
				</div>

				{#if pageData.darkPart}
					<div
						class="flex justify-center rounded-3xl bg-background p-6 shadow-[0_1px_6px_rgba(15,15,16,0.04)]"
					>
						<AppPart name={pageData.darkPart} theme="light" fluid />
					</div>
				{:else}
					<Card.Root
						class="rounded-3xl bg-background shadow-[0_1px_6px_rgba(15,15,16,0.04)]"
					>
						<Card.Header>
							<Card.Title class="text-lg font-semibold">
								{pageData.name}
							</Card.Title>
							<Card.Description class="text-sm leading-relaxed">
								{pageData.shortSummary}
							</Card.Description>
						</Card.Header>
						<Card.Footer>
							<Button
								variant="outline"
								size="lg"
								href={links.pricing}
								class="rounded-full font-bold"
							>
								{ui.secondaryCta}
							</Button>
						</Card.Footer>
					</Card.Root>
				{/if}
			</div>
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
					{ui.faqHeading}
				</h2>
			</div>

			<Accordion.Root type="single" value="pdetailfaq-0" class="w-full">
				{#each pageData.faqs as faq, index (faq.question)}
					<Accordion.Item value={`pdetailfaq-${index}`}>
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
					href={links.solutions}
					class="h-11 rounded-full px-6 font-bold"
				>
					{ui.ctaSolutions}
				</Button>
				<Button
					variant="ghost"
					size="lg"
					href={links.pricing}
					class="h-11 rounded-full px-6 font-bold"
				>
					{ui.secondaryCta}
				</Button>
			</div>
		</div>
	</section>
</main>
