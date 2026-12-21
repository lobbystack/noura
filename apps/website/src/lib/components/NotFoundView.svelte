<script lang="ts">
	import { page } from '$app/state';
	import { Button } from '$lib/components/ui/button';
	import { localeFromPath, type Locale } from '$lib/i18n';

	let { status = 404 }: { status?: number } = $props();

	const locale = $derived(localeFromPath(page.url.pathname));
	const isNotFound = $derived(status === 404);
	const copyByLocale = $derived<
		Record<
			Locale,
			{
				title: string;
				heading: string;
				body: string;
				home: string;
				product: string;
				solutions: string;
				pricing: string;
				links: {
					home: string;
					product: string;
					solutions: string;
					pricing: string;
				};
			}
		>
	>({
		en: {
			title: isNotFound
				? 'Page not found · Noura'
				: 'Something went wrong · Noura',
			heading: isNotFound
				? 'That page could not be found.'
				: 'Something went wrong.',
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
		fr: {
			title: isNotFound
				? 'Page introuvable · Noura'
				: 'Une erreur est survenue · Noura',
			heading: isNotFound
				? 'Cette page est introuvable.'
				: 'Une erreur est survenue.',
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
		},
		es: {
			title: isNotFound
				? 'Página no encontrada · Noura'
				: 'Algo salió mal · Noura',
			heading: isNotFound
				? 'No encontramos esa página.'
				: 'Algo salió mal.',
			body: 'Es posible que el enlace haya cambiado o que la página ya no exista. Vuelve al inicio o explora el producto.',
			home: 'Inicio',
			product: 'Producto',
			solutions: 'Soluciones',
			pricing: 'Precios',
			links: {
				home: '/es/',
				product: '/es/product/',
				solutions: '/es/solutions/',
				pricing: '/es/pricing/',
			},
		},
	});
	const copy = $derived(copyByLocale[locale]);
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
			<p class="m-0 mb-3 text-sm font-semibold text-brand">{status}</p>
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
