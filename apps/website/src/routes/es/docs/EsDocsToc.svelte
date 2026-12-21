<script lang="ts">
	import { Separator } from '$lib/components/ui/separator';
	import type { DocHeading } from '$lib/docs-types';
	import { cn } from '$lib/utils';

	import CheckIcon from '$lib/components/icons/check.svelte';
	import CopyIcon from '$lib/components/icons/copy.svelte';
	import ExternalLinkIcon from '$lib/components/icons/external-link.svelte';

	let {
		headings,
		githubEditUrl,
		rawMarkdown,
	}: {
		headings: ReadonlyArray<DocHeading>;
		githubEditUrl: string;
		rawMarkdown: string;
	} = $props();

	let activeId = $state('');
	let copied = $state(false);
	let copyTimer: ReturnType<typeof setTimeout> | undefined;

	$effect(() => {
		const list = headings;
		activeId = list[0]?.id ?? '';
		if (list.length === 0 || typeof IntersectionObserver === 'undefined') {
			return;
		}

		const elements = list
			.map((heading) => document.getElementById(heading.id))
			.filter((el): el is HTMLElement => el !== null);

		if (elements.length === 0) return;

		const visible = new Set<string>();
		const observer = new IntersectionObserver(
			(entries) => {
				for (const entry of entries) {
					if (entry.isIntersecting) visible.add(entry.target.id);
					else visible.delete(entry.target.id);
				}
				const firstVisible = list.find((heading) => visible.has(heading.id));
				if (firstVisible) {
					activeId = firstVisible.id;
				}
			},
			{
				rootMargin: '-80px 0px -65% 0px',
				threshold: [0, 1],
			},
		);

		for (const el of elements) observer.observe(el);

		return () => {
			observer.disconnect();
		};
	});

	async function copyMarkdown() {
		try {
			await navigator.clipboard.writeText(rawMarkdown);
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

<aside class="hidden w-[220px] shrink-0 xl:block" aria-label="En esta página">
	<div
		class="sticky top-16 flex max-h-[calc(100vh-4rem)] flex-col gap-5 overflow-y-auto px-4 py-9"
	>
		{#if headings.length > 0}
			<div class="flex flex-col gap-2.5">
				<p class="m-0 text-xs font-semibold text-foreground">En esta página</p>
				<nav
					class="border-l border-border/80"
					aria-label="Encabezados de la página"
				>
					<ul class="m-0 flex list-none flex-col gap-0.5 p-0">
						{#each headings as heading (heading.id)}
							{@const active = activeId === heading.id}
							<li>
								<a
									href={`#${heading.id}`}
									class={cn(
										'-ml-px block border-l-[1.5px] py-1 text-xs leading-snug no-underline transition-colors',
										heading.depth === 3 ? 'pl-5' : 'pl-3',
										active
											? 'border-brand font-medium text-brand'
											: 'border-transparent text-muted-foreground hover:border-border hover:text-foreground',
									)}
								>
									{heading.text}
								</a>
							</li>
						{/each}
					</ul>
				</nav>
			</div>
			<Separator class="bg-border/80" />
		{/if}

		<div class="flex flex-col gap-2">
			<a
				href={githubEditUrl}
				target="_blank"
				rel="noopener noreferrer"
				class="inline-flex items-center gap-1.5 text-xs text-muted-foreground no-underline transition-colors hover:text-foreground"
			>
				<ExternalLinkIcon class="size-3.5 shrink-0" />
				<span>Editar en GitHub</span>
			</a>
			<button
				type="button"
				onclick={copyMarkdown}
				class="inline-flex items-center gap-1.5 text-left text-xs text-muted-foreground transition-colors hover:text-foreground"
			>
				{#if copied}
					<CheckIcon class="size-3.5 shrink-0 text-brand" />
					<span class="text-brand">Markdown copiado</span>
				{:else}
					<CopyIcon class="size-3.5 shrink-0" />
					<span>Copiar como Markdown</span>
				{/if}
			</button>
		</div>
	</div>
</aside>
