<script lang="ts">
	import { Button } from '$lib/components/ui/button';
	import SeoHead from '$lib/components/SeoHead.svelte';
	import type { AboutCopy } from '$lib/about-copy';
	import type { Locale } from '$lib/i18n';
	import {
		breadcrumbSchema,
		organizationSchema,
		SITE_UPDATED_ISO,
	} from '$lib/seo';
	import { siteConfig } from '$lib/site-config';

	let {
		locale,
		copy,
		canonical,
		links,
	}: {
		locale: Locale;
		copy: AboutCopy;
		canonical: string;
		links: Record<'download' | 'product', string>;
	} = $props();

	const homeUrlByLocale: Record<Locale, string> = {
		en: siteConfig.marketingUrl,
		fr: `${siteConfig.marketingUrl}fr/`,
		es: `${siteConfig.marketingUrl}es/`,
	};
	const breadcrumbLabelByLocale: Record<Locale, string> = {
		en: 'About',
		fr: 'À propos',
		es: 'Acerca de',
	};
	const updatedLabelByLocale: Record<Locale, string> = {
		en: 'Updated December 2026',
		fr: 'Mis à jour en décembre 2026',
		es: 'Actualizado en diciembre de 2026',
	};
	const homeUrl = $derived(homeUrlByLocale[locale]);
	const schemas = $derived([
		organizationSchema(),
		breadcrumbSchema([
			{ name: 'Noura', url: homeUrl },
			{ name: breadcrumbLabelByLocale[locale], url: canonical },
		]),
	]);
	const updatedLabel = $derived(updatedLabelByLocale[locale]);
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
		aria-labelledby="about-hero-heading"
	>
		<div class="mx-auto max-w-[780px] text-center">
			<h1
				id="about-hero-heading"
				class="mx-auto mb-5 text-[clamp(44px,5.6vw,74px)] leading-[1.12] font-[560] tracking-[-0.05em] text-balance"
			>
				{copy.heroHeading[0]}
				<em class="brand-gradient-text">{copy.heroHeading[1]}</em>
			</h1>
			<p
				class="mx-auto max-w-[620px] text-lg leading-relaxed text-muted-foreground text-pretty"
			>
				{copy.heroIntro}
			</p>
		</div>
	</section>

	<section
		class="mx-auto max-w-[1040px] px-6 py-24 md:py-28"
		aria-labelledby="story-heading"
	>
		<div class="grid gap-12 lg:grid-cols-[0.82fr_1.18fr] lg:items-start">
			<div class="lg:sticky lg:top-28">
				<h2
					id="story-heading"
					class="m-0 text-[clamp(32px,4vw,46px)] leading-[1.08] font-[550] tracking-[-0.045em] text-balance"
				>
					<span class="text-foreground">{copy.storyHeading[0]}</span>{' '}
					<span class="font-medium text-muted-foreground"
						>{copy.storyHeading[1]}</span
					>
				</h2>
			</div>

			<div class="flex flex-col gap-6">
				{#each copy.storyParagraphs as paragraph (paragraph)}
					<p
						class="m-0 text-base leading-[1.7] text-muted-foreground md:text-[17px]"
					>
						{paragraph}
					</p>
				{/each}
			</div>
		</div>
	</section>

	<section
		class="surface-lavender-soft w-full px-5 py-24 md:px-10 md:py-28"
		aria-labelledby="principles-heading"
	>
		<div class="mx-auto max-w-[1040px]">
			<div class="mb-12 max-w-[680px]">
				<h2
					id="principles-heading"
					class="mb-4 text-[clamp(32px,4vw,48px)] leading-[1.08] font-[550] tracking-[-0.045em] text-balance"
				>
					<span class="text-foreground">{copy.principlesHeading[0]}</span>{' '}
					<span class="font-medium text-muted-foreground"
						>{copy.principlesHeading[1]}</span
					>
				</h2>
				<p class="m-0 text-base leading-relaxed text-muted-foreground">
					{copy.principlesIntro}
				</p>
			</div>

			<div class="grid gap-6 sm:grid-cols-2 lg:grid-cols-3">
				{#each copy.principles as item (item.title)}
					{@const PrincipleIcon = item.icon}
					<div
						class="group flex flex-col justify-between gap-7 rounded-3xl bg-background p-8 shadow-[0_0_0_1px_rgba(38,34,40,0.05)] transition-all duration-300 ease-out hover:-translate-y-0.5 hover:shadow-[0_12px_32px_rgba(38,34,40,0.06),0_0_0_1px_rgba(38,34,40,0.05)]"
					>
						<PrincipleIcon
							class="mt-1 size-8 text-[#978eff] transition-transform duration-300 ease-out group-hover:scale-105"
						/>
						<div class="flex flex-col gap-2">
							<h3
								class="m-0 text-[21px] leading-[1.3] font-[450] tracking-[-0.03em] text-foreground"
							>
								{item.title}
							</h3>
							<p class="m-0 text-[15px] leading-[1.45] text-muted-foreground">
								{item.body}
							</p>
						</div>
					</div>
				{/each}
			</div>
		</div>
	</section>

	<section
		class="mx-auto max-w-[1040px] px-6 py-24 md:py-28"
		aria-labelledby="ai-vision-heading"
	>
		<div class="grid gap-12 lg:grid-cols-[0.82fr_1.18fr] lg:items-start">
			<div>
				<h2
					id="ai-vision-heading"
					class="mb-4 text-[clamp(30px,3.8vw,44px)] leading-[1.08] font-[550] tracking-[-0.045em] text-balance"
				>
					<span class="text-foreground">{copy.aiHeading[0]}</span>{' '}
					<span class="font-medium text-muted-foreground"
						>{copy.aiHeading[1]}</span
					>
				</h2>
				<p class="m-0 text-base leading-relaxed text-muted-foreground">
					{copy.aiIntro}
				</p>
			</div>

			<div class="flex flex-col divide-y divide-border border-y border-border">
				{#each copy.aiRules as rule (rule.title)}
					<div class="flex flex-col gap-1.5 py-6">
						<h3
							class="m-0 text-lg leading-snug font-[500] tracking-[-0.015em] text-foreground"
						>
							{rule.title}
						</h3>
						<p class="m-0 text-[15px] leading-relaxed text-muted-foreground">
							{rule.body}
						</p>
					</div>
				{/each}
			</div>
		</div>
	</section>

	<section
		class="mx-auto max-w-[1040px] px-6 pb-24 md:pb-28"
		aria-labelledby="maker-heading"
	>
		<div
			class="rounded-3xl bg-background p-8 shadow-[0_0_0_1px_rgba(38,34,40,0.06)] md:p-12"
		>
			<div class="grid gap-10 lg:grid-cols-[1.1fr_0.9fr] lg:items-start">
				<div>
					<h2
						id="maker-heading"
						class="mb-4 text-[clamp(26px,3.2vw,36px)] leading-[1.12] font-[550] tracking-[-0.04em]"
					>
						{copy.makerHeading}
					</h2>
					<p class="m-0 text-base leading-relaxed text-muted-foreground">
						{copy.makerBody}
					</p>
					<p class="mt-4 mb-0 text-xs text-muted-foreground">
						<time datetime={SITE_UPDATED_ISO}>{updatedLabel}</time>
					</p>
				</div>

				<dl
					class="m-0 flex flex-col divide-y divide-border border-t border-border lg:border-t-0"
				>
					{#each copy.makerMeta as row (row.label)}
						<div
							class="flex items-baseline justify-between gap-4 py-3.5 first:pt-3.5 lg:first:pt-0"
						>
							<dt class="text-sm text-muted-foreground">{row.label}</dt>
							<dd class="m-0 text-right text-sm font-medium text-foreground">
								{#if row.href}
									<a
										class="text-brand underline underline-offset-4"
										href={row.href}>{row.value}</a
									>
								{:else}
									{row.value}
								{/if}
							</dd>
						</div>
					{/each}
				</dl>
			</div>
		</div>
	</section>

	<section
		class="surface-lavender-end w-full px-6 py-20 text-center md:px-10 md:py-24"
		aria-labelledby="about-cta-heading"
	>
		<div class="mx-auto max-w-[680px]">
			<h2
				id="about-cta-heading"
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
					href={links.product}
					class="h-11 rounded-full px-6 font-bold"
				>
					{copy.ctaProduct}
				</Button>
				<Button
					variant="ghost"
					size="lg"
					href={siteConfig.githubUrl}
					class="h-11 rounded-full px-6 font-bold"
				>
					{copy.ctaGithub}
				</Button>
			</div>
		</div>
	</section>
</main>
