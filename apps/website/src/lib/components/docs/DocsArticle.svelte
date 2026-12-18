<script lang="ts">
	import { Badge } from '$lib/components/ui/badge';
	import { Button } from '$lib/components/ui/button';
	import type { RenderedDoc } from '$lib/docs-types';

	import ArrowLeftIcon from '@lucide/svelte/icons/arrow-left';
	import ArrowRightIcon from '@lucide/svelte/icons/arrow-right';
	import CheckIcon from '@lucide/svelte/icons/check';
	import ChevronRightIcon from '@lucide/svelte/icons/chevron-right';
	import CopyIcon from '@lucide/svelte/icons/copy';
	import FileCodeIcon from '@lucide/svelte/icons/file-code';

	let {
		doc,
	}: {
		doc: RenderedDoc;
	} = $props();

	let copied = $state(false);
	let copyTimer: ReturnType<typeof setTimeout> | undefined;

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
	<nav
		class="mb-4 flex flex-wrap items-center gap-1.5 text-[12.5px] text-muted-foreground"
		aria-label="Breadcrumb"
	>
		{#each doc.breadcrumbs as crumb, index (crumb.href + crumb.label)}
			{#if index > 0}
				<ChevronRightIcon class="size-3.5 shrink-0 opacity-60" />
			{/if}
			<a
				href={crumb.href}
				class="no-underline transition-colors hover:text-foreground"
			>
				{crumb.label}
			</a>
		{/each}
	</nav>

	<header class="mb-8 flex flex-col gap-4 border-b border-border pb-6">
		<div class="flex flex-wrap items-center gap-2">
			<Badge
				variant="secondary"
				class="rounded-[6px] px-2 py-0.5 text-[11px] font-semibold text-brand"
			>
				{doc.contentType}
			</Badge>
			<span class="text-[12px] text-muted-foreground">
				{doc.readingMinutes} min read
			</span>
		</div>

		<h1
			class="m-0 text-[clamp(28px,3.6vw,38px)] leading-[1.12] font-bold tracking-[-0.03em] text-balance text-foreground"
		>
			{doc.title}
		</h1>

		{#if doc.description}
			<p class="m-0 text-[16.5px] leading-[1.55] text-muted-foreground">
				{doc.description}
			</p>
		{/if}

		<div class="flex flex-wrap items-center gap-2 pt-1">
			<Button
				variant="outline"
				size="sm"
				class="h-7 rounded-[6px] px-2.5 text-[12px]"
				onclick={copyMarkdown}
			>
				{#if copied}
					<CheckIcon data-icon="inline-start" class="text-brand" />
					<span class="text-brand">Copied</span>
				{:else}
					<CopyIcon data-icon="inline-start" />
					<span>Copy as Markdown</span>
				{/if}
			</Button>

			<Button
				variant="ghost"
				size="sm"
				href={doc.rawHref}
				target="_blank"
				rel="noopener noreferrer"
				class="h-7 rounded-[6px] px-2.5 text-[12px] text-muted-foreground"
			>
				<FileCodeIcon data-icon="inline-start" />
				<span>View Markdown</span>
			</Button>
		</div>
	</header>

	<div class="docs-prose">
		<!-- eslint-disable-next-line svelte/no-at-html-tags -->
		{@html doc.html}
	</div>

	{#if doc.prev || doc.next}
		<nav
			class="mt-12 grid gap-3 border-t border-border pt-6 sm:grid-cols-2"
			aria-label="Adjacent documentation pages"
		>
			{#if doc.prev}
				<a
					href={doc.prev.href}
					class="group flex flex-col gap-1 rounded-[10px] border border-border bg-card px-4 py-3.5 no-underline transition-colors hover:border-brand/40 hover:bg-secondary/50"
				>
					<span
						class="inline-flex items-center gap-1.5 text-[12px] font-medium text-muted-foreground"
					>
						<ArrowLeftIcon class="size-3.5" />
						Previous
					</span>
					<span
						class="text-[14px] font-semibold text-foreground group-hover:text-brand"
					>
						{doc.prev.navLabel}
					</span>
				</a>
			{:else}
				<div class="hidden sm:block"></div>
			{/if}

			{#if doc.next}
				<a
					href={doc.next.href}
					class="group flex flex-col items-end gap-1 rounded-[10px] border border-border bg-card px-4 py-3.5 text-right no-underline transition-colors hover:border-brand/40 hover:bg-secondary/50"
				>
					<span
						class="inline-flex items-center gap-1.5 text-[12px] font-medium text-muted-foreground"
					>
						Next
						<ArrowRightIcon class="size-3.5" />
					</span>
					<span
						class="text-[14px] font-semibold text-foreground group-hover:text-brand"
					>
						{doc.next.navLabel}
					</span>
				</a>
			{/if}
		</nav>
	{/if}
</article>
