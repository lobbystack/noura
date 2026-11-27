<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { siteConfig } from '$lib/site-config';
	import { openCookieSettings } from '$lib/cookie-consent.svelte';
	import { alternates, langTag, localeFromPath } from '$lib/i18n';

	const legal = siteConfig.legal;

	const words = {
		en: {
			tagline: 'The open workspace for humans and AI.',
			product: 'Product',
			download: 'Download',
			pricing: 'Pricing',
			releases: 'Releases',
			security: 'Security',
			support: 'Support',
			issue: 'Report an issue',
			selfHosting: 'Self-hosting',
			legal: 'Legal',
			terms: 'Terms and conditions',
			refunds: 'Refund policy',
			privacy: 'Privacy policy',
			cookies: 'Cookie policy',
			cookieSettings: 'Cookie settings',
			license: 'MIT license',
			language: 'Language',
			free: 'The noura app is free and open source.',
		},
		fr: {
			tagline: 'L’espace de travail ouvert pour les humains et l’IA.',
			product: 'Produit',
			download: 'Télécharger',
			pricing: 'Tarifs',
			releases: 'Versions',
			security: 'Sécurité',
			support: 'Soutien',
			issue: 'Signaler un problème',
			selfHosting: 'Auto-hébergement',
			legal: 'Juridique',
			terms: 'Conditions générales',
			refunds: 'Politique de remboursement',
			privacy: 'Politique de confidentialité',
			cookies: 'Politique relative aux témoins',
			cookieSettings: 'Paramètres des témoins',
			license: 'Licence MIT',
			language: 'Langue',
			free: 'L’application noura est gratuite et libre.',
		},
	};

	const locale = $derived(localeFromPath(page.url.pathname));
	const t = $derived(words[locale]);
	const versions = $derived(alternates(page.url.pathname));
	const links = $derived(
		locale === 'fr'
			? {
					pricing: resolve('/fr/pricing/'),
					terms: resolve('/fr/terms/'),
					refunds: resolve('/fr/terms/#refunds'),
					privacy: resolve('/fr/privacy/'),
					cookies: resolve('/fr/cookies/'),
				}
			: {
					pricing: resolve('/pricing/'),
					terms: resolve('/terms/'),
					refunds: resolve('/terms/#refunds'),
					privacy: resolve('/privacy/'),
					cookies: resolve('/cookies/'),
				},
	);
	/** The other language of this page, or the French pricing page. */
	const otherLanguage = $derived(
		locale === 'fr'
			? {
					href: versions?.en ?? resolve('/'),
					label: 'English',
					lang: langTag.en,
				}
			: {
					href: versions?.fr ?? resolve('/fr/pricing/'),
					label: 'Français',
					lang: langTag.fr,
				},
	);
</script>

<footer>
	<div class="footer-brand">
		<span class="wordmark">noura</span>
		<p>{t.tagline}</p>
	</div>
	<div class="footer-links">
		<nav aria-label={t.product}>
			<p>{t.product}</p>
			<a href={resolve('/#download')}>{t.download}</a>
			<a href={links.pricing}>{t.pricing}</a>
			<a href={siteConfig.githubUrl}>GitHub</a>
			<a href={siteConfig.releasesUrl}>{t.releases}</a>
			<a href={`${siteConfig.githubUrl}/blob/main/SECURITY.md`}>{t.security}</a>
		</nav>
		<nav aria-label={t.support}>
			<p>{t.support}</p>
			<a href={`mailto:${legal.contactEmail}`}>{legal.contactEmail}</a>
			{#if legal.phone}<a href={`tel:${legal.phone}`}>{legal.phone}</a>{/if}
			<a href={`${siteConfig.githubUrl}/issues`}>{t.issue}</a>
			<a href={siteConfig.selfHostingUrl}>{t.selfHosting}</a>
		</nav>
		<nav aria-label={t.legal}>
			<p>{t.legal}</p>
			<a href={links.terms}>{t.terms}</a>
			<a href={links.refunds}>{t.refunds}</a>
			<a href={links.privacy}>{t.privacy}</a>
			<a href={links.cookies}>{t.cookies}</a>
			<button type="button" onclick={openCookieSettings}
				>{t.cookieSettings}</button
			>
			<a href={`${siteConfig.githubUrl}/blob/main/LICENSE`}>{t.license}</a>
		</nav>
		<nav aria-label={t.language}>
			<p>{t.language}</p>
			<a
				href={otherLanguage.href}
				hreflang={otherLanguage.lang}
				lang={otherLanguage.lang}>{otherLanguage.label}</a
			>
		</nav>
	</div>
	<p class="copyright">
		© {new Date().getFullYear()}
		{legal.entity}, {legal.address}. {t.free}
	</p>
</footer>

<style>
	footer {
		margin: 0 24px 24px;
		padding: 48px;
		border-radius: 28px;
		background: #f6f5f8;
		display: grid;
		grid-template-columns: 1fr auto;
		gap: 40px 70px;
	}
	.wordmark {
		display: block;
		font-size: 22px;
		font-weight: 780;
		line-height: 1;
		letter-spacing: -0.045em;
	}
	.footer-brand p {
		margin: 12px 0 0;
		color: #6f6d76;
		font-size: 14px;
	}
	.footer-links {
		display: flex;
		flex-wrap: wrap;
		gap: 40px 64px;
	}
	nav {
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		gap: 12px;
	}
	nav p {
		margin: 0 0 4px;
		color: #86848c;
		font-size: 13px;
		font-weight: 650;
	}
	nav a,
	nav button {
		padding: 0;
		border: 0;
		background: none;
		color: #3c3b41;
		text-decoration: none;
		font-size: 14px;
		font-weight: 620;
		cursor: pointer;
	}
	nav a:hover,
	nav button:hover {
		color: var(--ink);
	}
	.copyright {
		grid-column: 1/-1;
		margin: 0;
		padding-top: 24px;
		border-top: 1px solid #e0dfe4;
		color: #86848c;
		font-size: 13px;
	}
	@media (max-width: 900px) {
		footer {
			margin: 0 10px 10px;
			grid-template-columns: 1fr;
		}
	}
	@media (max-width: 600px) {
		footer {
			padding: 32px 24px;
		}
		.footer-links {
			flex-wrap: wrap;
			gap: 40px 48px;
		}
	}
</style>
