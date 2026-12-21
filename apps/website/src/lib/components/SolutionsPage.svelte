<script lang="ts">
	import { asset } from '$app/paths';
	import { onMount } from 'svelte';
	import * as Accordion from '$lib/components/ui/accordion';
	import { Badge } from '$lib/components/ui/badge';
	import { Button } from '$lib/components/ui/button';
	import * as Card from '$lib/components/ui/card';
	import * as Tabs from '$lib/components/ui/tabs';
	import AppPart from '$lib/components/AppPart.svelte';
	import SeoHead from '$lib/components/SeoHead.svelte';
	import { localePrefix, type Locale } from '$lib/i18n';
	import { breadcrumbSchema, faqPageSchema } from '$lib/seo';
	import { solutionPages, type SolutionSlug } from '$lib/solution-pages';
	import type { AudienceId, SolutionsCopy } from '$lib/solutions-copy';
	import { siteConfig } from '$lib/site-config';

	import ArrowUpRightIcon from '$lib/components/icons/arrow-up-right.svelte';
	import CheckIcon from '$lib/components/icons/check.svelte';
	import ShieldCheckIcon from '$lib/components/icons/shield-check.svelte';

	let {
		locale,
		copy,
		canonical,
		links,
	}: {
		locale: Locale;
		copy: SolutionsCopy;
		canonical: string;
		links: Record<'download' | 'pricing' | 'product', string>;
	} = $props();

	const homeUrlByLocale: Record<Locale, string> = {
		en: siteConfig.marketingUrl,
		fr: `${siteConfig.marketingUrl}fr/`,
		es: `${siteConfig.marketingUrl}es/`,
	};
	const breadcrumbLabelByLocale: Record<Locale, string> = {
		en: 'Solutions',
		fr: 'Solutions',
		es: 'Soluciones',
	};
	const learnMoreByLocale: Record<Locale, string> = {
		en: 'Open full guide',
		fr: 'Voir le guide complet',
		es: 'Ver guía completa',
	};
	const workflowDirectoryHeadingByLocale: Record<Locale, [string, string]> = {
		en: ['Guides by workflow.', 'Open a focused playbook.'],
		fr: ['Guides par flux de travail.', 'Ouvrez un scénario complet.'],
		es: ['Guías por flujo de trabajo.', 'Abre una guía paso a paso.'],
	};

	const homeUrl = $derived(homeUrlByLocale[locale]);
	const schemas = $derived([
		faqPageSchema(copy.faqs),
		breadcrumbSchema([
			{ name: 'Noura', url: homeUrl },
			{ name: breadcrumbLabelByLocale[locale], url: canonical },
		]),
	]);
	const detailHref = (slug: string) =>
		`${localePrefix[locale]}/solutions/${slug}/`;
	const learnMoreLabel = $derived(learnMoreByLocale[locale]);
	const workflowSlugs: ReadonlyArray<SolutionSlug> = [
		'ai-agents',
		'team-projects',
		'local-ai',
		'voice-workflows',
		'privacy',
		'course-notes',
	];
	const workflowDirectory = $derived(
		workflowSlugs.map((slug) => solutionPages[slug][locale]),
	);
	const workflowDirectoryHeading = $derived(
		workflowDirectoryHeadingByLocale[locale],
	);

	let selectedAudience = $state<AudienceId>('small-business');

	function resolveTarget(
		target: 'download' | 'pricing' | 'product' | 'selfHosting',
	) {
		if (target === 'selfHosting') return siteConfig.selfHostingUrl;
		return links[target];
	}

	function syncHashAudience() {
		const hash = window.location.hash.replace('#', '');
		if (
			hash === 'small-business' ||
			hash === 'ai-agents' ||
			hash === 'developers' ||
			hash === 'solo' ||
			hash === 'students' ||
			hash === 'linux'
		) {
			selectedAudience = hash;
		}
	}

	onMount(() => {
		syncHashAudience();
		window.addEventListener('hashchange', syncHashAudience);
		return () => window.removeEventListener('hashchange', syncHashAudience);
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
		class="surface-lavender-top -mt-[73px] w-full px-5 pt-36 pb-20 md:px-10 md:pt-44 md:pb-24"
		aria-labelledby="solutions-hero-heading"
	>
		<div class="mx-auto max-w-[980px] text-center">
			<h1
				id="solutions-hero-heading"
				class="mx-auto mb-5 max-w-[820px] text-[clamp(42px,5.6vw,72px)] leading-[1.05] font-[560] tracking-[-0.05em] text-balance"
			>
				{copy.heading[0]}
				<em class="brand-gradient-text">{copy.heading[1]}</em>
			</h1>
			<p
				class="mx-auto max-w-[620px] text-lg leading-relaxed text-muted-foreground text-pretty"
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
					href={links.product}
					class="h-12 rounded-full px-6 text-base font-bold"
				>
					{copy.secondaryCta}
				</Button>
			</div>

			<div class="mt-10 flex flex-wrap justify-center gap-2">
				{#each copy.audiences as audience (audience.id)}
					{@const AudienceIcon = audience.icon}
					<Button
						variant="outline"
						size="default"
						href={`#${audience.id}`}
						onclick={() => (selectedAudience = audience.id)}
						class="h-9 rounded-full bg-background/90 px-4 text-sm font-semibold"
					>
						<AudienceIcon data-icon="inline-start" />
						<span>{audience.label}</span>
					</Button>
				{/each}
				<Button
					variant="outline"
					size="default"
					href={`#${copy.privacyId}`}
					class="h-9 rounded-full bg-background/90 px-4 text-sm font-semibold"
				>
					<ShieldCheckIcon data-icon="inline-start" />
					<span>{copy.privacyKicker}</span>
				</Button>
			</div>
		</div>
	</section>

	<!-- Featured Solution 1: Small businesses & teams -->
	<section
		class="mx-auto max-w-[1040px] px-6 py-24 md:py-28"
		id={copy.smallBusiness.id}
		aria-labelledby="smb-heading"
	>
		<div class="grid gap-12 lg:grid-cols-[0.84fr_1.16fr] lg:items-start">
			<div class="flex flex-col items-start gap-4 lg:sticky lg:top-24">
				<p class="m-0 text-sm font-semibold text-brand">
					{copy.smallBusiness.kicker}
				</p>
				<h2
					id="smb-heading"
					class="m-0 text-[clamp(32px,4vw,46px)] leading-[1.08] font-[550] tracking-[-0.045em] text-balance"
				>
					<span class="text-foreground">{copy.smallBusiness.heading[0]}</span>
					{' '}
					<span class="font-medium text-muted-foreground"
						>{copy.smallBusiness.heading[1]}</span
					>
				</h2>
				<p class="m-0 text-base leading-relaxed text-muted-foreground">
					{copy.smallBusiness.lead}
				</p>

				<Card.Root size="sm" class="w-full rounded-2xl">
					<Card.Content class="flex flex-col gap-3">
						<p class="m-0 text-xs font-semibold text-foreground">
							{copy.smallBusiness.setupNote}
						</p>
						<div class="flex flex-wrap gap-1.5">
							{#each copy.smallBusiness.plugins as plugin (plugin)}
								<Badge variant="outline" class="font-mono text-[11px]">
									{plugin}
								</Badge>
							{/each}
						</div>
					</Card.Content>
				</Card.Root>

				<div class="flex flex-wrap items-center gap-3 pt-1">
					<Button
						size="lg"
						href={resolveTarget(copy.smallBusiness.ctaTarget)}
						class="h-11 rounded-full px-6 font-bold"
					>
						{copy.smallBusiness.ctaLabel}
					</Button>
					<Button
						variant="outline"
						size="lg"
						href={detailHref('small-business')}
						class="h-11 rounded-full px-5 font-semibold"
					>
						<span>{learnMoreLabel}</span>
						<ArrowUpRightIcon data-icon="inline-end" />
					</Button>
				</div>
			</div>

			<div class="flex flex-col gap-5">
				<div class="overflow-hidden rounded-3xl bg-card p-3">
					<img
						class="block h-auto w-full rounded-xl"
						src={asset(`/screens/${copy.smallBusiness.screen}.webp`)}
						alt={copy.smallBusiness.alt}
						width="2400"
						height="1560"
						loading="lazy"
						decoding="async"
					/>
				</div>

				<div class="grid gap-4 sm:grid-cols-2">
					{#each copy.smallBusiness.cards as item (item.title)}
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

	<!-- Featured Solution 2: Long-running AI agents -->
	<section
		class="surface-lavender-soft w-full px-5 py-20 md:px-10 md:py-28"
		id={copy.aiAgents.id}
		aria-labelledby="ai-agents-heading"
	>
		<div class="mx-auto max-w-[1000px]">
			<div
				class="mb-10 grid gap-10 lg:grid-cols-[1.05fr_0.95fr] lg:items-center"
			>
				<div
					class="overflow-hidden rounded-3xl bg-background p-2.5 shadow-[0_1px_6px_rgba(15,15,16,0.04)]"
				>
					<img
						class="block h-auto w-full rounded-xl"
						src={asset(`/screens/${copy.aiAgents.screen}.webp`)}
						alt={copy.aiAgents.alt}
						width="2400"
						height="1560"
						loading="lazy"
						decoding="async"
					/>
				</div>

				<div class="flex flex-col items-start gap-3">
					<p class="m-0 text-sm font-semibold text-brand">
						{copy.aiAgents.kicker}
					</p>
					<h2
						id="ai-agents-heading"
						class="m-0 text-[clamp(30px,3.8vw,44px)] leading-[1.08] font-[550] tracking-[-0.045em] text-balance"
					>
						<span class="text-foreground">{copy.aiAgents.heading[0]}</span>
						{' '}
						<span class="font-medium text-muted-foreground"
							>{copy.aiAgents.heading[1]}</span
						>
					</h2>
					<p class="m-0 text-base leading-relaxed text-muted-foreground">
						{copy.aiAgents.lead}
					</p>
					<p class="m-0 pt-1 text-xs font-semibold text-foreground">
						{copy.aiAgents.setupNote}
					</p>
					<div class="flex flex-wrap gap-1.5">
						{#each copy.aiAgents.plugins as plugin (plugin)}
							<Badge variant="outline" class="font-mono text-[11px]">
								{plugin}
							</Badge>
						{/each}
					</div>
					<div class="mt-3 flex flex-wrap items-center gap-3">
						<Button
							size="lg"
							href={resolveTarget(copy.aiAgents.ctaTarget)}
							class="h-11 rounded-full px-6 font-bold"
						>
							{copy.aiAgents.ctaLabel}
						</Button>
						<Button
							variant="outline"
							size="lg"
							href={detailHref('ai-agents')}
							class="h-11 rounded-full bg-background px-5 font-semibold"
						>
							<span>{learnMoreLabel}</span>
							<ArrowUpRightIcon data-icon="inline-end" />
						</Button>
					</div>
				</div>
			</div>

			<div class="grid gap-4 md:grid-cols-2">
				{#each copy.aiAgents.cards as item (item.title)}
					<Card.Root
						class="rounded-3xl bg-background shadow-[0_1px_6px_rgba(15,15,16,0.04)]"
					>
						<Card.Header class="gap-1.5">
							<Card.Title class="text-base font-semibold">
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
	</section>

	<!-- Secondary Solutions: Developers, Solo, Students & Linux -->
	<section
		class="mx-auto max-w-[1040px] px-6 py-24 md:py-28"
		aria-labelledby="more-heading"
	>
		<div class="mb-12 max-w-[720px]">
			<h2
				id="more-heading"
				class="m-0 text-[clamp(32px,4vw,46px)] leading-[1.08] font-[550] tracking-[-0.045em] text-balance"
			>
				<span class="text-foreground">{copy.moreLead[0]}</span>
				{' '}
				<span class="font-medium text-muted-foreground">{copy.moreLead[1]}</span
				>
			</h2>
		</div>

		<div class="grid gap-5 md:grid-cols-2">
			{#each copy.secondary as track (track.id)}
				<Card.Root id={track.id} class="flex flex-col rounded-3xl pt-0 pb-6">
					<div
						data-card-media
						class="flex min-h-[240px] items-center justify-center bg-muted/70 px-6 pt-6 pb-4"
					>
						<div class="max-h-[205px] max-w-full overflow-hidden">
							<AppPart name={track.part} theme="light" fluid />
						</div>
					</div>
					<Card.Header class="gap-2 pt-3">
						<p class="m-0 text-xs font-semibold text-brand">
							{track.kicker}
						</p>
						<Card.Title class="text-xl leading-snug tracking-tight">
							{track.title}
						</Card.Title>
						<Card.Description class="text-sm leading-relaxed">
							{track.lead}
						</Card.Description>
					</Card.Header>
					<Card.Content class="flex flex-col gap-4">
						<ul class="m-0 flex list-none flex-col gap-2.5 p-0">
							{#each track.points as point (point)}
								<li class="flex items-start gap-2.5 text-sm leading-snug">
									<CheckIcon class="mt-0.5 size-4 shrink-0 text-brand" />
									<span>{point}</span>
								</li>
							{/each}
						</ul>
					</Card.Content>
					<Card.Footer class="mt-auto flex flex-col items-start gap-4 pt-2">
						<div class="flex flex-wrap gap-1.5">
							{#each track.chips as chip (chip)}
								<Badge variant="outline" class="font-mono text-[11px]">
									{chip}
								</Badge>
							{/each}
						</div>
						<Button
							variant="link"
							href={detailHref(track.id)}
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

	<!-- Interactive Workspace Blueprint Selector -->
	<section
		class="mx-auto max-w-[1040px] px-6 py-24 md:py-28"
		aria-labelledby="planner-heading"
	>
		<div class="mb-10 max-w-[720px]">
			<h2
				id="planner-heading"
				class="mb-4 text-[clamp(32px,4vw,46px)] leading-[1.08] font-[550] tracking-[-0.045em] text-balance"
			>
				<span class="text-foreground">{copy.plannerHeading[0]}</span>
				{' '}
				<span class="font-medium text-muted-foreground"
					>{copy.plannerHeading[1]}</span
				>
			</h2>
			<p class="m-0 text-base leading-relaxed text-muted-foreground md:text-lg">
				{copy.plannerIntro}
			</p>
		</div>

		<Tabs.Root bind:value={selectedAudience} class="gap-5">
			<Tabs.List
				class="flex-wrap justify-start gap-1.5 rounded-2xl bg-card p-1.5 group-data-horizontal/tabs:h-auto sm:rounded-full"
			>
				{#each copy.audiences as item (item.id)}
					{@const ItemIcon = item.icon}
					<Tabs.Trigger
						value={item.id}
						class="h-auto flex-none rounded-full px-4 py-2 text-sm font-medium"
					>
						<ItemIcon />
						<span>{item.label}</span>
					</Tabs.Trigger>
				{/each}
			</Tabs.List>

			{#each copy.audiences as item (item.id)}
				<Tabs.Content value={item.id}>
					<Card.Root
						class="rounded-3xl [--card-spacing:--spacing(6)] md:[--card-spacing:--spacing(8)]"
					>
						<Card.Content
							class="grid gap-8 lg:grid-cols-[0.95fr_1.05fr] lg:items-start"
						>
							<div class="flex flex-col items-start gap-5">
								<p
									class="m-0 text-xl leading-snug font-semibold tracking-tight text-foreground"
								>
									{item.tagline}
								</p>

								<div class="flex flex-col gap-2">
									<span class="text-xs font-semibold text-muted-foreground">
										{copy.plannerPluginsLabel}
									</span>
									<div class="flex flex-wrap gap-1.5">
										{#each item.plugins as plugin (plugin)}
											<Badge variant="outline" class="font-mono text-[11px]">
												{plugin}
											</Badge>
										{/each}
									</div>
								</div>

								<div class="flex flex-col gap-1">
									<span class="text-xs font-semibold text-muted-foreground">
										{copy.plannerSyncLabel}
									</span>
									<p class="m-0 text-sm font-medium text-foreground">
										{item.syncPlan}
									</p>
								</div>

								<Button
									size="lg"
									href={resolveTarget(item.ctaTarget)}
									rel={item.ctaTarget === 'selfHosting'
										? 'noopener noreferrer'
										: undefined}
									class="mt-1 h-11 rounded-full px-6 font-bold"
								>
									{item.ctaLabel}
								</Button>
							</div>

							<ol class="m-0 flex list-none flex-col gap-3 p-0">
								{#each item.steps as step (step.title)}
									<li
										class="flex flex-col gap-1 rounded-2xl bg-black/[0.025] p-4"
									>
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
						</Card.Content>
					</Card.Root>
				</Tabs.Content>
			{/each}
		</Tabs.Root>
	</section>

	<!-- Asymmetric Ownership & Privacy Bento -->
	<section
		class="mx-auto max-w-[1040px] px-6 py-24 md:py-28"
		id={copy.privacyId}
		aria-labelledby="privacy-heading"
	>
		<div class="mb-12 max-w-[720px]">
			<h2
				id="privacy-heading"
				class="m-0 text-[clamp(32px,4vw,46px)] leading-[1.08] font-[550] tracking-[-0.045em] text-balance"
			>
				<span class="text-foreground">{copy.privacyHeading[0]}</span>
				{' '}
				<span class="font-medium text-muted-foreground"
					>{copy.privacyHeading[1]}</span
				>
			</h2>
		</div>

		<div class="grid gap-5 md:grid-cols-2 lg:grid-cols-3">
			<div class="flex flex-col gap-5">
				{#each copy.privacyStats as stat (stat.label)}
					<Card.Root class="rounded-3xl">
						<Card.Header class="gap-2">
							<strong
								class="text-[clamp(40px,4.6vw,56px)] leading-none font-[550] tracking-[-0.05em] text-foreground"
							>
								{stat.value}
							</strong>
							<Card.Title class="text-lg font-semibold">{stat.label}</Card.Title
							>
							<Card.Description class="text-sm leading-relaxed">
								{stat.detail}
							</Card.Description>
						</Card.Header>
					</Card.Root>
				{/each}
			</div>

			<Card.Root
				class="flex flex-col justify-center rounded-3xl bg-gradient-to-b from-secondary/50 to-secondary [--card-spacing:--spacing(7)]"
			>
				<Card.Header class="gap-3">
					<p class="m-0 text-sm font-semibold text-brand">
						{copy.privacyTall.badge}
					</p>
					<strong
						class="text-[clamp(48px,5.2vw,64px)] leading-none font-[550] tracking-[-0.05em] text-brand"
					>
						{copy.privacyTall.value}
					</strong>
					<Card.Title class="text-xl font-semibold">
						{copy.privacyTall.label}
					</Card.Title>
					<Card.Description class="text-sm leading-relaxed">
						{copy.privacyTall.body}
					</Card.Description>
				</Card.Header>
			</Card.Root>
		</div>

		<Card.Root class="mt-5 rounded-3xl">
			<Card.Header>
				<Card.Title class="text-base font-semibold">
					{copy.privacyMoreHeading}
				</Card.Title>
			</Card.Header>
			<Card.Content>
				<ul class="m-0 grid list-none gap-3 p-0 md:grid-cols-2">
					{#each copy.privacyChecks as item (item)}
						<li class="flex items-start gap-2.5 text-sm">
							<CheckIcon class="mt-0.5 size-4 shrink-0 text-brand" />
							<span>{item}</span>
						</li>
					{/each}
				</ul>
			</Card.Content>
		</Card.Root>
	</section>

	<!-- Workflow Guides Directory -->
	<section
		class="mx-auto max-w-[1040px] px-6 py-20 md:py-24"
		aria-labelledby="workflows-directory-heading"
	>
		<div class="mb-10 max-w-[720px]">
			<h2
				id="workflows-directory-heading"
				class="m-0 text-[clamp(28px,3.6vw,42px)] leading-[1.1] font-[550] tracking-[-0.045em] text-balance"
			>
				<span class="text-foreground">{workflowDirectoryHeading[0]}</span>
				{' '}
				<span class="font-medium text-muted-foreground"
					>{workflowDirectoryHeading[1]}</span
				>
			</h2>
		</div>

		<div class="grid gap-5 sm:grid-cols-2 lg:grid-cols-3">
			{#each workflowDirectory as item (item.slug)}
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
							<span>{learnMoreLabel}</span>
							<ArrowUpRightIcon data-icon="inline-end" />
						</Button>
					</Card.Footer>
				</Card.Root>
			{/each}
		</div>
	</section>

	<!-- Hairline FAQ -->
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

			<Accordion.Root type="single" value="solfaq-0" class="w-full">
				{#each copy.faqs as faq, index (faq.question)}
					<Accordion.Item value={`solfaq-${index}`}>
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
		aria-labelledby="solutions-cta-heading"
	>
		<div class="mx-auto max-w-[680px]">
			<h2
				id="solutions-cta-heading"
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
					href={links.pricing}
					class="h-11 rounded-full px-6 font-bold"
				>
					{copy.ctaPricing}
				</Button>
			</div>
		</div>
	</section>
</main>
