<script lang="ts">
	import { goto } from '$app/navigation';
	import { Dialog } from 'bits-ui';
	import { Badge } from '$lib/components/ui/badge';
	import type { SearchEntry } from '$lib/docs-types';
	import { cn } from '$lib/utils';

	import CornerDownLeftIcon from '@lucide/svelte/icons/corner-down-left';
	import FileTextIcon from '@lucide/svelte/icons/file-text';
	import SearchIcon from '@lucide/svelte/icons/search';
	import XIcon from '@lucide/svelte/icons/x';

	let {
		open = $bindable(false),
	}: {
		open: boolean;
	} = $props();

	let query = $state('');
	let entries = $state<SearchEntry[] | null>(null);
	let loading = $state(false);
	let loadError = $state(false);
	let selectedIndex = $state(0);
	let inputEl = $state<HTMLInputElement | null>(null);

	interface ScoredResult {
		entry: SearchEntry;
		score: number;
		snippet: string;
	}

	async function ensureIndex() {
		if (entries !== null || loading) return;
		loading = true;
		loadError = false;
		try {
			const response = await fetch('/docs/search-index.json');
			if (!response.ok) throw new Error('Search index unavailable');
			entries = (await response.json()) as SearchEntry[];
		} catch {
			loadError = true;
		} finally {
			loading = false;
		}
	}

	$effect(() => {
		if (open) {
			void ensureIndex();
			selectedIndex = 0;
			requestAnimationFrame(() => inputEl?.focus());
		} else {
			query = '';
		}
	});

	function buildSnippet(entry: SearchEntry, needle: string): string {
		const source = entry.description || entry.excerpt;
		if (!needle) return source.slice(0, 140);
		const excerptLower = entry.excerpt.toLowerCase();
		const matchAt = excerptLower.indexOf(needle);
		if (matchAt === -1) return source.slice(0, 140);
		const start = Math.max(0, matchAt - 48);
		const end = Math.min(entry.excerpt.length, matchAt + needle.length + 92);
		const prefix = start > 0 ? '…' : '';
		const suffix = end < entry.excerpt.length ? '…' : '';
		return `${prefix}${entry.excerpt.slice(start, end).trim()}${suffix}`;
	}

	function splitHighlight(
		text: string,
		needle: string,
	): Array<{ text: string; hit: boolean }> {
		if (!needle) return [{ text, hit: false }];
		const parts: Array<{ text: string; hit: boolean }> = [];
		const lower = text.toLowerCase();
		let cursor = 0;
		while (cursor < text.length) {
			const index = lower.indexOf(needle, cursor);
			if (index === -1) {
				parts.push({ text: text.slice(cursor), hit: false });
				break;
			}
			if (index > cursor) {
				parts.push({ text: text.slice(cursor, index), hit: false });
			}
			parts.push({
				text: text.slice(index, index + needle.length),
				hit: true,
			});
			cursor = index + needle.length;
		}
		return parts;
	}

	const normalizedNeedle = $derived(query.trim().toLowerCase());

	const results = $derived.by<ScoredResult[]>(() => {
		if (!entries) return [];
		const needle = normalizedNeedle;
		if (!needle) {
			return entries.slice(0, 8).map((entry) => ({
				entry,
				score: 0,
				snippet: entry.description || entry.excerpt.slice(0, 120),
			}));
		}

		const terms = needle.split(/\s+/).filter(Boolean);
		const scored: ScoredResult[] = [];

		for (const entry of entries) {
			const title = entry.title.toLowerCase();
			const navLabel = entry.navLabel.toLowerCase();
			const desc = entry.description.toLowerCase();
			const headings = entry.headings.join(' ').toLowerCase();
			const group = entry.group.toLowerCase();
			const excerpt = entry.excerpt.toLowerCase();

			let score = 0;
			let matchedAll = true;
			for (const term of terms) {
				let termScore = 0;
				if (title === term || navLabel === term) termScore += 100;
				if (title.startsWith(term)) termScore += 45;
				if (title.includes(term)) termScore += 30;
				if (navLabel.includes(term)) termScore += 20;
				if (headings.includes(term)) termScore += 14;
				if (desc.includes(term)) termScore += 10;
				if (group.includes(term)) termScore += 6;
				if (excerpt.includes(term)) termScore += 4;
				if (termScore === 0) {
					matchedAll = false;
					break;
				}
				score += termScore;
			}

			if (matchedAll) {
				scored.push({
					entry,
					score,
					snippet: buildSnippet(entry, terms[0]),
				});
			}
		}

		return scored.sort((a, b) => b.score - a.score).slice(0, 12);
	});

	$effect(() => {
		if (selectedIndex >= results.length) {
			selectedIndex = Math.max(0, results.length - 1);
		}
	});

	function selectResult(result: ScoredResult) {
		open = false;
		void goto(result.entry.href);
	}

	function handleInputKeydown(event: KeyboardEvent) {
		if (event.key === 'ArrowDown') {
			event.preventDefault();
			if (results.length > 0) {
				selectedIndex = (selectedIndex + 1) % results.length;
			}
		} else if (event.key === 'ArrowUp') {
			event.preventDefault();
			if (results.length > 0) {
				selectedIndex = (selectedIndex - 1 + results.length) % results.length;
			}
		} else if (event.key === 'Enter') {
			const target = results[selectedIndex];
			if (target) {
				event.preventDefault();
				selectResult(target);
			}
		}
	}

	const highlightTerm = $derived(
		normalizedNeedle.split(/\s+/).filter(Boolean)[0] ?? '',
	);
</script>

<Dialog.Root bind:open>
	<Dialog.Portal>
		<Dialog.Overlay
			class="fixed inset-0 z-50 bg-foreground/25 backdrop-blur-[2px] data-open:animate-in data-open:fade-in-0 data-closed:animate-out data-closed:fade-out-0"
		/>
		<Dialog.Content
			class="fixed top-[14vh] left-1/2 z-50 w-[min(92vw,620px)] -translate-x-1/2 overflow-hidden rounded-[12px] border border-border bg-popover text-popover-foreground shadow-2xl outline-none"
		>
			<Dialog.Title class="sr-only">Search documentation</Dialog.Title>
			<Dialog.Description class="sr-only">
				Type to search across titles, headings, and page text.
			</Dialog.Description>

			<div class="flex items-center gap-2.5 border-b border-border px-4 py-3">
				<SearchIcon class="size-4 shrink-0 text-muted-foreground" />
				<input
					bind:this={inputEl}
					bind:value={query}
					type="search"
					placeholder="Search documentation…"
					onkeydown={handleInputKeydown}
					class="w-full bg-transparent text-[15px] text-foreground placeholder:text-muted-foreground focus:outline-none"
					aria-label="Search documentation"
				/>
				<Dialog.Close
					aria-label="Close search"
					class="inline-flex size-7 shrink-0 items-center justify-center rounded-[6px] text-muted-foreground transition-colors hover:bg-muted hover:text-foreground"
				>
					<XIcon class="size-4" />
				</Dialog.Close>
			</div>

			<div class="max-h-[55vh] overflow-y-auto p-2">
				{#if loading}
					<p class="m-0 px-3 py-8 text-center text-sm text-muted-foreground">
						Loading search index…
					</p>
				{:else if loadError}
					<p class="m-0 px-3 py-8 text-center text-sm text-muted-foreground">
						Search could not load. Reload the page and try again.
					</p>
				{:else if results.length === 0}
					<div class="px-3 py-10 text-center">
						<p class="m-0 text-sm font-semibold text-foreground">
							No matching pages
						</p>
						<p class="m-0 mt-1 text-xs text-muted-foreground">
							Try a shorter term or browse the sidebar sections.
						</p>
					</div>
				{:else}
					<ul class="m-0 flex list-none flex-col gap-0.5 p-0" role="listbox">
						{#each results as result, index (result.entry.href)}
							{@const active = index === selectedIndex}
							<li role="option" aria-selected={active}>
								<button
									type="button"
									onmouseenter={() => (selectedIndex = index)}
									onclick={() => selectResult(result)}
									class={cn(
										'flex w-full items-start gap-3 rounded-[8px] px-3 py-2.5 text-left transition-colors',
										active
											? 'bg-secondary text-foreground'
											: 'text-foreground hover:bg-muted',
									)}
								>
									<span
										class={cn(
											'mt-0.5 flex size-7 shrink-0 items-center justify-center rounded-[6px] border border-border bg-background',
											active ? 'text-brand' : 'text-muted-foreground',
										)}
									>
										<FileTextIcon class="size-3.5" />
									</span>
									<span class="flex min-w-0 flex-1 flex-col gap-1">
										<span class="flex flex-wrap items-center gap-2">
											<span class="truncate text-[14px] font-semibold">
												{#each splitHighlight(result.entry.title, highlightTerm) as part, i (i)}
													{#if part.hit}
														<mark
															class="rounded-[3px] bg-brand/20 px-0.5 text-foreground"
															>{part.text}</mark
														>
													{:else}
														{part.text}
													{/if}
												{/each}
											</span>
											<Badge
												variant="outline"
												class="rounded-[6px] px-1.5 py-0 text-[10.5px] font-medium text-muted-foreground"
											>
												{result.entry.tabLabel}
											</Badge>
										</span>
										{#if result.snippet}
											<span
												class="line-clamp-2 text-[12.5px] leading-snug text-muted-foreground"
											>
												{#each splitHighlight(result.snippet, highlightTerm) as part, i (i)}
													{#if part.hit}
														<mark
															class="rounded-[3px] bg-brand/15 px-0.5 text-foreground"
															>{part.text}</mark
														>
													{:else}
														{part.text}
													{/if}
												{/each}
											</span>
										{/if}
									</span>
									{#if active}
										<CornerDownLeftIcon
											class="mt-1.5 size-3.5 shrink-0 text-brand"
										/>
									{/if}
								</button>
							</li>
						{/each}
					</ul>
				{/if}
			</div>

			<div
				class="flex items-center justify-between border-t border-border bg-card px-4 py-2 text-[11.5px] text-muted-foreground"
			>
				<div class="flex items-center gap-3">
					<span class="inline-flex items-center gap-1">
						<kbd
							class="rounded-[4px] border border-border bg-background px-1 py-0.5 font-sans text-[10px]"
							>↑</kbd
						>
						<kbd
							class="rounded-[4px] border border-border bg-background px-1 py-0.5 font-sans text-[10px]"
							>↓</kbd
						>
						<span>Navigate</span>
					</span>
					<span class="inline-flex items-center gap-1">
						<kbd
							class="rounded-[4px] border border-border bg-background px-1 py-0.5 font-sans text-[10px]"
							>↵</kbd
						>
						<span>Open</span>
					</span>
				</div>
				<span class="inline-flex items-center gap-1">
					<kbd
						class="rounded-[4px] border border-border bg-background px-1 py-0.5 font-sans text-[10px]"
						>Esc</kbd
					>
					<span>Close</span>
				</span>
			</div>
		</Dialog.Content>
	</Dialog.Portal>
</Dialog.Root>
