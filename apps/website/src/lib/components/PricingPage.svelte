<script lang="ts">
	import Icon from '$lib/components/Icon.svelte';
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
	import { address, addressFr } from '$lib/legal-address';
	import { langTag } from '$lib/i18n';
	import { siteConfig } from '$lib/site-config';
	import { faqPage, ids, jsonLd } from '$lib/structured-data';

	let {
		locale,
		copy,
		links,
		canonical,
	}: {
		locale: Locale;
		copy: PricingCopy;
		/** Resolved site links in this page's language. */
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

	const structuredData = $derived(
		jsonLd({
			'@context': 'https://schema.org',
			'@graph': [
				{
					'@type': 'WebPage',
					url: canonical,
					name: copy.title,
					description: copy.description,
					inLanguage: langTag[locale],
					isPartOf: { '@id': ids.website },
					about: { '@id': ids.app },
				},
				faqPage(copy.faqs, langTag[locale]),
			],
		}),
	);

	let period = $state<Period>('year');
	const periods: ReadonlyArray<Period> = ['year', 'month'];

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
</script>

<svelte:head>
	<title>{copy.title}</title>
	<meta name="description" content={copy.description} />
	<link rel="canonical" href={canonical} />
	<meta property="og:title" content={copy.title} />
	<meta property="og:description" content={copy.description} />
	<meta property="og:type" content="website" />
	<meta property="og:site_name" content="noura" />
	<meta property="og:url" content={canonical} />
	<meta property="og:image" content={`${siteConfig.marketingUrl}og.png`} />
	<meta name="twitter:card" content="summary_large_image" />
	<link
		rel="alternate"
		type="text/markdown"
		hreflang="en"
		href={`${siteConfig.marketingUrl}pricing.md`}
	/>
	{@html structuredData}
</svelte:head>

<main id="main">
	<section class="plans-world" aria-labelledby="pricing-heading">
		<div class="intro">
			<p class="kicker">{copy.kicker}</p>
			<h1 id="pricing-heading">
				{copy.heading[0]} <em>{copy.heading[1]}</em>
			</h1>
			<p>{copy.intro}</p>
		</div>

		<fieldset class="period">
			<legend class="visually-hidden">{copy.periodLegend}</legend>
			{#each periods as option (option)}
				<label class:active={period === option}>
					<input
						type="radio"
						name="period"
						value={option}
						bind:group={period}
					/>
					<span>{copy.periods[option]}</span>
					{#if option === 'year'}
						<small>{copy.save}</small>
					{/if}
				</label>
			{/each}
		</fieldset>

		<div class="plan-grid">
			{#each plans as plan (plan.key)}
				{@const words = copy.plans[plan.key]}
				<article
					class={['plan', { featured: plan.featured }]}
					aria-labelledby={`plan-${plan.key}`}
				>
					<h2 id={`plan-${plan.key}`}>{words.name}</h2>
					<p class="summary">{words.summary}</p>
					<p class="price">
						<strong>{usd(plan.monthly[period])}</strong>
						<span>
							{plan.monthly[period] === 0
								? copy.freePrice
								: copy.perMonth(period, usd(charge(plan.monthly, 'year')))}
						</span>
					</p>

					{#if plan.planId}
						<a class="pill" href={upgradeUrl(plan.planId[period])}>
							{copy.getPlan(words.name)}
						</a>
						<p class="renewal">
							{copy.renewal(period, usd(charge(plan.monthly, period)))}
						</p>
					{:else}
						<a class="pill" href={links.download}>{copy.freeButton}</a>
						<p class="renewal">{copy.freeNote}</p>
					{/if}

					<ul>
						{#each copy.limits(plan, size) as limit (limit)}
							<li><Icon name="check" size={16} />{limit}</li>
						{/each}
					</ul>

					{#if plan.storageUpgradeMb}
						<p class="addon">
							{copy.addon(
								period,
								usd(plus100.monthly[period]),
								usd(charge(plus100.monthly, 'year')),
							)}
							<a href={upgradeUrl(plus100.planId[period])}>{copy.addonLink}</a>
							<span class="addon-renewal">
								{copy.renewal(period, usd(charge(plus100.monthly, period)))}
							</span>
						</p>
					{/if}
				</article>
			{/each}
		</div>

		<div class="included">
			<h2>{copy.includedHeading}</h2>
			<ul>
				{#each copy.included as item (item)}
					<li><Icon name="check" size={16} />{item}</li>
				{/each}
			</ul>
		</div>

		<p class="fine-print">
			{copy.finePrint[0]}<a href={links.terms}>{copy.finePrint[1]}</a>{copy
				.finePrint[2]}<a href={links.refunds}>{copy.finePrint[3]}</a>{copy
				.finePrint[4]}
		</p>
	</section>

	<section class="compare" aria-labelledby="compare-heading">
		<h2 id="compare-heading">{copy.compareHeading}</h2>
		<div class="table-wrap">
			<table>
				<thead>
					<tr>
						<td></td>
						{#each plans as plan (plan.key)}
							<th scope="col">{copy.plans[plan.key].name}</th>
						{/each}
					</tr>
				</thead>
				<tbody>
					{#each comparison as row (row.label)}
						<tr>
							<th scope="row">{row.label}</th>
							{#each row.values as value, index (index)}
								<td>{value}</td>
							{/each}
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
		<p class="table-note">
			{copy.compareNote(period, usd(charge(plus100.monthly, period)))}
		</p>
	</section>

	<section class="sale" aria-labelledby="sale-heading">
		<div>
			<h2 id="sale-heading">{copy.saleHeading}</h2>
			<p class="sale-intro">{copy.saleIntro}</p>
		</div>
		<div>
			<dl>
				<div>
					<dt>{copy.saleSeller}</dt>
					<dd>
						{legal.entity}, {locale === 'fr' ? addressFr : address}.
						{#if legal.phone}{legal.phone} ·{/if}
						<a href={`mailto:${legal.contactEmail}`}>{legal.contactEmail}</a>
					</dd>
				</div>
				{#each copy.sale as item (item.term)}
					<div>
						<dt>{item.term}</dt>
						<dd>{item.detail}</dd>
					</div>
				{/each}
			</dl>
			<p class="sale-link"><a href={links.terms}>{copy.saleLink}</a></p>
		</div>
	</section>

	<section class="start" aria-labelledby="start-heading">
		<div>
			<p class="kicker">{copy.startKicker}</p>
			<h2 id="start-heading">{copy.startHeading}</h2>
		</div>
		<ol>
			{#each copy.steps as step, index (step.title)}
				<li>
					<span>0{index + 1}</span>
					<div>
						<h3>{step.title}</h3>
						<p>{step.body}</p>
					</div>
				</li>
			{/each}
		</ol>
	</section>

	<section class="faq" aria-labelledby="faq-heading">
		<div>
			<p class="kicker">{copy.faqKicker}</p>
			<h2 id="faq-heading">{copy.faqHeading}</h2>
			<p class="faq-more">
				{copy.faqMore}
				<a href={`mailto:${legal.contactEmail}`}>{legal.contactEmail}</a>.
			</p>
		</div>
		<div class="faq-list">
			{#each copy.faqs as faq, index (faq.question)}
				<details open={index === 0}>
					<summary>{faq.question}<span aria-hidden="true">+</span></summary>
					<p>
						{faq.answer}
						{#if faq.link}
							<a href={href(faq.link.target)}>{faq.link.label}</a>
						{/if}
					</p>
				</details>
			{/each}
		</div>
	</section>
</main>

<style>
	h1,
	h2,
	h3,
	p {
		margin-top: 0;
	}
	em {
		font-style: normal;
		background: linear-gradient(134deg, #7d7af0 0%, #5d5ad6 50%, #8f8cff 100%);
		background-clip: text;
		-webkit-background-clip: text;
		color: transparent;
	}
	.kicker {
		margin: 0 0 16px;
		color: #6663d8;
		font-size: 14px;
		font-weight: 720;
	}
	.visually-hidden {
		position: absolute;
		width: 1px;
		height: 1px;
		overflow: hidden;
		clip: rect(0 0 0 0);
		white-space: nowrap;
	}

	/* Plans */
	.plans-world {
		margin: 0 24px;
		padding: 104px 48px 72px;
		border-radius: 32px;
		background:
			radial-gradient(
				ellipse 60% 38% at 50% 62%,
				rgba(147, 145, 254, 0.34),
				transparent 70%
			),
			linear-gradient(180deg, #fff 4%, #f2f0ff 48%, #e6e4ff 100%);
	}
	.intro {
		max-width: 820px;
		margin: 0 auto;
		text-align: center;
	}
	h1 {
		margin: 0 auto 20px;
		font-size: clamp(42px, 5.4vw, 72px);
		line-height: 1.05;
		letter-spacing: -0.05em;
		font-weight: 560;
		text-wrap: balance;
	}
	.intro > p:last-child {
		max-width: 600px;
		margin: 0 auto;
		color: #5f5d68;
		font-size: 18px;
		line-height: 1.6;
		text-wrap: pretty;
	}

	.period {
		display: flex;
		width: fit-content;
		margin: 44px auto 0;
		padding: 4px;
		border: 0;
		border-radius: 999px;
		background: rgba(255, 255, 255, 0.8);
		box-shadow: inset 0 0 0 1px rgba(15, 15, 16, 0.08);
	}
	.period label {
		position: relative;
		display: inline-flex;
		min-height: 40px;
		align-items: center;
		gap: 8px;
		padding: 0 20px;
		border-radius: 999px;
		color: #4b4a52;
		font-size: 14px;
		font-weight: 700;
		cursor: pointer;
		transition:
			background 180ms ease,
			color 180ms ease;
	}
	.period label.active {
		background: var(--ink);
		color: white;
	}
	.period input {
		position: absolute;
		inset: 0;
		margin: 0;
		opacity: 0;
		cursor: pointer;
	}
	.period label:has(input:focus-visible) {
		outline: 2px solid var(--lavender);
		outline-offset: 2px;
	}
	.period small {
		padding: 2px 8px;
		border-radius: 999px;
		background: rgba(147, 145, 254, 0.2);
		color: #4f4cc4;
		font-size: 12px;
		font-weight: 700;
	}
	.period label.active small {
		background: rgba(147, 145, 254, 0.32);
		color: #e5e5ff;
	}

	.plan-grid {
		display: grid;
		grid-template-columns: repeat(3, minmax(0, 1fr));
		gap: 20px;
		max-width: 1120px;
		margin: 40px auto 0;
	}
	.plan {
		display: flex;
		flex-direction: column;
		padding: 32px 30px 30px;
		border-radius: 24px;
		background: white;
		box-shadow:
			0 0 0 1px rgba(15, 15, 16, 0.06),
			0 24px 60px -32px rgba(83, 73, 145, 0.35);
	}
	.plan.featured {
		background:
			radial-gradient(
				circle at 85% 0%,
				rgba(147, 145, 254, 0.3),
				transparent 50%
			),
			linear-gradient(180deg, #121114, #1c1725);
		color: var(--chalk);
		box-shadow: 0 30px 70px -30px rgba(28, 23, 37, 0.7);
	}
	.plan h2 {
		margin: 0 0 6px;
		font-size: 24px;
		letter-spacing: -0.03em;
		font-weight: 650;
	}
	.summary {
		min-height: 48px;
		margin: 0;
		color: #6f6d76;
		font-size: 15px;
		line-height: 1.55;
	}
	.featured .summary {
		color: #aaa7af;
	}
	.price {
		display: flex;
		flex-direction: column;
		gap: 4px;
		margin: 24px 0 24px;
	}
	.price strong {
		font-size: 52px;
		line-height: 1;
		letter-spacing: -0.05em;
		font-weight: 600;
	}
	.price span {
		min-height: 21px;
		color: #6f6d76;
		font-size: 14px;
	}
	.featured .price span {
		color: #aaa7af;
	}
	.pill {
		display: inline-flex;
		min-height: 46px;
		align-items: center;
		justify-content: center;
		padding: 10px 22px;
		line-height: 1.3;
		border-radius: 999px;
		background: var(--ink);
		color: white;
		text-align: center;
		text-decoration: none;
		font-size: 15px;
		font-weight: 700;
		transition: transform 180ms ease;
	}
	.pill:hover {
		transform: translateY(-2px);
	}
	.featured .pill {
		background: #f6f7f4;
		color: #111114;
	}
	.renewal {
		margin: 10px 0 0;
		color: #6f6d76;
		font-size: 13px;
		line-height: 1.45;
		text-align: center;
	}
	.featured .renewal {
		color: #aaa7af;
	}
	.addon-renewal {
		display: block;
		margin-top: 4px;
		color: #aaa7af;
		font-size: 13px;
	}
	.plan ul,
	.included ul {
		margin: 0;
		padding: 0;
		list-style: none;
	}
	.plan ul {
		display: grid;
		gap: 12px;
		margin-top: 28px;
		padding-top: 24px;
		border-top: 1px solid var(--line);
	}
	.featured ul {
		border-top-color: rgba(255, 255, 255, 0.1);
	}
	.plan li,
	.included li {
		display: flex;
		gap: 10px;
		font-size: 15px;
		line-height: 1.45;
	}
	.plan li :global(svg),
	.included li :global(svg) {
		margin-top: 2px;
		color: #6663d8;
	}
	.featured li :global(svg) {
		color: var(--lavender);
	}
	.addon {
		margin: 24px 0 0;
		padding: 14px 16px;
		border-radius: 14px;
		background: rgba(255, 255, 255, 0.06);
		color: #d7d6ff;
		font-size: 14px;
		line-height: 1.5;
	}
	.addon a {
		color: #c4c2ff;
		font-weight: 650;
	}

	.included {
		max-width: 1120px;
		margin: 28px auto 0;
		padding: 24px 30px;
		border-radius: 24px;
		background: rgba(255, 255, 255, 0.7);
		box-shadow: inset 0 0 0 1px rgba(15, 15, 16, 0.06);
	}
	.included h2 {
		margin: 0 0 14px;
		font-size: 16px;
		font-weight: 700;
	}
	.included ul {
		display: grid;
		grid-template-columns: repeat(4, auto);
		justify-content: space-between;
		gap: 12px 24px;
	}
	.fine-print {
		max-width: 1120px;
		margin: 24px auto 0;
		color: #5f5d68;
		font-size: 14px;
		line-height: 1.55;
		text-align: center;
	}
	.fine-print a {
		color: #4f4cc4;
	}

	/* Content sections */
	.compare,
	.sale,
	.start,
	.faq {
		max-width: 1120px;
		margin: 0 auto;
		padding: 120px 48px 0;
	}
	.compare h2,
	.sale h2,
	.start h2,
	.faq h2 {
		margin: 0;
		font-size: clamp(34px, 4vw, 52px);
		line-height: 1.07;
		letter-spacing: -0.045em;
		font-weight: 560;
		text-wrap: balance;
	}
	.table-wrap {
		margin-top: 40px;
		overflow-x: auto;
	}
	table {
		width: 100%;
		border-collapse: collapse;
		font-size: 15px;
	}
	th,
	td {
		padding: 16px 12px;
		border-bottom: 1px solid var(--line);
		text-align: left;
		vertical-align: top;
	}
	thead th {
		font-size: 16px;
		font-weight: 700;
	}
	tbody th {
		width: 34%;
		color: #4b4a52;
		font-weight: 620;
	}
	tbody td {
		color: #121214;
		font-weight: 560;
	}
	.table-note {
		margin: 18px 0 0;
		color: #6f6d76;
		font-size: 14px;
	}

	.sale {
		display: grid;
		grid-template-columns: 0.8fr 1.2fr;
		gap: 64px;
	}
	.sale-intro {
		margin: 20px 0 0;
		color: #6f6d76;
		font-size: 15px;
		line-height: 1.55;
	}
	dl {
		margin: 0;
		border-top: 1px solid var(--line);
	}
	dl > div {
		display: grid;
		grid-template-columns: 170px 1fr;
		gap: 4px 24px;
		padding: 16px 0;
		border-bottom: 1px solid var(--line);
	}
	dt {
		font-size: 15px;
		font-weight: 700;
	}
	dd {
		margin: 0;
		color: #5f5d68;
		font-size: 15px;
		line-height: 1.6;
	}
	dd a,
	.sale-link a {
		color: #4f4cc4;
		font-weight: 650;
	}
	.sale-link {
		margin: 18px 0 0;
		font-size: 15px;
	}

	.start {
		display: grid;
		grid-template-columns: 0.8fr 1.2fr;
		gap: 64px;
	}
	.start ol {
		margin: 0;
		padding: 0;
		list-style: none;
		border-top: 1px solid var(--line);
	}
	.start li {
		display: grid;
		grid-template-columns: 40px 1fr;
		padding: 20px 0;
		border-bottom: 1px solid var(--line);
	}
	.start li > span {
		padding-top: 3px;
		color: #6663d8;
		font-size: 13px;
		font-weight: 780;
	}
	.start h3 {
		margin: 0 0 4px;
		font-size: 18px;
		letter-spacing: -0.02em;
	}
	.start li p {
		margin: 0;
		color: #6f6d76;
		font-size: 15px;
		line-height: 1.55;
	}

	.faq {
		display: grid;
		grid-template-columns: 0.75fr 1.25fr;
		gap: 64px;
		padding-bottom: 140px;
	}
	.faq-more {
		margin: 20px 0 0;
		color: #6f6d76;
		font-size: 15px;
	}
	.faq-more a,
	details a {
		color: #4f4cc4;
		font-weight: 650;
	}
	.faq-list {
		border-top: 1px solid var(--line);
	}
	details {
		border-bottom: 1px solid var(--line);
		padding: 0 4px;
	}
	summary {
		min-height: 68px;
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 20px;
		cursor: pointer;
		list-style: none;
		font-size: 17px;
		font-weight: 650;
	}
	summary::-webkit-details-marker {
		display: none;
	}
	summary span {
		color: var(--lavender);
		font-size: 24px;
		font-weight: 400;
		transition: transform 180ms ease;
	}
	details[open] summary span {
		transform: rotate(45deg);
	}
	details p {
		max-width: 660px;
		margin: -4px 38px 24px 0;
		color: #5f5d68;
		font-size: 16px;
		line-height: 1.65;
	}

	/* Responsive */
	@media (max-width: 1000px) {
		.included ul {
			grid-template-columns: repeat(2, auto);
			justify-content: start;
		}
	}
	@media (max-width: 900px) {
		.plans-world {
			margin: 0 10px;
			padding: 80px 24px 56px;
			border-radius: 24px;
		}
		.plan-grid {
			grid-template-columns: 1fr;
			max-width: 520px;
		}
		.summary {
			min-height: 0;
		}
		.included {
			max-width: 520px;
		}
		.sale,
		.start,
		.faq {
			grid-template-columns: 1fr;
			gap: 32px;
		}
	}
	@media (max-width: 600px) {
		.plans-world {
			padding: 56px 16px 40px;
		}
		.intro > p:last-child {
			font-size: 16px;
		}
		.period {
			margin-top: 32px;
		}
		.period label {
			padding: 0 16px;
		}
		.plan {
			padding: 28px 22px 24px;
		}
		.included {
			padding: 22px;
		}
		.included ul {
			grid-template-columns: 1fr;
		}
		.compare,
		.sale,
		.start,
		.faq {
			padding: 88px 20px 0;
		}
		dl > div {
			grid-template-columns: 1fr;
		}
		.faq {
			padding-bottom: 100px;
		}
		table {
			font-size: 14px;
		}
		th,
		td {
			padding: 12px 8px;
		}
		thead th {
			font-size: 14px;
		}
		tbody th {
			width: 36%;
		}
		summary {
			font-size: 16px;
		}
	}
</style>
