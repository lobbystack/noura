<script lang="ts">
	import { asset } from '$app/paths';
	import { Button } from '$lib/components/ui/button';
	import * as Card from '$lib/components/ui/card';
	import SeoHead from '$lib/components/SeoHead.svelte';
	import { blogIndexCopy, type BlogPost } from '$lib/blog-posts';
	import { langTag, type Locale } from '$lib/i18n';
	import { breadcrumbSchema, organizationSchema, type JsonLd } from '$lib/seo';
	import { siteConfig } from '$lib/site-config';

	import ArrowRightIcon from '$lib/components/icons/arrow-right.svelte';

	let {
		locale,
		canonical,
		posts,
		links,
	}: {
		locale: Locale;
		canonical: string;
		posts: ReadonlyArray<BlogPost>;
		links: {
			download: string;
			pricing: string;
			postHref: (slug: string) => string;
		};
	} = $props();

	const copy = $derived(blogIndexCopy[locale]);
	const homeUrlByLocale: Record<Locale, string> = {
		en: siteConfig.marketingUrl,
		fr: `${siteConfig.marketingUrl}fr/`,
		es: `${siteConfig.marketingUrl}es/`,
	};
	const blogNameByLocale: Record<Locale, string> = {
		en: 'Blog',
		fr: 'Blogue',
		es: 'Blog',
	};
	const homeUrl = $derived(homeUrlByLocale[locale]);
	const blogName = $derived(blogNameByLocale[locale]);

	const collectionSchema = $derived<JsonLd>({
		'@context': 'https://schema.org',
		'@type': 'Blog',
		name: copy.title,
		description: copy.description,
		url: canonical,
		inLanguage: langTag[locale],
		publisher: { '@id': `${siteConfig.marketingUrl}#organization` },
	});

	const schemas = $derived([
		organizationSchema(),
		breadcrumbSchema([
			{ name: 'Noura', url: homeUrl },
			{ name: blogName, url: canonical },
		]),
		collectionSchema,
	]);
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
		class="surface-lavender-top -mt-[73px] w-full px-5 pt-36 pb-20 md:px-10 md:pt-44 md:pb-24"
		aria-labelledby="blog-index-heading"
	>
		<div class="mx-auto max-w-[780px] text-center">
			<h1
				id="blog-index-heading"
				class="mx-auto mb-5 text-[clamp(44px,5.6vw,74px)] leading-[1.12] font-[560] tracking-[-0.05em] text-balance"
			>
				{copy.heading[0]}
				<em class="brand-gradient-text">{copy.heading[1]}</em>
			</h1>
			<p
				class="mx-auto max-w-[600px] text-lg leading-relaxed text-muted-foreground text-pretty"
			>
				{copy.intro}
			</p>
		</div>
	</section>

	<section
		class="mx-auto max-w-[1040px] px-6 py-20 md:py-24"
		aria-label={blogName}
	>
		<div class="grid gap-8 md:grid-cols-2">
			{#each posts as post (post.slug)}
				<a
					href={links.postHref(post.slug)}
					class="group block text-current no-underline"
				>
					<Card.Root
						class="flex h-full flex-col gap-0 overflow-hidden rounded-3xl border border-border bg-background py-0 shadow-none transition-all duration-300 ease-out group-hover:-translate-y-0.5 group-hover:border-foreground/15 group-hover:shadow-[0_14px_34px_rgba(38,34,40,0.08)] dark:bg-card dark:group-hover:shadow-[0_14px_34px_rgba(0,0,0,0.4)]"
					>
						<div
							data-card-media
							class="overflow-hidden border-b border-border bg-muted/40"
						>
							<img
								src={asset(post.heroVisual.src)}
								alt={post.heroVisual.alt}
								width={post.heroVisual.width}
								height={post.heroVisual.height}
								loading="eager"
								decoding="async"
								class="block aspect-[1200/630] w-full object-cover object-top transition-transform duration-300 ease-out group-hover:scale-[1.015]"
							/>
						</div>
						<Card.Header class="gap-3 pt-6 pb-4">
							<div
								class="flex flex-wrap items-center gap-2.5 text-xs text-muted-foreground"
							>
								<time datetime={post.publishedAt}>{post.publishedLabel}</time>
								<span aria-hidden="true">·</span>
								<span>{post.readingTime}</span>
							</div>
							<Card.Title
								class="text-xl leading-snug font-[560] tracking-[-0.03em] text-foreground transition-colors group-hover:text-brand md:text-2xl"
							>
								{post.title}
							</Card.Title>
							<Card.Description class="text-sm leading-relaxed">
								{post.description}
							</Card.Description>
						</Card.Header>
						<Card.Footer class="mt-auto pt-2 pb-6">
							<span
								class="inline-flex items-center gap-1.5 text-sm font-semibold text-brand"
							>
								<span>{copy.readArticle}</span>
								<ArrowRightIcon
									class="size-4 transition-transform duration-200 group-hover:translate-x-0.5"
								/>
							</span>
						</Card.Footer>
					</Card.Root>
				</a>
			{/each}
		</div>
	</section>

	<section
		class="surface-lavender-end w-full px-6 py-20 text-center md:px-10 md:py-24"
		aria-labelledby="blog-cta-heading"
	>
		<div class="mx-auto max-w-[680px]">
			<h2
				id="blog-cta-heading"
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
					href={links.pricing}
					class="h-11 rounded-full px-6 font-bold"
				>
					{copy.ctaPricing}
				</Button>
			</div>
		</div>
	</section>
</main>
