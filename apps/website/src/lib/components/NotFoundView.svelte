<script lang="ts">
	import { page } from '$app/state';
	import { Button } from '$lib/components/ui/button';
	import { localeFromPath } from '$lib/i18n';

	const locale = $derived(localeFromPath(page.url.pathname));
	const copy = $derived(
		locale === 'fr'
			? {
					title: 'Page introuvable · Noura',
					heading: 'Cette page est introuvable.',
					body: 'Le lien a peut-être changé ou la page n’existe plus. Repartez de l’accueil ou explorez le produit.',
					home: 'Accueil',
					product: 'Produit',
					solutions: 'Solutions',
					pricing: 'Tarifs',
					links: {
						home: '/fr/',
						product: '/fr/product/',
						solutions: '/fr/solutions/',
						pricing: '/fr/pricing/',
					},
				}
			: {
					title: 'Page not found · Noura',
					heading: 'That page could not be found.',
					body: 'The link may have moved or no longer exists. Head back to the home page or explore the product.',
					home: 'Home',
					product: 'Product',
					solutions: 'Solutions',
					pricing: 'Pricing',
					links: {
						home: '/',
						product: '/product/',
						solutions: '/solutions/',
						pricing: '/pricing/',
					},
				},
	);
</script>

<svelte:head>
	<title>{copy.title}</title>
	<meta name="robots" content="noindex" />
</svelte:head>

<main id="main">
	<section
		class="surface-lavender-top -mt-[73px] w-full px-5 pt-36 pb-28 md:px-10 md:pt-44 md:pb-32"
		aria-labelledby="not-found-heading"
	>
		<div class="mx-auto max-w-[680px] text-center">
			<p class="m-0 mb-3 text-sm font-semibold text-brand">404</p>
			<h1
				id="not-found-heading"
				class="m-0 mb-5 text-[clamp(36px,5vw,56px)] leading-[1.06] font-[560] tracking-[-0.045em] text-balance"
			>
				{copy.heading}
			</h1>
			<p
				class="mx-auto mb-8 max-w-[520px] text-base leading-relaxed text-muted-foreground md:text-lg"
			>
				{copy.body}
			</p>
			<div class="flex flex-wrap justify-center gap-3">
				<Button
					size="lg"
					href={copy.links.home}
					class="h-11 rounded-full px-6 font-bold"
				>
					{copy.home}
				</Button>
				<Button
					variant="outline"
					size="lg"
					href={copy.links.product}
					class="h-11 rounded-full bg-background px-6 font-bold"
				>
					{copy.product}
				</Button>
				<Button
					variant="outline"
					size="lg"
					href={copy.links.solutions}
					class="h-11 rounded-full bg-background px-6 font-bold"
				>
					{copy.solutions}
				</Button>
				<Button
					variant="ghost"
					size="lg"
					href={copy.links.pricing}
					class="h-11 rounded-full px-6 font-bold"
				>
					{copy.pricing}
				</Button>
			</div>
		</div>
	</section>
</main>
