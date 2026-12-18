<script lang="ts">
	import { asset, resolve } from '$app/paths';
	import { page } from '$app/state';
	import { Separator } from '$lib/components/ui/separator';
	import { siteConfig } from '$lib/site-config';
	import { alternates, langTag, localeFromPath } from '$lib/i18n';

	const legal = siteConfig.legal;

	const words = {
		en: {
			tagline: 'The open workspace for humans and AI.',
			product: 'Product',
			overview: 'Features',
			solutions: 'Solutions',
			download: 'Download',
			pricing: 'Pricing',
			blog: 'Blog',
			about: 'About',
			docs: 'Documentation',
			releases: 'Releases',
			security: 'Security',
			support: 'Support',
			account: 'Account',
			issue: 'Report an issue',
			selfHosting: 'Self-hosting',
			legal: 'Legal',
			terms: 'Terms and conditions',
			refunds: 'Refund policy',
			privacy: 'Privacy policy',
			cookies: 'Cookie policy',
			license: 'MIT license',
			language: 'Language',
			free: 'The Noura app is free and open source.',
		},
		fr: {
			tagline: 'L’espace de travail ouvert pour les humains et l’IA.',
			product: 'Produit',
			overview: 'Fonctionnalités',
			solutions: 'Solutions',
			download: 'Télécharger',
			pricing: 'Tarifs',
			blog: 'Blogue',
			about: 'À propos',
			docs: 'Documentation',
			releases: 'Versions',
			security: 'Sécurité',
			support: 'Soutien',
			account: 'Compte',
			issue: 'Signaler un problème',
			selfHosting: 'Auto-hébergement',
			legal: 'Juridique',
			terms: 'Conditions générales',
			refunds: 'Politique de remboursement',
			privacy: 'Politique de confidentialité',
			cookies: 'Politique relative aux témoins',
			license: 'Licence MIT',
			language: 'Langue',
			free: 'L’application Noura est gratuite et libre.',
		},
	};

	const locale = $derived(localeFromPath(page.url.pathname));
	const t = $derived(words[locale]);
	const versions = $derived(alternates(page.url.pathname));
	const links = $derived(
		locale === 'fr'
			? {
					product: resolve('/fr/product/'),
					solutions: resolve('/fr/solutions/'),
					pricing: resolve('/fr/pricing/'),
					blog: resolve('/fr/blog/'),
					about: resolve('/fr/about/'),
					docs: resolve('/docs/'),
					selfHosting: page.data.docsLinks?.selfHosting ?? resolve('/docs/'),
					terms: resolve('/fr/terms/'),
					refunds: resolve('/fr/terms/#refunds'),
					privacy: resolve('/fr/privacy/'),
					cookies: resolve('/fr/cookies/'),
				}
			: {
					product: resolve('/product/'),
					solutions: resolve('/solutions/'),
					pricing: resolve('/pricing/'),
					blog: resolve('/blog/'),
					about: resolve('/about/'),
					docs: resolve('/docs/'),
					selfHosting: page.data.docsLinks?.selfHosting ?? resolve('/docs/'),
					terms: resolve('/terms/'),
					refunds: resolve('/terms/#refunds'),
					privacy: resolve('/privacy/'),
					cookies: resolve('/cookies/'),
				},
	);
	const otherLanguage = $derived(
		locale === 'fr'
			? {
					href: versions?.en ?? resolve('/'),
					label: 'English',
					lang: langTag.en,
				}
			: {
					href: versions?.fr ?? resolve('/fr/'),
					label: 'Français',
					lang: langTag.fr,
				},
	);
</script>

<footer class="w-full border-t border-border bg-card">
	<div class="mx-auto max-w-[1040px] px-6 py-12 md:py-16">
		<div class="grid gap-10 lg:grid-cols-[1fr_auto] lg:gap-x-16">
			<div class="flex flex-col gap-3">
				<span
					class="inline-flex items-center gap-0 text-[22px] leading-none font-extrabold tracking-[-0.045em] text-foreground"
				>
					<img
						src={asset('/logo.png')}
						alt=""
						width="44"
						height="44"
						class="-ml-1.5 size-11 shrink-0 translate-y-[0.5px]"
						aria-hidden="true"
					/>
					<span>Noura</span>
				</span>
				<p class="m-0 text-sm text-muted-foreground">{t.tagline}</p>
			</div>

			<div class="flex flex-wrap gap-x-12 gap-y-10 lg:gap-x-16">
				<nav class="flex flex-col items-start gap-2.5" aria-label={t.product}>
					<p class="m-0 mb-1 text-xs font-semibold text-muted-foreground">
						{t.product}
					</p>
					<a
						class="text-sm font-semibold text-foreground/80 no-underline hover:text-foreground"
						href={links.product}>{t.overview}</a
					>
					<a
						class="text-sm font-semibold text-foreground/80 no-underline hover:text-foreground"
						href={links.solutions}>{t.solutions}</a
					>
					<a
						class="text-sm font-semibold text-foreground/80 no-underline hover:text-foreground"
						href={links.pricing}>{t.pricing}</a
					>
					<a
						class="text-sm font-semibold text-foreground/80 no-underline hover:text-foreground"
						href={links.blog}>{t.blog}</a
					>
					<a
						class="text-sm font-semibold text-foreground/80 no-underline hover:text-foreground"
						href={links.about}>{t.about}</a
					>
					<a
						class="text-sm font-semibold text-foreground/80 no-underline hover:text-foreground"
						href={links.docs}>{t.docs}</a
					>
					<a
						class="text-sm font-semibold text-foreground/80 no-underline hover:text-foreground"
						href={locale === 'fr'
							? resolve('/fr/#download')
							: resolve('/#download')}>{t.download}</a
					>
					<a
						class="text-sm font-semibold text-foreground/80 no-underline hover:text-foreground"
						href={siteConfig.githubUrl}>GitHub</a
					>
					<a
						class="text-sm font-semibold text-foreground/80 no-underline hover:text-foreground"
						href={siteConfig.releasesUrl}>{t.releases}</a
					>
					<a
						class="text-sm font-semibold text-foreground/80 no-underline hover:text-foreground"
						href={`${siteConfig.githubUrl}/blob/main/SECURITY.md`}
						>{t.security}</a
					>
				</nav>

				<nav class="flex flex-col items-start gap-2.5" aria-label={t.support}>
					<p class="m-0 mb-1 text-xs font-semibold text-muted-foreground">
						{t.support}
					</p>
					<a
						class="text-sm font-semibold text-foreground/80 no-underline hover:text-foreground"
						href={siteConfig.accountUrl}>{t.account}</a
					>
					<a
						class="text-sm font-semibold text-foreground/80 no-underline hover:text-foreground"
						href={`mailto:${legal.contactEmail}`}>{legal.contactEmail}</a
					>
					{#if legal.phone}
						<a
							class="text-sm font-semibold text-foreground/80 no-underline hover:text-foreground"
							href={`tel:${legal.phone}`}>{legal.phone}</a
						>
					{/if}
					<a
						class="text-sm font-semibold text-foreground/80 no-underline hover:text-foreground"
						href={`${siteConfig.githubUrl}/issues`}>{t.issue}</a
					>
					<a
						class="text-sm font-semibold text-foreground/80 no-underline hover:text-foreground"
						href={links.selfHosting}>{t.selfHosting}</a
					>
				</nav>

				<nav class="flex flex-col items-start gap-2.5" aria-label={t.legal}>
					<p class="m-0 mb-1 text-xs font-semibold text-muted-foreground">
						{t.legal}
					</p>
					<a
						class="text-sm font-semibold text-foreground/80 no-underline hover:text-foreground"
						href={links.terms}>{t.terms}</a
					>
					<a
						class="text-sm font-semibold text-foreground/80 no-underline hover:text-foreground"
						href={links.refunds}>{t.refunds}</a
					>
					<a
						class="text-sm font-semibold text-foreground/80 no-underline hover:text-foreground"
						href={links.privacy}>{t.privacy}</a
					>
					<a
						class="text-sm font-semibold text-foreground/80 no-underline hover:text-foreground"
						href={links.cookies}>{t.cookies}</a
					>
					<a
						class="text-sm font-semibold text-foreground/80 no-underline hover:text-foreground"
						href={`${siteConfig.githubUrl}/blob/main/LICENSE`}>{t.license}</a
					>
				</nav>

				<nav class="flex flex-col items-start gap-2.5" aria-label={t.language}>
					<p class="m-0 mb-1 text-xs font-semibold text-muted-foreground">
						{t.language}
					</p>
					<a
						class="text-sm font-semibold text-foreground/80 no-underline hover:text-foreground"
						href={otherLanguage.href}
						hreflang={otherLanguage.lang}
						lang={otherLanguage.lang}>{otherLanguage.label}</a
					>
				</nav>
			</div>
		</div>

		<Separator class="my-8" />

		<p class="m-0 text-xs text-muted-foreground">
			© {new Date().getFullYear()}
			{legal.entity}, {legal.region}. {t.free}
		</p>
	</div>
</footer>
