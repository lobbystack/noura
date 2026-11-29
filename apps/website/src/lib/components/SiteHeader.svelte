<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import Icon from './Icon.svelte';
	import { alternates, langTag, localeFromPath } from '$lib/i18n';
	import { siteConfig } from '$lib/site-config';

	const words = {
		en: {
			skip: 'Skip to content',
			home: 'noura home',
			nav: 'Primary navigation',
			pricing: 'Pricing',
			github: 'noura on GitHub',
			download: 'Download',
		},
		fr: {
			skip: 'Aller au contenu',
			home: 'Accueil de noura',
			nav: 'Navigation principale',
			pricing: 'Tarifs',
			github: 'noura sur GitHub',
			download: 'Télécharger',
		},
	};

	const locale = $derived(localeFromPath(page.url.pathname));
	const t = $derived(words[locale]);
	const versions = $derived(alternates(page.url.pathname));
	const pricing = $derived(
		locale === 'fr' ? resolve('/fr/pricing/') : resolve('/pricing/'),
	);
</script>

<a class="skip-link" href="#main">{t.skip}</a>

<header class="site-header">
	<div class="header-inner">
		<a class="brand" href={resolve('/')} aria-label={t.home}>noura</a>
		<nav aria-label={t.nav}>
			{#if versions}
				{#if locale === 'fr'}
					<a
						class="nav-link lang-link"
						href={versions.en}
						hreflang={langTag.en}
						lang={langTag.en}
						aria-label="English"
						><span class="wide">English</span><span class="narrow">EN</span></a
					>
				{:else}
					<a
						class="nav-link lang-link"
						href={versions.fr}
						hreflang={langTag.fr}
						lang={langTag.fr}
						aria-label="Français"
						><span class="wide">Français</span><span class="narrow">FR</span></a
					>
				{/if}
			{/if}
			<a class="nav-link" href={pricing}>{t.pricing}</a>
			<a class="nav-icon" href={siteConfig.githubUrl} aria-label={t.github}>
				<Icon name="github" size={22} />
			</a>
			<a class="download" href={resolve('/#download')}>{t.download}</a>
		</nav>
	</div>
</header>

<style>
	.skip-link {
		position: absolute;
		left: 16px;
		top: -60px;
		z-index: 100;
		padding: 10px 16px;
		border-radius: 999px;
		background: var(--ink);
		color: white;
		text-decoration: none;
	}
	.skip-link:focus {
		top: 12px;
	}
	.site-header {
		position: sticky;
		top: 0;
		z-index: 50;
		background: rgba(255, 255, 255, 0.82);
		backdrop-filter: saturate(1.4) blur(14px);
		-webkit-backdrop-filter: saturate(1.4) blur(14px);
	}
	.header-inner {
		height: 72px;
		display: flex;
		align-items: center;
		justify-content: space-between;
		max-width: 1440px;
		margin: 0 auto;
		padding: 0 32px;
	}
	.brand {
		text-decoration: none;
		font-size: 22px;
		font-weight: 780;
		line-height: 1;
		letter-spacing: -0.045em;
	}
	nav {
		display: flex;
		align-items: center;
		gap: 12px;
	}
	.nav-link {
		display: inline-flex;
		min-height: 40px;
		align-items: center;
		padding: 0 14px;
		border-radius: 999px;
		color: #3c3b41;
		text-decoration: none;
		font-size: 14px;
		font-weight: 700;
		transition:
			color 180ms ease,
			background 180ms ease;
	}
	.nav-link:hover {
		background: rgba(15, 15, 16, 0.06);
		color: var(--ink);
	}
	.narrow {
		display: none;
	}
	.nav-icon {
		display: grid;
		width: 40px;
		height: 40px;
		place-items: center;
		border-radius: 999px;
		color: #3c3b41;
		transition:
			color 180ms ease,
			background 180ms ease;
	}
	.nav-icon:hover {
		background: rgba(15, 15, 16, 0.06);
		color: var(--ink);
	}
	.download {
		display: inline-flex;
		min-height: 40px;
		align-items: center;
		padding: 0 20px;
		border-radius: 999px;
		background: var(--ink);
		color: white;
		text-decoration: none;
		font-size: 14px;
		font-weight: 700;
		transition: transform 180ms ease;
	}
	.download:hover {
		transform: translateY(-2px);
	}
	@media (max-width: 900px) {
		.header-inner {
			padding: 0 18px;
		}
	}
	@media (max-width: 600px) {
		.header-inner {
			height: 64px;
		}
		nav {
			gap: 4px;
		}
		.nav-link {
			padding: 0 10px;
			font-size: 13px;
		}
		.lang-link .wide {
			display: none;
		}
		.lang-link .narrow {
			display: inline;
		}
		.download {
			min-height: 38px;
			padding: 0 16px;
			font-size: 13px;
		}
	}
</style>
