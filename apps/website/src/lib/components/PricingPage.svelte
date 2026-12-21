<script lang="ts">
	import * as Accordion from '$lib/components/ui/accordion';
	import { Badge } from '$lib/components/ui/badge';
	import { Button } from '$lib/components/ui/button';
	import * as Card from '$lib/components/ui/card';
	import { Separator } from '$lib/components/ui/separator';
	import * as Table from '$lib/components/ui/table';
	import * as ToggleGroup from '$lib/components/ui/toggle-group';
	import SeoHead from '$lib/components/SeoHead.svelte';
	import CheckIcon from '$lib/components/icons/check.svelte';
	import {
		breadcrumbSchema,
		faqPageSchema,
		SITE_UPDATED_ISO,
		softwareApplicationSchema,
	} from '$lib/seo';
	import {
		charge,
		formatSize,
		formatUsd,
		plans,
		plus100,
		upgradeUrl,
		type Locale,
		type Period,
	} from '$lib/plans';
	import type { LinkTarget, PricingCopy } from '$lib/pricing-copy';
	import { address, addressEs, addressFr } from '$lib/legal-address';
	import { siteConfig } from '$lib/site-config';
	import { cn } from '$lib/utils';

	let {
		locale,
		copy,
		links,
		canonical,
	}: {
		locale: Locale;
		copy: PricingCopy;
		links: Record<'terms' | 'refunds' | 'privacy' | 'download', string>;
		canonical: string;
	} = $props();

	const legal = siteConfig.legal;
	const usd = (amount: number) => formatUsd(amount, locale);
	const size = (mb: number) => formatSize(mb, locale);
	const href = (target: LinkTarget) =>
		'route' in target
			? links[target.route]
			: target.href === 'selfHosting'
				? siteConfig.selfHostingUrl
				: `mailto:${legal.contactEmail}`;

	let period = $state<Period>('year');

	function onPeriodChange(next: string) {
		if (next === 'year' || next === 'month') period = next;
	}

	const comparison = $derived.by(() => {
		const rows = copy.compareRows;
		const [free, standard, plus] = plans;
		return [
			{
				label: rows.billedYearly,
				values: plans.map((plan) =>
					plan.monthly.year === 0
						? usd(0)
						: rows.perYear(usd(charge(plan.monthly, 'year'))),
				),
			},
			{
				label: rows.billedMonthly,
				values: plans.map((plan) =>
					plan.monthly.month === 0
						? usd(0)
						: rows.perMonth(usd(charge(plan.monthly, 'month'))),
				),
			},
			{
				label: rows.workspaces,
				values: plans.map((plan) => String(plan.workspaces)),
			},
			{
				label: rows.storage,
				values: [
					size(free.storageMb),
					size(standard.storageMb),
					rows.storageOr(
						size(plus.storageMb),
						size(plus.storageUpgradeMb ?? plus.storageMb),
					),
				],
			},
			{
				label: rows.largestFile,
				values: plans.map((plan) => size(plan.fileMb)),
			},
			{
				label: rows.members,
				values: plans.map((plan) => String(plan.members)),
			},
			{ label: rows.devices, values: plans.map(() => rows.unlimited) },
			{ label: rows.encryption, values: plans.map(() => rows.includedValue) },
		];
	});
	const homeUrlByLocale: Record<Locale, string> = {
		en: siteConfig.marketingUrl,
		fr: `${siteConfig.marketingUrl}fr/`,
		es: `${siteConfig.marketingUrl}es/`,
	};
	const breadcrumbLabelByLocale: Record<Locale, string> = {
		en: 'Pricing',
		fr: 'Tarifs',
		es: 'Precios',
	};
	const markdownLabelByLocale: Record<Locale, string> = {
		en: 'Machine-readable pricing.md',
		fr: 'Tarifs en Markdown',
		es: 'Precios en Markdown',
	};
	const updatedLabelByLocale: Record<Locale, string> = {
		en: 'Updated Dec 2026',
		fr: 'Décembre 2026',
		es: 'Actualizado en dic. de 2026',
	};
	const addressByLocale: Record<Locale, string> = {
		en: address,
		fr: addressFr,
		es: addressEs,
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
</script>

<SeoHead
	title={copy.title}
	description={copy.description}
	{canonical}
	{locale}
	{schemas}
/>

<svelte:head>
	<link
		rel="alternate"
		type="text/markdown"
		href={`${siteConfig.marketingUrl}pricing.md`}
	/>
</svelte:head>

<main id="main">
	<section
		class="surface-lavender w-full px-5 pt-20 pb-16 md:px-10 md:pt-24 md:pb-20"
		aria-labelledby="pricing-heading"
	>
		<div class="mx-auto max-w-[1120px]">
			<div class="mx-auto max-w-[820px] text-center">
				<h1
					id="pricing-heading"
					class="mx-auto mb-5 text-[clamp(42px,5.4vw,72px)] leading-[1.05] font-[560] tracking-[-0.05em] text-balance"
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

			<div class="mt-10 flex justify-center">
				<ToggleGroup.Root
					type="single"
					spacing={1}
					value={period}
					onValueChange={onPeriodChange}
					aria-label={copy.periodLegend}
					class="rounded-full bg-background/90 p-1 shadow-[0_1px_4px_rgba(15,15,16,0.05)]"
				>
					<ToggleGroup.Item
						value="year"
						class="h-10 gap-2 rounded-full px-5 text-sm font-bold data-[state=on]:bg-primary data-[state=on]:text-primary-foreground"
					>
						<span>{copy.periods.year}</span>
						<Badge variant="secondary">{copy.save}</Badge>
					</ToggleGroup.Item>
					<ToggleGroup.Item
						value="month"
						class="h-10 rounded-full px-5 text-sm font-bold data-[state=on]:bg-primary data-[state=on]:text-primary-foreground"
					>
						{copy.periods.month}
					</ToggleGroup.Item>
				</ToggleGroup.Root>
			</div>

			<div class="mt-10 grid gap-5 lg:grid-cols-3">
				{#each plans as plan (plan.key)}
					{@const words = copy.plans[plan.key]}
					<div class="flex">
						<Card.Root
							class={cn(
								'flex w-full flex-col rounded-3xl bg-background shadow-[0_1px_8px_rgba(15,15,16,0.04)]',
								plan.featured && 'shadow-lg ring-1 ring-brand/50',
							)}
							aria-labelledby={`plan-${plan.key}`}
						>
							<Card.Header class="gap-1.5">
								<Card.Title
									id={`plan-${plan.key}`}
									class="text-2xl font-semibold tracking-tight"
								>
									{words.name}
								</Card.Title>
								<Card.Description class="min-h-11 text-sm leading-relaxed">
									{words.summary}
								</Card.Description>
							</Card.Header>

							<Card.Content class="flex flex-1 flex-col gap-5">
								<div class="flex flex-col gap-1">
									<strong
										class="text-5xl leading-none font-semibold tracking-[-0.05em] text-foreground"
									>
										{usd(plan.monthly[period])}
									</strong>
									<span class="min-h-5 text-xs text-muted-foreground">
										{plan.monthly[period] === 0
											? copy.freePrice
											: copy.perMonth(
													period,
													usd(charge(plan.monthly, 'year')),
												)}
									</span>
								</div>

								<div class="flex flex-col gap-2">
									{#if plan.planId}
										<Button
											size="lg"
											href={upgradeUrl(plan.planId[period])}
											class="h-11 w-full rounded-full font-bold"
										>
											{copy.getPlan(words.name)}
										</Button>
										<p
											class="m-0 text-center text-xs leading-relaxed text-muted-foreground"
										>
											{copy.renewal(period, usd(charge(plan.monthly, period)))}
										</p>
									{:else}
										<Button
											size="lg"
											href={links.download}
											class="h-11 w-full rounded-full font-bold"
										>
											{copy.freeButton}
										</Button>
										<p
											class="m-0 text-center text-xs leading-relaxed text-muted-foreground"
										>
											{copy.freeNote}
										</p>
									{/if}
								</div>

								<Separator />

								<ul class="m-0 flex list-none flex-col gap-3 p-0">
									{#each copy.limits(plan, size) as limit (limit)}
										<li class="flex items-start gap-2.5 text-sm leading-snug">
											<CheckIcon class="mt-0.5 size-4 shrink-0 text-brand" />
											<span>{limit}</span>
										</li>
									{/each}
								</ul>

								{#if plan.storageUpgradeMb}
									<div
										class="mt-auto rounded-2xl bg-card p-3.5 text-xs leading-relaxed text-secondary-foreground"
									>
										{copy.addon(
											period,
											usd(plus100.monthly[period]),
											usd(charge(plus100.monthly, 'year')),
										)}
										{' '}
										<a
											class="font-bold text-brand underline underline-offset-4"
											href={upgradeUrl(plus100.planId[period])}
											>{copy.addonLink}</a
										>
										<span class="mt-1 block text-muted-foreground">
											{copy.renewal(
												period,
												usd(charge(plus100.monthly, period)),
											)}
										</span>
									</div>
								{/if}
							</Card.Content>
						</Card.Root>
					</div>
				{/each}
			</div>

			<Card.Root class="mt-7 rounded-3xl bg-background/85">
				<Card.Header>
					<Card.Title class="text-base font-semibold">
						{copy.includedHeading}
					</Card.Title>
				</Card.Header>
				<Card.Content>
					<ul
						class="m-0 grid list-none gap-3 p-0 sm:grid-cols-2 lg:grid-cols-4"
					>
						{#each copy.included as item (item)}
							<li class="flex items-start gap-2 text-sm">
								<CheckIcon class="mt-0.5 size-4 shrink-0 text-brand" />
								<span>{item}</span>
							</li>
						{/each}
					</ul>
				</Card.Content>
			</Card.Root>

			<p
				class="mt-6 mb-0 text-center text-sm leading-relaxed text-muted-foreground"
			>
				{copy.finePrint[0]}<a
					class="font-semibold text-brand underline underline-offset-4"
					href={links.terms}>{copy.finePrint[1]}</a
				>{copy.finePrint[2]}<a
					class="font-semibold text-brand underline underline-offset-4"
					href={links.refunds}>{copy.finePrint[3]}</a
				>{copy.finePrint[4]}
			</p>
		</div>
	</section>

	<section
		class="mx-auto max-w-[1040px] px-6 py-24 md:py-28"
		aria-labelledby="compare-heading"
	>
		<h2
			id="compare-heading"
			class="mb-8 text-[clamp(28px,3.6vw,42px)] leading-[1.1] font-[550] tracking-[-0.04em]"
		>
			{copy.compareHeading}
		</h2>

		<Card.Root class="gap-0 rounded-3xl bg-background py-0">
			<Card.Content class="p-0">
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<Table.Head class="w-[34%]"></Table.Head>
							{#each plans as plan (plan.key)}
								<Table.Head class="font-semibold text-foreground">
									{copy.plans[plan.key].name}
								</Table.Head>
							{/each}
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each comparison as row (row.label)}
							<Table.Row>
								<Table.Cell class="font-medium text-foreground">
									{row.label}
								</Table.Cell>
								{#each row.values as value, index (index)}
									<Table.Cell class="text-muted-foreground">{value}</Table.Cell>
								{/each}
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
			</Card.Content>
		</Card.Root>

		<p class="mt-4 mb-0 text-sm text-muted-foreground">
			{copy.compareNote(period, usd(charge(plus100.monthly, period)))}
			{' · '}
			<a
				class="font-medium text-brand underline underline-offset-4"
				href="/pricing.md">{markdownLabelByLocale[locale]}</a
			>
			{' · '}
			<time datetime={SITE_UPDATED_ISO}>{updatedLabelByLocale[locale]}</time>
		</p>
	</section>

	<section
		class="mx-auto max-w-[1040px] px-6 py-24 md:py-28"
		aria-labelledby="sale-heading"
	>
		<div class="grid gap-10 lg:grid-cols-[0.75fr_1.25fr] lg:items-start">
			<div>
				<h2
					id="sale-heading"
					class="mb-3 text-[clamp(28px,3.4vw,40px)] leading-[1.1] font-[550] tracking-[-0.04em]"
				>
					{copy.saleHeading}
				</h2>
				<p class="m-0 text-base leading-relaxed text-muted-foreground">
					{copy.saleIntro}
				</p>
			</div>

			<div class="flex flex-col gap-5">
				<dl
					class="m-0 flex flex-col divide-y divide-border border-y border-border"
				>
					<div class="grid gap-1 py-4 sm:grid-cols-[170px_1fr] sm:gap-6">
						<dt class="text-sm font-semibold text-foreground">
							{copy.saleSeller}
						</dt>
						<dd class="m-0 text-sm leading-relaxed text-muted-foreground">
							{legal.entity}, {addressByLocale[locale]}.
							{#if legal.phone}{legal.phone} ·{/if}
							<a
								class="font-semibold text-brand underline underline-offset-4"
								href={`mailto:${legal.contactEmail}`}>{legal.contactEmail}</a
							>
						</dd>
					</div>
					{#each copy.sale as item (item.term)}
						<div class="grid gap-1 py-4 sm:grid-cols-[170px_1fr] sm:gap-6">
							<dt class="text-sm font-semibold text-foreground">{item.term}</dt>
							<dd class="m-0 text-sm leading-relaxed text-muted-foreground">
								{item.detail}
							</dd>
						</div>
					{/each}
				</dl>
				<p class="m-0 text-sm">
					<a
						class="font-semibold text-brand underline underline-offset-4"
						href={links.terms}>{copy.saleLink}</a
					>
				</p>
			</div>
		</div>
	</section>

	<section
		class="mx-auto max-w-[1040px] px-6 py-24 md:py-28"
		aria-labelledby="start-heading"
	>
		<div class="grid gap-10 lg:grid-cols-[0.75fr_1.25fr] lg:items-start">
			<div>
				<h2
					id="start-heading"
					class="m-0 text-[clamp(28px,3.4vw,40px)] leading-[1.1] font-[550] tracking-[-0.04em]"
				>
					{copy.startHeading}
				</h2>
			</div>

			<ol class="m-0 flex list-none flex-col gap-4 p-0">
				{#each copy.steps as step (step.title)}
					<li>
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
					</li>
				{/each}
			</ol>
		</div>
	</section>

	<section
		class="mx-auto max-w-[1040px] px-6 py-24 md:py-28"
		aria-labelledby="faq-heading"
	>
		<div class="grid gap-10 lg:grid-cols-[0.72fr_1.28fr] lg:items-start">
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
						href={`mailto:${legal.contactEmail}`}>{legal.contactEmail}</a
					>.
				</p>
			</div>

			<Accordion.Root type="single" value="pfaq-0" class="w-full">
				{#each copy.faqs as faq, index (faq.question)}
					<Accordion.Item value={`pfaq-${index}`}>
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
									href={href(faq.link.target)}>{faq.link.label}</a
								>
							{/if}
						</Accordion.Content>
					</Accordion.Item>
				{/each}
			</Accordion.Root>
		</div>
	</section>
</main>
