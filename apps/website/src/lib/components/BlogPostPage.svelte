<script lang="ts">
	import { asset } from '$app/paths';
	import * as Accordion from '$lib/components/ui/accordion';
	import { Button } from '$lib/components/ui/button';
	import * as Card from '$lib/components/ui/card';
	import * as Table from '$lib/components/ui/table';
	import SeoHead from '$lib/components/SeoHead.svelte';
	import type { BlogPost } from '$lib/blog-posts';
	import type { Locale } from '$lib/i18n';
	import {
		blogPostingSchema,
		breadcrumbSchema,
		faqPageSchema,
		organizationSchema,
	} from '$lib/seo';
	import { siteConfig } from '$lib/site-config';

	import ArrowLeftIcon from '$lib/components/icons/arrow-left.svelte';
	import ArrowUpRightIcon from '$lib/components/icons/arrow-up-right.svelte';
	import CheckIcon from '$lib/components/icons/check.svelte';

	let {
		locale,
		post,
		canonical,
		links,
	}: {
		locale: Locale;
		post: BlogPost;
		canonical: string;
		links: Record<'blog' | 'download' | 'pricing' | 'product', string>;
	} = $props();

	const uiByLocale: Record<
		Locale,
		{
			blogLabel: string;
			backToBlog: string;
			takeawaysHeading: string;
			relatedHeading: string;
			faqHeading: string;
			ctaHeading: [string, string];
			ctaBody: string;
			ctaDownload: string;
			ctaPricing: string;
			ctaProduct: string;
		}
	> = {
		en: {
			blogLabel: 'Blog',
			backToBlog: 'All articles',
			takeawaysHeading: 'Key takeaways',
			relatedHeading: 'Related resources',
			faqHeading: 'Frequently asked questions',
			ctaHeading: ['Try Noura on', 'your own Markdown folder.'],
			ctaBody:
				'Download the free MIT desktop app for macOS, Windows, or Linux. Open any folder of plain Markdown files with no account required.',
			ctaDownload: 'Download Noura',
			ctaPricing: 'See sync plans',
			ctaProduct: 'Explore features',
		},
		fr: {
			blogLabel: 'Blogue',
			backToBlog: 'Retour au blogue',
			takeawaysHeading: 'Points essentiels à retenir',
			relatedHeading: 'Ressources liées',
			faqHeading: 'Questions fréquentes',
			ctaHeading: ['Essayez Noura avec', 'vos propres fichiers.'],
			ctaBody:
				'Téléchargez l’application gratuite sous licence MIT sur macOS, Windows ou Linux. Ouvrez n’importe quel dossier Markdown sans compte.',
			ctaDownload: 'Télécharger Noura',
			ctaPricing: 'Voir les tarifs',
			ctaProduct: 'Explorer les fonctionnalités',
		},
		es: {
			blogLabel: 'Blog',
			backToBlog: 'Todos los artículos',
			takeawaysHeading: 'Puntos clave',
			relatedHeading: 'Recursos relacionados',
			faqHeading: 'Preguntas frecuentes',
			ctaHeading: ['Prueba Noura con', 'tu propia carpeta Markdown.'],
			ctaBody:
				'Descarga la aplicación de escritorio gratuita bajo licencia MIT para macOS, Windows o Linux. Abre cualquier carpeta de archivos Markdown sin crear una cuenta.',
			ctaDownload: 'Descargar Noura',
			ctaPricing: 'Ver planes de sincronización',
			ctaProduct: 'Explorar funciones',
		},
	};
	const homeUrlByLocale: Record<Locale, string> = {
		en: siteConfig.marketingUrl,
		fr: `${siteConfig.marketingUrl}fr/`,
		es: `${siteConfig.marketingUrl}es/`,
	};
	const blogIndexUrlByLocale: Record<Locale, string> = {
		en: `${siteConfig.marketingUrl}blog/`,
		fr: `${siteConfig.marketingUrl}fr/blog/`,
		es: `${siteConfig.marketingUrl}es/blog/`,
	};

	const ui = $derived(uiByLocale[locale]);
	const homeUrl = $derived(homeUrlByLocale[locale]);
	const blogIndexUrl = $derived(blogIndexUrlByLocale[locale]);
	const ogImage = $derived(
		`${siteConfig.marketingUrl}${post.heroVisual.src.replace(/^\//, '')}`,
	);

	const schemas = $derived([
		organizationSchema(),
		breadcrumbSchema([
			{ name: 'Noura', url: homeUrl },
			{ name: ui.blogLabel, url: blogIndexUrl },
			{ name: post.title, url: canonical },
		]),
		blogPostingSchema({
			headline: post.title,
			description: post.description,
			url: canonical,
			datePublished: post.publishedAt,
			dateModified: post.updatedAt,
			locale,
			image: ogImage,
		}),
		faqPageSchema(post.faqs),
	]);
</script>

<SeoHead
	title={post.metaTitle}
	description={post.description}
	{canonical}
	{locale}
	ogType="article"
	{ogImage}
	ogImageAlt={post.heroVisual.alt}
	{schemas}
/>

<main id="main">
	<article aria-labelledby="article-title">
		<header
			class="surface-lavender-top -mt-[73px] w-full px-5 pt-32 pb-16 md:px-10 md:pt-40 md:pb-20"
		>
			<div class="mx-auto max-w-[780px]">
				<div
					class="mb-4 flex flex-wrap items-center gap-2.5 text-sm text-muted-foreground"
				>
					<time datetime={post.publishedAt}>{post.publishedLabel}</time>
					<span aria-hidden="true">·</span>
					<span>{post.readingTime}</span>
				</div>

				<h1
					id="article-title"
					class="m-0 mb-6 text-[clamp(34px,4.5vw,56px)] leading-[1.06] font-[560] tracking-[-0.045em] text-balance text-foreground"
				>
					{post.title}
				</h1>

				<p class="m-0 text-lg leading-[1.65] text-muted-foreground text-pretty">
					{post.lead}
				</p>
			</div>

			<figure
				class="mx-auto mt-12 max-w-[960px] overflow-hidden rounded-3xl border border-border bg-background/90 shadow-[0_20px_60px_rgba(22,22,26,0.08)] dark:bg-card dark:shadow-[0_20px_60px_rgba(0,0,0,0.4)]"
			>
				<img
					class="block h-auto w-full"
					src={asset(post.heroVisual.src)}
					alt={post.heroVisual.alt}
					width={post.heroVisual.width}
					height={post.heroVisual.height}
					decoding="async"
					loading="eager"
					fetchpriority="high"
				/>
				<figcaption
					class="border-t border-border px-6 py-3.5 text-center text-xs leading-relaxed text-muted-foreground"
				>
					{post.heroVisual.caption}
				</figcaption>
			</figure>
		</header>

		<div class="mx-auto max-w-[960px] px-6 py-16 md:py-20">
			<div class="flex flex-col gap-16">
				{#each post.sections as section (section.id)}
					<section aria-labelledby={section.id} class="flex flex-col gap-6">
						<div class="mx-auto w-full max-w-[740px]">
							<h2
								id={section.id}
								class="m-0 mb-5 text-[clamp(26px,3.2vw,34px)] leading-[1.15] font-[550] tracking-[-0.035em] text-foreground"
							>
								{section.heading}
							</h2>
							<div class="flex flex-col gap-5">
								{#each section.paragraphs as paragraph (paragraph)}
									<p
										class="m-0 text-base leading-[1.75] text-muted-foreground md:text-[17px]"
									>
										{paragraph}
									</p>
								{/each}
							</div>

							{#if section.bullets}
								<ul class="m-0 mt-5 flex list-none flex-col gap-3 p-0">
									{#each section.bullets as item (item)}
										<li
											class="flex items-start gap-2.5 text-base leading-[1.65] text-muted-foreground"
										>
											<CheckIcon class="mt-1 size-4 shrink-0 text-brand" />
											<span>{item}</span>
										</li>
									{/each}
								</ul>
							{/if}
						</div>

						{#if section.diagram}
							<figure
								class="mx-auto mt-2 w-full max-w-[920px] overflow-hidden rounded-3xl border border-border bg-background shadow-[0_14px_40px_rgba(22,22,26,0.06)] dark:bg-card"
							>
								<img
									class="block h-auto w-full"
									src={asset(section.diagram.src)}
									alt={section.diagram.alt}
									width={section.diagram.width}
									height={section.diagram.height}
									decoding="async"
									loading="lazy"
								/>
								<figcaption
									class="border-t border-border px-6 py-3 text-center text-xs leading-relaxed text-muted-foreground"
								>
									{section.diagram.caption}
								</figcaption>
							</figure>
						{/if}

						{#if section.figure}
							{@const isAppScreen = section.figure.src.startsWith('/screens/')}
							<figure
								class="mx-auto mt-2 w-full max-w-[920px] overflow-hidden rounded-3xl border border-border bg-card p-2.5 shadow-[0_12px_36px_rgba(22,22,26,0.06)]"
							>
								{#if isAppScreen}
									<div
										class="app-screen-stage overflow-hidden rounded-2xl px-5 pt-5 pb-0 sm:px-8 sm:pt-8"
									>
										<img
											class="block h-auto w-full rounded-t-xl bg-background shadow-[0_14px_40px_rgba(33,29,29,0.12),0_2px_8px_rgba(33,29,29,0.06)] ring-1 ring-black/5 dark:shadow-[0_16px_44px_rgba(0,0,0,0.45)] dark:ring-white/10"
											src={asset(section.figure.src)}
											alt={section.figure.alt}
											width={section.figure.width}
											height={section.figure.height}
											decoding="async"
											loading="lazy"
										/>
									</div>
								{:else}
									<img
										class="block h-auto w-full rounded-2xl"
										src={asset(section.figure.src)}
										alt={section.figure.alt}
										width={section.figure.width}
										height={section.figure.height}
										decoding="async"
										loading="lazy"
									/>
								{/if}
								<figcaption
									class="px-4 pt-3 pb-1 text-center text-xs leading-relaxed text-muted-foreground"
								>
									{section.figure.caption}
								</figcaption>
							</figure>
						{/if}

						{#if section.table}
							<div
								class="mx-auto mt-2 w-full max-w-[920px] overflow-x-auto rounded-3xl border border-border bg-background"
							>
								<Table.Root
									class="w-full min-w-[620px] text-sm md:min-w-0 md:table-fixed"
								>
									<Table.Header>
										<Table.Row>
											{#each section.table.headers as header, index (header)}
												<Table.Head
													class={`px-5 py-3.5 text-xs font-semibold whitespace-normal text-foreground ${
														index === 0 ? 'md:w-[26%]' : 'md:w-[37%]'
													}`}
												>
													{header}
												</Table.Head>
											{/each}
										</Table.Row>
									</Table.Header>
									<Table.Body>
										{#each section.table.rows as row (row[0])}
											<Table.Row>
												<Table.Cell
													class="px-5 py-3.5 align-top font-semibold whitespace-normal text-foreground"
												>
													{row[0]}
												</Table.Cell>
												<Table.Cell
													class="px-5 py-3.5 align-top leading-relaxed whitespace-normal text-foreground"
												>
													{row[1]}
												</Table.Cell>
												<Table.Cell
													class="px-5 py-3.5 align-top leading-relaxed whitespace-normal text-muted-foreground"
												>
													{row[2]}
												</Table.Cell>
											</Table.Row>
										{/each}
									</Table.Body>
								</Table.Root>
							</div>
						{/if}
					</section>
				{/each}
			</div>

			{#if post.takeaways && post.takeaways.length > 0}
				<div class="mx-auto mt-16 max-w-[740px]">
					<Card.Root class="rounded-3xl border-brand/25 bg-card">
						<Card.Header class="pb-3">
							<Card.Title class="text-lg font-semibold text-foreground">
								{ui.takeawaysHeading}
							</Card.Title>
						</Card.Header>
						<Card.Content class="flex flex-col gap-5">
							<ul class="m-0 flex list-none flex-col gap-3 p-0">
								{#each post.takeaways as item (item)}
									<li
										class="flex items-start gap-2.5 text-sm leading-relaxed text-foreground md:text-base"
									>
										<CheckIcon class="mt-1 size-4 shrink-0 text-brand" />
										<span>{item}</span>
									</li>
								{/each}
							</ul>

							{#if post.relatedLinks && post.relatedLinks.length > 0}
								<div class="border-t border-border pt-4">
									<p
										class="m-0 mb-2.5 text-xs font-semibold text-muted-foreground"
									>
										{ui.relatedHeading}
									</p>
									<div class="flex flex-wrap gap-2">
										{#each post.relatedLinks as related (related.href)}
											<Button
												variant="outline"
												size="sm"
												href={asset(related.href)}
												class="rounded-full text-xs font-semibold"
											>
												<span>{related.label}</span>
												<ArrowUpRightIcon data-icon="inline-end" />
											</Button>
										{/each}
									</div>
								</div>
							{/if}
						</Card.Content>
					</Card.Root>
				</div>
			{/if}

			<section
				class="mx-auto mt-16 max-w-[740px] border-t border-border pt-14"
				aria-labelledby="blog-faq-heading"
			>
				<h2
					id="blog-faq-heading"
					class="m-0 mb-6 text-[clamp(26px,3.2vw,34px)] leading-[1.15] font-[550] tracking-[-0.035em] text-foreground"
				>
					{ui.faqHeading}
				</h2>

				<Accordion.Root type="single" value="blogfaq-0" class="w-full">
					{#each post.faqs as faq, index (faq.question)}
						<Accordion.Item value={`blogfaq-${index}`}>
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

				<div class="mt-10">
					<a
						href={links.blog}
						class="inline-flex items-center gap-1.5 text-sm font-semibold text-brand no-underline hover:underline"
					>
						<ArrowLeftIcon class="size-4" />
						<span>{ui.backToBlog}</span>
					</a>
				</div>
			</section>
		</div>
	</article>

	<section
		class="surface-lavender-end w-full px-6 py-20 text-center md:px-10 md:py-24"
		aria-labelledby="article-cta-heading"
	>
		<div class="mx-auto max-w-[680px]">
			<h2
				id="article-cta-heading"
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
					{ui.ctaDownload}
				</Button>
				<Button
					variant="outline"
					size="lg"
					href={links.product}
					class="h-11 rounded-full px-6 font-bold"
				>
					{ui.ctaProduct}
				</Button>
				<Button
					variant="ghost"
					size="lg"
					href={links.pricing}
					class="h-11 rounded-full px-6 font-bold"
				>
					{ui.ctaPricing}
				</Button>
			</div>
		</div>
	</section>
</main>

<style>
	.app-screen-stage {
		background:
			radial-gradient(
				ellipse 70% 70% at 6% 4%,
				rgba(255, 255, 255, 0.42) 0%,
				rgba(255, 255, 255, 0) 56%
			),
			radial-gradient(
				ellipse 68% 72% at 96% 96%,
				rgba(151, 142, 255, 0.34) 0%,
				rgba(151, 142, 255, 0) 60%
			),
			radial-gradient(
				ellipse 56% 48% at 94% 6%,
				rgba(197, 196, 255, 0.42) 0%,
				rgba(197, 196, 255, 0) 64%
			),
			linear-gradient(135deg, #f4f2ff 0%, #e5e5ff 52%, #c5c4ff 100%);
	}
	:global(.dark) .app-screen-stage {
		background:
			radial-gradient(
				ellipse 72% 72% at 8% 4%,
				rgba(147, 145, 254, 0.24) 0%,
				rgba(147, 145, 254, 0) 56%
			),
			radial-gradient(
				ellipse 68% 72% at 96% 96%,
				rgba(102, 99, 216, 0.36) 0%,
				rgba(102, 99, 216, 0) 60%
			),
			linear-gradient(135deg, #1b1b20 0%, #1e1e24 46%, #2c2a3a 100%);
	}
</style>
