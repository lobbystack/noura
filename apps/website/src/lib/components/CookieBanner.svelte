<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { onMount } from 'svelte';
	import * as Card from '$lib/components/ui/card';
	import { Button } from '$lib/components/ui/button';
	import { localeFromPath } from '$lib/i18n';
	import { siteConfig } from '$lib/site-config';
	import {
		acceptAll,
		consent,
		loadConsent,
		rejectOptional,
		saveConsent,
	} from '$lib/cookie-consent.svelte';

	const optional = siteConfig.optionalCookies;
	const hasOptional = optional.length > 0;

	onMount(loadConsent);

	const words = {
		en: {
			title: 'Cookies on noura.app',
			optionalIntro:
				'We use essential storage to run this site. With your permission, we’d also use optional cookies. You can change your mind at any time.',
			none: 'This site doesn’t use tracking or advertising cookies. It only saves this choice in your browser.',
			policy: 'Cookie Policy',
			reject: 'Deny all',
			save: 'Save choices',
			accept: 'Accept all',
			ok: 'Got it',
		},
		fr: {
			title: 'Témoins sur noura.app',
			optionalIntro:
				'Nous utilisons le stockage essentiel au fonctionnement du site et, avec votre permission, des témoins optionnels. Vous pouvez changer d’avis en tout temps.',
			none: 'Ce site n’utilise aucun témoin de suivi ni publicitaire. Il enregistre seulement ce choix dans votre navigateur.',
			policy: 'Politique relative aux témoins',
			reject: 'Tout refuser',
			save: 'Enregistrer',
			accept: 'Tout accepter',
			ok: 'Compris',
		},
	};
	const locale = $derived(localeFromPath(page.url.pathname));
	const t = $derived(words[locale]);
	const policyHref = $derived(
		locale === 'fr' ? resolve('/fr/cookies/') : resolve('/cookies/'),
	);

	const visible = $derived(
		consent.loaded && (consent.value === null || consent.settingsOpen),
	);

	const choices = $derived.by(() => {
		const draft = $state(
			Object.fromEntries(
				optional.map((c) => [c.id, consent.value?.granted[c.id] === true]),
			),
		);
		return draft;
	});
</script>

{#if visible}
	<aside
		class="fixed right-4 bottom-4 z-50 w-[min(430px,calc(100vw-32px))] sm:right-6 sm:bottom-6"
		aria-labelledby="cookie-title"
		aria-live="polite"
	>
		<Card.Root
			class="gap-5 rounded-3xl bg-background p-6 shadow-[0_12px_40px_rgba(15,15,16,0.10)] ring-1 ring-border/60"
		>
			<h2 id="cookie-title" class="sr-only">{t.title}</h2>

			<p class="m-0 text-[15px] leading-[1.5] text-foreground">
				{hasOptional ? t.optionalIntro : t.none}{' '}
				<a
					class="text-muted-foreground underline underline-offset-4 transition-colors hover:text-foreground"
					href={policyHref}>{t.policy}</a
				>
			</p>

			{#if hasOptional && consent.settingsOpen}
				<ul class="m-0 flex list-none flex-col gap-2.5 p-0">
					{#each optional as category (category.id)}
						<li>
							<label class="flex items-start gap-2.5 text-sm">
								<input
									type="checkbox"
									class="mt-1 accent-brand"
									bind:checked={choices[category.id]}
								/>
								<span class="text-muted-foreground">
									<strong class="block text-foreground">{category.label}</strong
									>
									{category.purpose}
								</span>
							</label>
						</li>
					{/each}
				</ul>
			{/if}

			<div class="flex flex-wrap items-center gap-2.5">
				{#if hasOptional}
					{#if consent.settingsOpen}
						<Button
							class="h-10 rounded-full px-5 text-sm font-semibold"
							onclick={() => saveConsent(choices)}
						>
							{t.save}
						</Button>
					{:else}
						<Button
							class="h-10 rounded-full px-5 text-sm font-semibold"
							onclick={acceptAll}
						>
							{t.accept}
						</Button>
					{/if}
					<Button
						variant="ghost"
						class="h-10 rounded-full bg-muted px-5 text-sm font-semibold text-foreground hover:bg-muted/80"
						onclick={rejectOptional}
					>
						{t.reject}
					</Button>
				{:else}
					<Button
						class="h-10 rounded-full px-5 text-sm font-semibold"
						onclick={() => saveConsent({})}
					>
						{t.ok}
					</Button>
				{/if}
			</div>
		</Card.Root>
	</aside>
{/if}
