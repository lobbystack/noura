<script lang="ts">
	import { onMount } from 'svelte';
	import type { Locale } from '$lib/i18n';
	import ArrowUpRightIcon from '$lib/components/icons/arrow-up-right.svelte';
	import CheckIcon from '$lib/components/icons/check.svelte';
	import LockIcon from '$lib/components/icons/lock.svelte';
	import OrbIcon from '$lib/components/icons/orb.svelte';
	import ShieldCheckIcon from '$lib/components/icons/shield-check.svelte';
	import TerminalIcon from '$lib/components/icons/terminal.svelte';
	import { cn } from '$lib/utils';

	interface AiTile {
		id: 'providers' | 'orbs' | 'mcp';
		title: string;
		body: string;
		href: string;
		linkLabel: string;
	}

	let {
		items,
		locale = 'en',
	}: {
		items: ReadonlyArray<AiTile>;
		locale?: Locale;
	} = $props();

	const providers = [
		'Anthropic',
		'OpenAI',
		'DeepSeek',
		'Groq',
		'ChatGPT',
		'Ollama',
	];

	const uiByLocale = {
		en: {
			orbName: 'Daily briefing',
			orbStep1: 'Read Tasks/',
			orbStep2: 'Created backup task',
			orbGate: 'Waiting for approval',
			keychain: 'OS keychain',
			zeroTax: '$0 markup',
			mcpHeader: 'Code Mode MCP',
			mcpCount: '2 calls',
			mcpSchema: '1 schema',
			mcpFooter: 'On-demand tools · 0 dumped schemas',
		},
		fr: {
			orbName: 'Point du matin',
			orbStep1: 'Lu Tasks/',
			orbStep2: 'Tâche de sauvegarde créée',
			orbGate: 'En attente d’approbation',
			keychain: 'Trousseau système',
			zeroTax: '0 $ marge',
			mcpHeader: 'MCP en mode code',
			mcpCount: '2 appels',
			mcpSchema: '1 schéma',
			mcpFooter: 'Outils à la demande · 0 surcharge',
		},
		es: {
			orbName: 'Resumen diario',
			orbStep1: 'Leído Tasks/',
			orbStep2: 'Tarea de respaldo creada',
			orbGate: 'Esperando aprobación',
			keychain: 'Llavero del sistema',
			zeroTax: '0 $ recargo',
			mcpHeader: 'MCP en modo código',
			mcpCount: '2 llamadas',
			mcpSchema: '1 esquema',
			mcpFooter: 'Herramientas bajo demanda · 0 exceso',
		},
	} as const;

	const ui = $derived(uiByLocale[locale]);

	const track = [...providers, ...providers, ...providers];
	const pillWidth = 100;
	const pillGap = 10;
	const stride = pillWidth + pillGap;

	let activeIndex = $state(providers.length);
	let animateSlide = $state(true);

	const trackOffset = $derived(pillWidth / 2 + activeIndex * stride);

	onMount(() => {
		const reduced = window.matchMedia('(prefers-reduced-motion: reduce)');
		if (reduced.matches) return;

		let resetTimer: ReturnType<typeof setTimeout> | undefined;

		const interval = setInterval(() => {
			animateSlide = true;
			activeIndex += 1;

			if (activeIndex >= providers.length * 2) {
				resetTimer = setTimeout(() => {
					animateSlide = false;
					activeIndex -= providers.length;
					requestAnimationFrame(() => {
						requestAnimationFrame(() => {
							animateSlide = true;
						});
					});
				}, 760);
			}
		}, 2400);

		return () => {
			clearInterval(interval);
			clearTimeout(resetTimer);
		};
	});
</script>

<div class="mt-12 grid gap-6 md:grid-cols-3">
	{#each items as item (item.id)}
		<article class="group flex flex-col gap-6">
			<div
				class="relative flex h-[216px] items-center justify-center overflow-hidden rounded-3xl border border-[#262228]/[0.05] bg-black/[0.025] p-4"
				aria-hidden="true"
			>
				{#if item.id === 'orbs'}
					<div
						class="flex w-full flex-col gap-2.5 rounded-2xl border border-[#262228]/[0.08] bg-background p-3.5 text-left shadow-[0_10px_28px_-12px_rgba(38,34,40,0.12)] transition-transform duration-300 ease-out group-hover:-translate-y-0.5"
					>
						<div class="flex items-center justify-between gap-2">
							<span class="inline-flex min-w-0 items-center gap-2 text-xs font-semibold text-foreground">
								<span
									class="flex size-5 shrink-0 items-center justify-center rounded-md bg-[#f4f2ff] text-brand"
								>
									<OrbIcon class="size-3.5" />
								</span>
								<span class="truncate">{ui.orbName}</span>
							</span>
							<span
								class="shrink-0 rounded-md border border-border bg-card px-1.5 py-0.5 font-mono text-[10.5px] text-muted-foreground"
							>
								08:00
							</span>
						</div>

						<div class="ml-2 flex flex-col gap-1.5 border-l border-border pl-3">
							<div class="flex items-center gap-2 text-[11.5px] text-muted-foreground">
								<span
									class="flex size-3.5 shrink-0 items-center justify-center rounded-full bg-[#1e8a5e]/15 text-[#1e8a5e]"
								>
									<CheckIcon class="size-2.5" />
								</span>
								<span class="truncate font-mono text-[11px]">{ui.orbStep1}</span>
							</div>
							<div class="flex items-center gap-2 text-[11.5px] text-foreground">
								<span
									class="flex size-3.5 shrink-0 items-center justify-center rounded-full bg-[#1e8a5e]/15 text-[#1e8a5e]"
								>
									<CheckIcon class="size-2.5" />
								</span>
								<span class="truncate font-medium">{ui.orbStep2}</span>
							</div>
						</div>

						<div
							class="inline-flex items-center gap-1.5 self-start rounded-full border border-brand/25 bg-[#f4f2ff] px-2.5 py-1 text-[11px] font-semibold text-[#4f4cc4]"
						>
							<ShieldCheckIcon class="size-3.5 shrink-0 text-brand" />
							<span class="truncate">{ui.orbGate}</span>
						</div>
					</div>
				{:else if item.id === 'providers'}
					<div class="flex h-full w-full flex-col justify-between py-1">
						<div
							class="provider-mask relative flex flex-1 items-center overflow-hidden"
						>
							<div
								class={cn(
									'absolute left-1/2 flex items-center will-change-transform',
									animateSlide
										? 'transition-transform duration-[720ms] ease-[cubic-bezier(0.22,1,0.36,1)]'
										: 'transition-none',
								)}
								style:gap={`${pillGap}px`}
								style:transform={`translate3d(-${trackOffset}px, 0, 0)`}
							>
								{#each track as label, idx (idx)}
									{@const isActive = idx === activeIndex}
									<span
										class={cn(
											'inline-flex h-10 shrink-0 items-center justify-center rounded-xl border text-xs font-semibold tracking-[-0.01em]',
											animateSlide
												? 'transition-[background-color,color,border-color,box-shadow,transform] duration-500 ease-out'
												: 'transition-none',
											isActive
												? 'scale-100 border-brand/40 bg-brand text-white shadow-[0_8px_22px_rgba(102,99,216,0.28)]'
												: 'scale-[0.95] border-border bg-background text-muted-foreground',
										)}
										style:width={`${pillWidth}px`}
									>
										{label}
									</span>
								{/each}
							</div>
						</div>

						<div
							class="flex items-center justify-between gap-2 rounded-xl border border-[#262228]/[0.08] bg-background px-3 py-2 shadow-2xs"
						>
							<span class="inline-flex min-w-0 items-center gap-1.5 text-[11.5px] font-medium text-foreground">
								<LockIcon class="size-3.5 shrink-0 text-brand" />
								<span class="truncate">{ui.keychain}</span>
							</span>
							<span
								class="shrink-0 rounded-full bg-[#f4f2ff] px-2 py-0.5 font-mono text-[10.5px] font-semibold text-[#4f4cc4]"
							>
								{ui.zeroTax}
							</span>
						</div>
					</div>
				{:else}
					<div
						class="flex w-full flex-col gap-2.5 rounded-2xl border border-[#262228]/[0.08] bg-background p-3.5 text-left shadow-[0_10px_28px_-12px_rgba(38,34,40,0.12)] transition-transform duration-300 ease-out group-hover:-translate-y-0.5"
					>
						<div class="flex items-center justify-between gap-2">
							<span class="inline-flex min-w-0 items-center gap-2 text-xs font-semibold text-foreground">
								<span
									class="flex size-5 shrink-0 items-center justify-center rounded-md bg-card text-foreground ring-1 ring-border"
								>
									<TerminalIcon class="size-3" />
								</span>
								<span class="truncate">{ui.mcpHeader}</span>
							</span>
							<span class="shrink-0 font-mono text-[10.5px] text-muted-foreground">
								{ui.mcpCount}
							</span>
						</div>

						<div class="flex flex-col gap-1.5 font-mono text-[11px]">
							<div
								class="flex items-center justify-between gap-2 rounded-lg border border-border bg-[#fafafc] px-2.5 py-1.5"
							>
								<span class="inline-flex min-w-0 items-center gap-1.5">
									<span
										class="rounded bg-[#f4f2ff] px-1.5 py-0.5 text-[10px] font-semibold text-[#4f4cc4]"
									>
										search
									</span>
									<span class="truncate text-foreground">issues.create</span>
								</span>
								<span class="shrink-0 text-[10px] text-muted-foreground">
									{ui.mcpSchema}
								</span>
							</div>

							<div
								class="flex items-center justify-between gap-2 rounded-lg border border-border bg-[#fafafc] px-2.5 py-1.5"
							>
								<span class="inline-flex min-w-0 items-center gap-1.5">
									<span
										class="rounded bg-primary px-1.5 py-0.5 text-[10px] font-semibold text-primary-foreground"
									>
										call
									</span>
									<span class="truncate text-foreground">create_issue()</span>
								</span>
								<span
									class="flex size-4 shrink-0 items-center justify-center rounded-full bg-[#1e8a5e]/15 text-[#1e8a5e]"
								>
									<CheckIcon class="size-2.5" />
								</span>
							</div>
						</div>

						<div class="truncate text-[10.5px] text-muted-foreground">
							{ui.mcpFooter}
						</div>
					</div>
				{/if}
			</div>

			<div class="flex flex-1 flex-col gap-2">
				<h3
					class="m-0 text-base leading-[1.35] font-[500] tracking-[-0.01em] text-foreground"
				>
					{item.title}
				</h3>
				<p class="m-0 text-[15px] leading-[1.45] text-muted-foreground">
					{item.body}
				</p>
				<a
					href={item.href}
					class="mt-auto inline-flex items-center gap-1 pt-2 text-sm font-medium text-brand no-underline transition-opacity hover:opacity-75"
				>
					<span>{item.linkLabel}</span>
					<ArrowUpRightIcon class="size-3.5" />
				</a>
			</div>
		</article>
	{/each}
</div>

<style>
	.provider-mask {
		mask-image: linear-gradient(
			90deg,
			transparent 0%,
			black 18%,
			black 82%,
			transparent 100%
		);
		-webkit-mask-image: linear-gradient(
			90deg,
			transparent 0%,
			black 18%,
			black 82%,
			transparent 100%
		);
	}
</style>
