<script lang="ts">
	import { resolve } from '$app/paths';
	import Icon from '$lib/components/Icon.svelte';
	import { siteConfig } from '$lib/site-config';

	type Period = 'year' | 'month';

	const title = 'Pricing · noura';
	const description =
		'The noura app is free. Sync is optional and end-to-end encrypted: Free with 100 MB, Standard from $4 a month, and Plus from $8 a month, in US dollars.';
	const canonical = `${siteConfig.marketingUrl}pricing/`;
	const legal = siteConfig.legal;

	const upgradeUrl = (plan: string) =>
		`${siteConfig.syncUrl}account/upgrade?plan=${plan}`;

	let period = $state<Period>('year');

	const periods: ReadonlyArray<{ id: Period; label: string }> = [
		{ id: 'year', label: 'Yearly' },
		{ id: 'month', label: 'Monthly' },
	];

	const plans: ReadonlyArray<{
		id: string;
		name: string;
		summary: string;
		/** Monthly price in USD for each billing period. */
		price: Record<Period, number>;
		/** Plan IDs the upgrade page takes. Free has none. */
		planId?: Record<Period, string>;
		limits: ReadonlyArray<string>;
		featured?: boolean;
	}> = [
		{
			id: 'free',
			name: 'Free',
			summary: 'Sync one workspace on all your devices.',
			price: { year: 0, month: 0 },
			limits: [
				'1 synced workspace',
				'100 MB of storage',
				'Files up to 5 MB',
				'Up to 4 members per workspace',
			],
		},
		{
			id: 'standard',
			name: 'Standard',
			summary: 'More room for one workspace and a bigger team.',
			price: { year: 4, month: 5 },
			planId: { year: 'standard_year', month: 'standard_month' },
			limits: [
				'1 synced workspace',
				'1 GB of storage',
				'Files up to 5 MB',
				'Up to 20 members per workspace',
			],
		},
		{
			id: 'plus',
			name: 'Plus',
			summary: 'Several workspaces, large files, and room to grow.',
			price: { year: 8, month: 10 },
			planId: { year: 'plus_year', month: 'plus_month' },
			limits: [
				'10 synced workspaces',
				'10 GB of storage, or 100 GB',
				'Files up to 200 MB',
				'Up to 20 members per workspace',
			],
			featured: true,
		},
	];

	/** Plus with 100 GB of storage instead of 10 GB. */
	const plus100: {
		price: Record<Period, number>;
		planId: Record<Period, string>;
	} = {
		price: { year: 16, month: 20 },
		planId: { year: 'plus_100gb_year', month: 'plus_100gb_month' },
	};

	const included = [
		'End-to-end encryption',
		'Unlimited devices',
		'Version history, kept within your storage',
		'Joining other people’s workspaces, free',
	] as const;

	const comparison: ReadonlyArray<{
		label: string;
		values: readonly [string, string, string];
	}> = [
		{ label: 'Billed yearly', values: ['$0', '$48 a year', '$96 a year'] },
		{ label: 'Billed monthly', values: ['$0', '$5 a month', '$10 a month'] },
		{ label: 'Synced workspaces you own', values: ['1', '1', '10'] },
		{ label: 'Storage', values: ['100 MB', '1 GB', '10 GB or 100 GB'] },
		{ label: 'Largest file', values: ['5 MB', '5 MB', '200 MB'] },
		{ label: 'Members per workspace', values: ['4', '20', '20'] },
		{ label: 'Devices', values: ['Unlimited', 'Unlimited', 'Unlimited'] },
		{
			label: 'End-to-end encryption',
			values: ['Included', 'Included', 'Included'],
		},
	];

	const steps = [
		{
			title: 'Install noura',
			body: 'Download the app and open a workspace folder.',
		},
		{
			title: 'Sign in',
			body: 'In Settings > Account, choose Sign in with your browser. A new account starts on Free.',
		},
		{
			title: 'Turn on sync',
			body: 'In Settings > Sync and devices, choose Turn on sync.',
		},
	] as const;

	const faqs: ReadonlyArray<{ question: string; answer: string }> = [
		{
			question: 'Do I need an account?',
			answer:
				'Not for the app. noura works offline with no account. Sync needs a free account: an email address, plus a passkey or email sign-in links.',
		},
		{
			question: 'What counts toward my storage?',
			answer:
				'The encrypted files of the workspaces you own, including their version history. A workspace you join counts toward its owner’s storage, not yours.',
		},
		{
			question: 'Can I share a workspace?',
			answer:
				'Yes. Invite people from the app. Joining someone else’s workspace is free on every plan and uses none of your storage. A Free workspace holds up to 4 members, and a Standard or Plus workspace up to 20.',
		},
		{
			question: 'What happens if I go over my limit?',
			answer:
				'Sync pauses new changes until you free up space or upgrade. Your files stay on your computer, and you can keep working in them.',
		},
		{
			question: 'How do I cancel, and can I get a refund?',
			answer:
				'Cancel any time from your account at sync.noura.app. Your plan runs to the end of the period you paid for, then moves to Free. If you ask within 14 days of a charge, we refund it.',
		},
		{
			question: 'Do prices include tax?',
			answer:
				'Prices are in US dollars, per person. Sales tax or VAT is added at checkout where it applies.',
		},
		{
			question: 'Can I host sync myself?',
			answer:
				'Yes. The sync server is open source under the MIT license, like the app. Run it on your own machine and these plans don’t apply.',
		},
		{
			question: 'Can you read my workspace?',
			answer:
				'No. Your devices encrypt each file before it leaves them, and only your devices and your members’ devices hold the keys. The server stores encrypted data and the details it needs to sync it, such as sizes and who belongs to a workspace.',
		},
	];

	const formatPrice = (amount: number) => `$${amount}`;
</script>

<svelte:head>
	<title>{title}</title>
	<meta name="description" content={description} />
	<link rel="canonical" href={canonical} />
	<meta property="og:title" content={title} />
	<meta property="og:description" content={description} />
	<meta property="og:type" content="website" />
	<meta property="og:site_name" content="noura" />
	<meta property="og:url" content={canonical} />
	<meta property="og:image" content={`${siteConfig.marketingUrl}og.png`} />
	<meta name="twitter:card" content="summary_large_image" />
</svelte:head>

<main id="main">
	<section class="plans-world" aria-labelledby="pricing-heading">
		<div class="intro">
			<p class="kicker">Pricing</p>
			<h1 id="pricing-heading">
				The app is free. <em>Sync is optional.</em>
			</h1>
			<p>
				Use noura offline with no account, at no cost. Add end-to-end encrypted
				sync to keep your workspaces on every device and share them with others.
			</p>
		</div>

		<fieldset class="period">
			<legend class="visually-hidden">Billing period</legend>
			{#each periods as option (option.id)}
				<label class:active={period === option.id}>
					<input
						type="radio"
						name="period"
						value={option.id}
						bind:group={period}
					/>
					<span>{option.label}</span>
					{#if option.id === 'year'}
						<small>Save 20%</small>
					{/if}
				</label>
			{/each}
		</fieldset>

		<div class="plan-grid">
			{#each plans as plan (plan.id)}
				<article
					class={['plan', { featured: plan.featured }]}
					aria-labelledby={`plan-${plan.id}`}
				>
					<h2 id={`plan-${plan.id}`}>{plan.name}</h2>
					<p class="summary">{plan.summary}</p>
					<p class="price">
						<strong>{formatPrice(plan.price[period])}</strong>
						<span>
							{#if plan.price[period] === 0}
								with a free account
							{:else if period === 'year'}
								per month, billed yearly at {formatPrice(plan.price.year * 12)}
							{:else}
								per month, billed monthly
							{/if}
						</span>
					</p>

					{#if plan.planId}
						<a class="pill" href={upgradeUrl(plan.planId[period])}>
							Get {plan.name}
						</a>
					{:else}
						<a class="pill" href={resolve('/#download')}>
							Download and turn on sync
						</a>
					{/if}

					<ul>
						{#each plan.limits as limit (limit)}
							<li><Icon name="check" size={16} />{limit}</li>
						{/each}
					</ul>

					{#if plan.id === 'plus'}
						<p class="addon">
							Plus with 100 GB: {formatPrice(plus100.price[period])} per month,
							{period === 'year'
								? `billed yearly at ${formatPrice(plus100.price.year * 12)}`
								: 'billed monthly'}.
							<a href={upgradeUrl(plus100.planId[period])}>Get 100 GB</a>
						</p>
					{/if}
				</article>
			{/each}
		</div>

		<div class="included">
			<h2>Every plan includes</h2>
			<ul>
				{#each included as item (item)}
					<li><Icon name="check" size={16} />{item}</li>
				{/each}
			</ul>
		</div>

		<p class="fine-print">
			Prices in US dollars, per person. Sales tax or VAT is added at checkout
			where it applies. Read the <a href={resolve('/terms/#subscriptions')}
				>subscription terms</a
			>
			and the <a href={resolve('/terms/#refunds')}>refund policy</a>.
		</p>
	</section>

	<section class="compare" aria-labelledby="compare-heading">
		<h2 id="compare-heading">Compare plans</h2>
		<div class="table-wrap">
			<table>
				<thead>
					<tr>
						<td></td>
						{#each plans as plan (plan.id)}
							<th scope="col">{plan.name}</th>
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
			Plus with 100 GB costs {period === 'year'
				? `${formatPrice(plus100.price.year * 12)} a year`
				: `${formatPrice(plus100.price.month)} a month`}. Storage counts only
			for the workspaces you own.
		</p>
	</section>

	<section class="start" aria-labelledby="start-heading">
		<div>
			<p class="kicker">Start syncing</p>
			<h2 id="start-heading">Three steps in the app.</h2>
		</div>
		<ol>
			{#each steps as step, index (step.title)}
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
			<p class="kicker">FAQ</p>
			<h2 id="faq-heading">Questions about sync.</h2>
			<p class="faq-more">
				Something else? Email <a href={`mailto:${legal.contactEmail}`}
					>{legal.contactEmail}</a
				>.
			</p>
		</div>
		<div class="faq-list">
			{#each faqs as faq, index (faq.question)}
				<details open={index === 0}>
					<summary>{faq.question}<span aria-hidden="true">+</span></summary>
					<p>
						{faq.answer}
						{#if faq.question.startsWith('How do I cancel')}
							<a href={resolve('/terms/#refunds')}>Refund policy</a>
						{:else if faq.question.startsWith('Can I host')}
							<a href={siteConfig.selfHostingUrl}>Self-hosting guide</a>
						{:else if faq.question.startsWith('Can you read')}
							<a href={resolve('/privacy/')}>Privacy policy</a>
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
		padding: 0 22px;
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
	.start,
	.faq {
		max-width: 1120px;
		margin: 0 auto;
		padding: 120px 48px 0;
	}
	.compare h2,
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
		.start,
		.faq {
			padding: 88px 20px 0;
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
