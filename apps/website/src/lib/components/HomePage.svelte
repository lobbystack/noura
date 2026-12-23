<script lang="ts">
	import { resolve } from '$app/paths';
	import { onMount } from 'svelte';
	import * as Accordion from '$lib/components/ui/accordion';
	import { Badge } from '$lib/components/ui/badge';
	import { Button } from '$lib/components/ui/button';
	import * as Card from '$lib/components/ui/card';
	import AiFeatureTiles from '$lib/components/AiFeatureTiles.svelte';
	import AppPart from '$lib/components/AppPart.svelte';
	import HomeBentoVisual from '$lib/components/HomeBentoVisual.svelte';
	import Icon from '$lib/components/Icon.svelte';
	import PluginWorkspaceDemo from '$lib/components/PluginWorkspaceDemo.svelte';
	import ProductShowcase from '$lib/components/ProductShowcase.svelte';
	import SeoHead from '$lib/components/SeoHead.svelte';
	import WorkspaceConvergence from '$lib/components/WorkspaceConvergence.svelte';
	import { trackDownload, type DownloadPlatform } from '$lib/analytics';
	import { homeCopy } from '$lib/home-copy';
	import type { Locale } from '$lib/i18n';
	import {
		faqPageSchema,
		organizationSchema,
		softwareApplicationSchema,
		softwareSourceCodeSchema,
		websiteSchema,
		type ReleaseMeta,
	} from '$lib/seo';
	import { detectPlatform, siteConfig, type Platform } from '$lib/site-config';
	import { cn } from '$lib/utils';

	import ArrowUpRightIcon from '$lib/components/icons/arrow-up-right.svelte';
	import CheckIcon from '$lib/components/icons/check.svelte';
	import CopyIcon from '$lib/components/icons/copy.svelte';

	type DisplayRelease = ReleaseMeta & { longDate: string };

	let {
		locale = 'en',
		release = null,
	}: {
		locale?: Locale;
		release?: DisplayRelease | null;
	} = $props();

	const canonicalByLocale: Record<Locale, string> = {
		en: siteConfig.marketingUrl,
		fr: `${siteConfig.marketingUrl}fr/`,
		es: `${siteConfig.marketingUrl}es/`,
	};
	const linksByLocale: Record<
		Locale,
		{ product: string; solutions: string; pricing: string }
	> = {
		en: {
			product: resolve('/product/'),
			solutions: resolve('/solutions/'),
			pricing: resolve('/pricing/'),
		},
		fr: {
			product: resolve('/fr/product/'),
			solutions: resolve('/fr/solutions/'),
			pricing: resolve('/fr/pricing/'),
		},
		es: {
			product: resolve('/es/product/'),
			solutions: resolve('/es/solutions/'),
			pricing: resolve('/es/pricing/'),
		},
	};
	const copy = $derived(homeCopy[locale]);
	const canonical = $derived(canonicalByLocale[locale]);
	const links = $derived(linksByLocale[locale]);

	const schemas = $derived([
		organizationSchema(),
		websiteSchema(locale),
		softwareApplicationSchema(locale, release),
		softwareSourceCodeSchema(),
		faqPageSchema(copy.faqs),
	]);

	const sourceCommands = `git clone ${siteConfig.githubUrl}.git
cd noura && rustup target add wasm32-wasip2
scripts/build-shipped-plugins.sh
cargo run -p desktop`;

	const installAnchor = (name: Platform) => `download-${name.toLowerCase()}`;

	function toDownloadPlatform(name: Platform): DownloadPlatform {
		switch (name) {
			case 'macOS':
				return 'macos';
			case 'Windows':
				return 'windows';
			case 'Linux':
				return 'linux';
		}
	}

	let platform = $state<Platform | null>(null);
	const primaryDownload = $derived(
		siteConfig.downloads.find((download) => download.platform === platform),
	);

	onMount(() => {
		platform = detectPlatform();
	});

	let copied = $state(false);
	let copyTimer: ReturnType<typeof setTimeout> | undefined;

	async function copyCommands() {
		try {
			await navigator.clipboard.writeText(sourceCommands);
			copied = true;
			clearTimeout(copyTimer);
			copyTimer = setTimeout(() => (copied = false), 1800);
		} catch {
			copied = false;
		}
	}
</script>

<SeoHead
	title={copy.title}
	description={copy.description}
	{canonical}
	{locale}
	ogImageAlt={copy.ogImageAlt}
	{schemas}
/>

<main id="main">
	<section
		class="surface-lavender w-full px-5 pt-20 pb-20 md:px-10 md:pt-24 md:pb-24"
		id="top"
		aria-labelledby="hero-heading"
	>
		<div class="mx-auto max-w-[1040px]">
			<div class="mx-auto max-w-[900px] text-center">
				<h1
					id="hero-heading"
					class="mx-auto mb-5 max-w-[900px] text-[clamp(44px,5.4vw,76px)] leading-[1.12] font-[560] tracking-[-0.05em] text-balance"
				>
					<span class="block">{copy.heroHeading[0]}</span>
					<em class="brand-gradient-text block">{copy.heroHeading[1]}</em>
				</h1>
				<p
					class="mx-auto max-w-[600px] text-lg leading-relaxed text-muted-foreground text-pretty"
				>
					{copy.heroIntro}
				</p>

				<div class="mt-8 flex flex-wrap justify-center gap-3">
					{#if primaryDownload}
						<Button
							size="lg"
							href={primaryDownload.url}
							onclick={() =>
								trackDownload({
									platform: toDownloadPlatform(primaryDownload.platform),
									format: primaryDownload.format,
									placement: 'hero',
								})}
							class="h-12 rounded-full px-6 text-base font-bold"
						>
							{copy.downloadFor(primaryDownload.platform)}
						</Button>
					{:else}
						<Button
							size="lg"
							href="#download"
							class="h-12 rounded-full px-6 text-base font-bold"
						>
							{copy.downloadGeneric}
						</Button>
					{/if}
					<Button
						variant="outline"
						size="lg"
						href={siteConfig.githubUrl}
						class="h-12 rounded-full px-6 text-base font-bold"
					>
						<Icon name="github" size={20} class="size-5" />
						<span>{copy.starGithub}</span>
					</Button>
				</div>

				{#if primaryDownload && copy.downloadMeta[primaryDownload.platform].installNote}
					<p class="mt-4 text-xs text-muted-foreground">
						{copy.firstOpenWarn(primaryDownload.platform)}
						<a
							class="text-brand underline underline-offset-4"
							href={`#${installAnchor(primaryDownload.platform)}`}
							>{copy.whatToDo}</a
						>
					</p>
				{/if}
			</div>

			<div class="mt-12 md:mt-16">
				<ProductShowcase {locale} />
			</div>
		</div>
	</section>

	<section
		class="mx-auto max-w-[1040px] px-6 py-24 md:py-28"
		id="features"
		aria-labelledby="features-heading"
	>
		<div class="flex flex-col justify-between gap-6 md:flex-row md:items-end">
			<div class="max-w-[560px]">
				<h2
					id="features-heading"
					class="mb-3 text-[clamp(32px,4.2vw,52px)] leading-[1.06] font-[550] tracking-[-0.045em] text-balance"
				>
					{copy.featuresHeading}
				</h2>
				<p class="m-0 text-base leading-relaxed text-muted-foreground">
					{copy.featuresIntro}
				</p>
			</div>
			<div class="flex flex-wrap gap-2">
				<Button
					variant="secondary"
					size="lg"
					href={links.product}
					class="rounded-full px-5 font-semibold"
				>
					<span>{copy.exploreProduct}</span>
					<ArrowUpRightIcon data-icon="inline-end" />
				</Button>
				<Button
					variant="outline"
					size="lg"
					href={links.solutions}
					class="rounded-full px-5 font-semibold"
				>
					{copy.solutionsLabel}
				</Button>
			</div>
		</div>

		<div class="mt-10 grid gap-6 md:grid-cols-2">
			{#each copy.features as feature (feature.id)}
				<Card.Root
					class="group flex flex-col gap-5 rounded-3xl bg-background shadow-[0_0_0_1px_rgba(38,34,40,0.06)] transition-shadow duration-300 hover:shadow-[0_12px_32px_rgba(38,34,40,0.06),0_0_0_1px_rgba(38,34,40,0.06)]"
				>
					<Card.Header class="flex-1 gap-2">
						<p class="m-0 text-xs font-medium text-brand">
							{feature.label}
						</p>
						<Card.Title class="text-xl leading-snug font-[500] tracking-tight text-balance">
							{feature.title}
						</Card.Title>
						<Card.Description class="text-[15px] leading-relaxed">
							{feature.body}
						</Card.Description>
					</Card.Header>
					<Card.Content>
						<div
							data-feature-media
							class="flex h-[240px] items-center justify-center overflow-hidden rounded-2xl bg-black/[0.025] px-5 py-5"
						>
							<div
								class="flex w-full justify-center transition-transform duration-300 ease-out group-hover:-translate-y-1"
							>
								<HomeBentoVisual name={feature.visual} {locale} />
							</div>
						</div>
					</Card.Content>
				</Card.Root>
			{/each}
		</div>
	</section>

	<WorkspaceConvergence {locale} />

	<section
		class="mx-auto max-w-[1040px] px-6 py-24 md:py-28"
		id="how-it-works"
		aria-labelledby="product-heading"
	>
		<div class="mx-auto max-w-[700px] text-center">
			<h2
				id="product-heading"
				class="mb-4 text-[clamp(34px,4.4vw,52px)] leading-[1.06] font-[550] tracking-[-0.045em] text-balance"
			>
				{copy.pluginsHeading}
			</h2>
			<p class="m-0 text-base leading-relaxed text-muted-foreground md:text-lg">
				{copy.pluginsIntro}
			</p>
		</div>

		<div class="mt-12">
			<PluginWorkspaceDemo {locale} />
		</div>

		<div class="mt-14 grid gap-8 md:grid-cols-3">
			{#each copy.pluginPillars as pillar (pillar.title)}
				<div class="flex flex-col gap-1.5">
					<h3 class="m-0 text-base font-semibold text-foreground">
						{pillar.title}
					</h3>
					<p class="m-0 text-sm leading-relaxed text-muted-foreground">
						{pillar.body}
					</p>
				</div>
			{/each}
		</div>
	</section>

	<section
		class="mx-auto max-w-[1040px] px-6 py-24 md:py-28"
		id="ai"
		aria-labelledby="ai-heading"
	>
		<div class="grid gap-6 md:grid-cols-[1.15fr_0.85fr] md:items-center">
			<h2
				id="ai-heading"
				class="m-0 text-[clamp(32px,4vw,46px)] leading-[1.08] font-[550] tracking-[-0.045em] text-balance"
			>
				{copy.aiHeading}
			</h2>
			<p class="m-0 text-base leading-relaxed text-muted-foreground">
				{copy.aiIntro}
			</p>
		</div>

		<div
			class="mt-10 flex items-center justify-center rounded-3xl bg-black/[0.02] px-6 py-8 md:px-10 md:py-12"
		>
			<AppPart name="ai-chat" theme="light" fluid />
		</div>

		<AiFeatureTiles items={copy.aiCards} {locale} />
	</section>

	<section
		class="surface-lavender-soft w-full px-5 py-24 md:px-10 md:py-28"
		id="privacy"
		aria-labelledby="trust-heading"
	>
		<div class="mx-auto max-w-[1040px]">
			<div class="mb-12 max-w-[640px]">
				<h2
					id="trust-heading"
					class="mb-3 text-[clamp(32px,4vw,48px)] leading-[1.08] font-[550] tracking-[-0.045em]"
				>
					{copy.privacyHeading}
				</h2>
				<p class="m-0 text-base leading-relaxed text-muted-foreground">
					{copy.privacyIntro}
				</p>
			</div>

			<div class="grid gap-6 sm:grid-cols-2 lg:grid-cols-3">
				{#each copy.proofs as proof (proof.title)}
					{@const ProofIcon = proof.icon}
					<div
						class="group flex flex-col justify-between gap-7 rounded-3xl bg-background p-8 shadow-[0_0_0_1px_rgba(38,34,40,0.05)] transition-all duration-300 ease-out hover:-translate-y-0.5 hover:shadow-[0_12px_32px_rgba(38,34,40,0.06),0_0_0_1px_rgba(38,34,40,0.05)]"
					>
						<ProofIcon
							class="mt-1 size-8 text-[#978eff] transition-transform duration-300 ease-out group-hover:scale-105"
						/>
						<div class="flex flex-col gap-2">
							<h3
								class="m-0 text-[22px] leading-[1.3] font-[450] tracking-[-0.03em] text-foreground"
							>
								{proof.title}
							</h3>
							<p class="m-0 text-[15px] leading-[1.45] text-muted-foreground">
								{proof.body}
							</p>
						</div>
					</div>
				{/each}
			</div>
		</div>
	</section>

	<section
		class="mx-auto max-w-[1040px] px-6 py-24 md:py-28"
		id="faq"
		aria-labelledby="faq-heading"
	>
		<div class="grid gap-12 lg:grid-cols-[0.72fr_1.28fr] lg:items-start">
			<div>
				<h2
					id="faq-heading"
					class="mb-3 text-[clamp(28px,3.4vw,40px)] leading-[1.1] font-[550] tracking-[-0.04em]"
				>
					{copy.faqHeading}
				</h2>
				<p class="m-0 text-sm text-muted-foreground">
					{copy.faqMore}
					<a
						class="font-semibold text-brand underline underline-offset-4"
						href={`${siteConfig.githubUrl}/issues`}>{copy.faqLink}</a
					>.
				</p>
			</div>

			<Accordion.Root type="single" value="faq-0" class="w-full">
				{#each copy.faqs as faq, index (faq.question)}
					<Accordion.Item value={`faq-${index}`}>
						<Accordion.Trigger class="py-5 text-base font-medium">
							{faq.question}
						</Accordion.Trigger>
						<Accordion.Content
							class="text-sm leading-relaxed text-muted-foreground"
						>
							{faq.answer}
							{#if faq.link}
								{' '}
								<a
									class="font-semibold text-brand underline underline-offset-4"
									href={faq.link.href}>{faq.link.label}</a
								>
							{/if}
						</Accordion.Content>
					</Accordion.Item>
				{/each}
			</Accordion.Root>
		</div>
	</section>

	<section
		class="surface-lavender-end w-full px-5 py-20 md:px-10 md:py-28"
		id="download"
		aria-labelledby="download-heading"
	>
		<div class="mx-auto max-w-[1000px]">
			<div class="mb-12 max-w-[660px]">
				<h2
					id="download-heading"
					class="mb-4 text-[clamp(34px,4.5vw,54px)] leading-[1.05] font-[550] tracking-[-0.045em] text-balance"
				>
					{copy.downloadHeading}
				</h2>
				<p class="mb-3 text-base leading-relaxed text-muted-foreground">
					{copy.downloadIntro}
				</p>
				<p class="mb-2 text-sm text-muted-foreground">
					{copy.downloadSyncLead}
					<a
						class="font-semibold text-brand underline underline-offset-4"
						href={links.pricing}>{copy.downloadSyncLink}</a
					>.
				</p>
				<p class="m-0 text-xs text-muted-foreground">{copy.alphaNote}</p>
			</div>

			<div class="grid gap-6 lg:grid-cols-[1.15fr_0.85fr] lg:items-start">
				<div class="flex flex-col gap-3">
					{#each siteConfig.downloads as download (download.platform)}
						{@const meta = copy.downloadMeta[download.platform]}
						<Card.Root
							id={installAnchor(download.platform)}
							class={cn(
								'rounded-3xl bg-background shadow-[0_1px_6px_rgba(15,15,16,0.04)]',
								download.platform === platform && 'ring-1 ring-brand/50',
							)}
						>
							<Card.Content
								class="flex flex-col justify-between gap-4 sm:flex-row sm:items-center"
							>
								<div class="flex flex-col gap-1">
									<div class="flex flex-wrap items-center gap-2">
										<h3 class="m-0 text-lg font-semibold">
											{download.platform}
										</h3>
										{#if download.platform === platform}
											<Badge variant="secondary">{copy.yourComputer}</Badge>
										{/if}
									</div>
									<p class="m-0 text-sm text-muted-foreground">
										{meta.detail}
										{#each download.alternates ?? [] as alternate (alternate.format)}
											·
											<a
												class="font-semibold text-brand underline underline-offset-4"
												href={alternate.url}
												onclick={() =>
													trackDownload({
														platform: toDownloadPlatform(download.platform),
														format: alternate.format,
														placement: 'download_section',
													})}
												>{alternate.label}</a
											>
										{/each}
									</p>
									{#if meta.installNote}
										<p
											class="m-0 mt-1 text-xs leading-relaxed text-muted-foreground"
										>
											{meta.installNote}
										</p>
									{/if}
								</div>
								<Button
									href={download.url}
									onclick={() =>
										trackDownload({
											platform: toDownloadPlatform(download.platform),
											format: download.format,
											placement: 'download_section',
										})}
									size="lg"
									class="shrink-0 rounded-full px-5 font-bold"
								>
									{copy.downloadBtn}
								</Button>
							</Card.Content>
						</Card.Root>
					{/each}

					<p class="mt-2 flex items-start gap-2 text-xs text-muted-foreground">
						<CheckIcon class="mt-0.5 size-4 shrink-0 text-brand" />
						<span>
							{#if release}
								<a
									class="font-semibold text-brand underline underline-offset-4"
									href={release.url}>v{release.version}</a
								>
								({release.longDate}) ·{' '}
							{/if}
							{copy.signedUpdates}
							<a
								class="font-semibold text-brand underline underline-offset-4"
								href={siteConfig.releasesUrl}>{copy.allReleases}</a
							>.
						</span>
					</p>
				</div>

				<Card.Root
					class="min-w-0 rounded-3xl bg-background shadow-[0_1px_6px_rgba(15,15,16,0.04)]"
				>
					<Card.Header class="flex flex-row items-center justify-between gap-2">
						<Card.Title class="text-sm font-semibold">
							{copy.buildFromSource}
						</Card.Title>
						<Button
							variant="secondary"
							size="sm"
							onclick={copyCommands}
							class="rounded-full"
						>
							<CopyIcon data-icon="inline-start" />
							<span>{copied ? copy.copied : copy.copy}</span>
						</Button>
					</Card.Header>
					<Card.Content class="min-w-0">
						<pre
							class="m-0 overflow-x-auto rounded-2xl bg-card p-4 font-mono text-xs leading-relaxed text-foreground"><code
								>{sourceCommands}</code
							></pre>
					</Card.Content>
					<Card.Footer>
						<p class="m-0 text-xs leading-relaxed text-muted-foreground">
							{copy.sourcePrereq}
							<a
								class="font-semibold text-brand underline underline-offset-4"
								href={`${siteConfig.githubUrl}#run-noura-from-source`}
								>{copy.setupGuide}</a
							>.
						</p>
						<span class="sr-only" aria-live="polite">
							{copied ? copy.copiedSr : ''}
						</span>
					</Card.Footer>
				</Card.Root>
			</div>
		</div>
	</section>
</main>
