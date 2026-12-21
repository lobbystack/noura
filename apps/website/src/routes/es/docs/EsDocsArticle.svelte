<script lang="ts">
	import { Badge } from '$lib/components/ui/badge';
	import * as Breadcrumb from '$lib/components/ui/breadcrumb';
	import { Button } from '$lib/components/ui/button';
	import * as Card from '$lib/components/ui/card';
	import { DOC_CONTENT_TYPE_LABELS, type RenderedDoc } from '$lib/docs-types';

	import ArrowLeftIcon from '$lib/components/icons/arrow-left.svelte';
	import ArrowRightIcon from '$lib/components/icons/arrow-right.svelte';
	import CheckIcon from '$lib/components/icons/check.svelte';
	import CopyIcon from '$lib/components/icons/copy.svelte';

	let {
		doc,
	}: {
		doc: RenderedDoc;
	} = $props();

	let copied = $state(false);
	let copyTimer: ReturnType<typeof setTimeout> | undefined;

	const contentTypeLabel = $derived(
		DOC_CONTENT_TYPE_LABELS.es[doc.contentType] ?? doc.contentType,
	);

	async function copyMarkdown() {
		try {
			await navigator.clipboard.writeText(doc.rawMarkdown);
			copied = true;
			clearTimeout(copyTimer);
			copyTimer = setTimeout(() => {
				copied = false;
			}, 1800);
		} catch {
			copied = false;
		}
	}
</script>

<article
	class="mx-auto w-full max-w-[740px] min-w-0 px-5 py-8 md:px-10 md:py-10"
>
	<Breadcrumb.Root class="mb-5">
		<Breadcrumb.List class="text-xs">
			{#each doc.breadcrumbs as crumb, index (crumb.href + crumb.label)}
				{#if index > 0}
					<Breadcrumb.Separator />
				{/if}
				<Breadcrumb.Item>
					{#if index === doc.breadcrumbs.length - 1}
						<Breadcrumb.Page class="font-medium text-muted-foreground">
							{crumb.label}
						</Breadcrumb.Page>
					{:else}
						<Breadcrumb.Link href={crumb.href} class="no-underline">
							{crumb.label}
						</Breadcrumb.Link>
					{/if}
				</Breadcrumb.Item>
			{/each}
		</Breadcrumb.List>
	</Breadcrumb.Root>

	<header class="mb-8 flex flex-col gap-4 border-b border-border/80 pb-6">
		<div class="flex flex-wrap items-center gap-2.5">
			<Badge
				variant="secondary"
				class="rounded-full px-2.5 py-0.5 text-xs font-semibold text-brand"
			>
				{contentTypeLabel}
			</Badge>
			<span class="text-xs text-muted-foreground">
				{doc.readingMinutes} min de lectura
			</span>
		</div>

		<h1
			class="m-0 text-3xl leading-tight font-bold tracking-tight text-balance text-foreground md:text-4xl"
		>
			{doc.title}
		</h1>

		{#if doc.description}
			<p class="m-0 text-base leading-relaxed text-muted-foreground">
				{doc.description}
			</p>
		{/if}

		<div class="flex flex-wrap items-center gap-2 pt-1">
			<Button
				variant="outline"
				size="sm"
				class="h-8 rounded-full px-3.5 text-sm font-medium"
				onclick={copyMarkdown}
			>
				{#if copied}
					<CheckIcon data-icon="inline-start" class="text-brand" />
					<span class="text-brand">Copiado</span>
				{:else}
					<CopyIcon data-icon="inline-start" />
					<span>Copiar como Markdown</span>
				{/if}
			</Button>
		</div>
	</header>

	<div class="docs-prose">
		<!-- eslint-disable-next-line svelte/no-at-html-tags -->
		{@html doc.html}
	</div>

	{#if doc.prev || doc.next}
		<nav
			class="mt-12 grid gap-3 border-t border-border/80 pt-6 sm:grid-cols-2"
			aria-label="Páginas adyacentes de la documentación"
		>
			{#if doc.prev}
				<a href={doc.prev.href} class="group block no-underline">
					<Card.Root
						size="sm"
						class="h-full rounded-2xl border border-border/80 bg-background px-5 py-4 shadow-none transition-colors group-hover:border-brand/35 group-hover:bg-card/50"
					>
						<Card.Header class="gap-1 p-0">
							<Card.Description
								class="inline-flex items-center gap-1.5 text-xs font-medium"
							>
								<ArrowLeftIcon class="size-3.5" />
								Anterior
							</Card.Description>
							<Card.Title
								class="text-base font-semibold text-foreground transition-colors group-hover:text-brand"
							>
								{doc.prev.navLabel}
							</Card.Title>
						</Card.Header>
					</Card.Root>
				</a>
			{:else}
				<div class="hidden sm:block"></div>
			{/if}

			{#if doc.next}
				<a href={doc.next.href} class="group block no-underline">
					<Card.Root
						size="sm"
						class="h-full rounded-2xl border border-border/80 bg-background px-5 py-4 text-right shadow-none transition-colors group-hover:border-brand/35 group-hover:bg-card/50"
					>
						<Card.Header class="justify-items-end gap-1 p-0">
							<Card.Description
								class="inline-flex items-center justify-end gap-1.5 text-xs font-medium"
							>
								Siguiente
								<ArrowRightIcon class="size-3.5" />
							</Card.Description>
							<Card.Title
								class="text-base font-semibold text-foreground transition-colors group-hover:text-brand"
							>
								{doc.next.navLabel}
							</Card.Title>
						</Card.Header>
					</Card.Root>
				</a>
			{/if}
		</nav>
	{/if}
</article>
