<script lang="ts">
	import { onMount } from 'svelte';
	import ArrowUpRightIcon from '$lib/components/icons/arrow-up-right.svelte';
	import ClockIcon from '$lib/components/icons/clock.svelte';
	import FolderIcon from '$lib/components/icons/folder.svelte';
	import MicIcon from '$lib/components/icons/mic.svelte';
	import PlugIcon from '$lib/components/icons/plug.svelte';
	import TerminalIcon from '$lib/components/icons/terminal.svelte';
	import { cn } from '$lib/utils';

	interface AiTile {
		id: 'providers' | 'orbs' | 'mcp';
		title: string;
		body: string;
		href: string;
		linkLabel: string;
	}

	let { items }: { items: ReadonlyArray<AiTile> } = $props();

	const providers = [
		'Ollama',
		'OpenAI',
		'Anthropic',
		'DeepSeek',
		'Groq',
		'ChatGPT',
	];

	const track = [...providers, ...providers, ...providers];
	const pillWidth = 104;
	const pillGap = 12;
	const stride = pillWidth + pillGap;

	let activeIndex = $state(providers.length + 1);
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
				class="relative flex h-[200px] items-center justify-center overflow-hidden rounded-3xl bg-black/[0.02]"
				aria-hidden="true"
			>
				{#if item.id === 'providers'}
					<div
						class="provider-mask relative flex h-full w-full items-center overflow-hidden"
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
										'inline-flex h-11 shrink-0 items-center justify-center rounded-xl text-sm font-medium tracking-[-0.01em]',
										animateSlide
											? 'transition-[background-color,color,box-shadow,transform] duration-500 ease-out'
											: 'transition-none',
										isActive
											? 'scale-100 bg-[#978eff] text-white shadow-[0_8px_24px_rgba(151,142,255,0.34)]'
											: 'scale-[0.95] bg-[#978eff]/18 text-[#7c74e6]',
									)}
									style:width={`${pillWidth}px`}
								>
									{label}
								</span>
							{/each}
						</div>
					</div>
				{:else if item.id === 'orbs'}
					<svg
						class="pointer-events-none absolute inset-0 h-full w-full"
						viewBox="0 0 320 200"
						fill="none"
					>
						<circle
							cx="160"
							cy="228"
							r="112"
							stroke="#978eff"
							stroke-opacity="0.24"
							stroke-width="1.5"
						/>
						<circle
							cx="160"
							cy="228"
							r="164"
							stroke="#978eff"
							stroke-opacity="0.16"
							stroke-width="1.5"
						/>
					</svg>
					<div
						class="orb-float-a absolute top-[34px] right-[58px] flex items-center gap-2 rounded-2xl bg-background px-3 py-2 shadow-[0_6px_20px_rgba(38,34,40,0.06)] ring-1 ring-[#262228]/[0.05]"
					>
						<span
							class="flex size-6 items-center justify-center rounded-lg bg-[#978eff]/16 text-[#978eff]"
						>
							<ClockIcon class="size-3.5" />
						</span>
						<span class="text-xs font-medium text-foreground">08:30</span>
					</div>
					<div
						class="orb-float-b absolute bottom-[36px] left-[52px] flex items-center gap-2 rounded-2xl bg-background px-3 py-2 shadow-[0_6px_20px_rgba(38,34,40,0.06)] ring-1 ring-[#262228]/[0.05]"
					>
						<span
							class="flex size-6 items-center justify-center rounded-lg bg-[#978eff]/16 text-[#978eff]"
						>
							<MicIcon class="size-3.5" />
						</span>
						<span class="text-xs font-medium text-foreground">After call</span>
					</div>
				{:else}
					<div class="relative flex items-center justify-center">
						<span
							class="mcp-ring pointer-events-none absolute size-24 rounded-full border border-[#978eff]/35"
						></span>
						<span
							class="mcp-float-a relative -mr-3 flex size-14 items-center justify-center rounded-full bg-background text-foreground shadow-[0_4px_16px_rgba(38,34,40,0.08)] ring-1 ring-[#262228]/[0.06] transition-transform duration-300 group-hover:-translate-x-1.5"
						>
							<TerminalIcon class="size-5 text-[#636161]" />
						</span>
						<span
							class="relative z-10 flex size-16 items-center justify-center rounded-full bg-[#978eff] text-white shadow-[0_10px_28px_rgba(151,142,255,0.38)]"
						>
							<FolderIcon class="size-6" />
						</span>
						<span
							class="mcp-float-b relative -ml-3 flex size-14 items-center justify-center rounded-full bg-background text-[#978eff] shadow-[0_4px_16px_rgba(38,34,40,0.08)] ring-1 ring-[#262228]/[0.06] transition-transform duration-300 group-hover:translate-x-1.5"
						>
							<PlugIcon class="size-5" />
						</span>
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
			black 20%,
			black 80%,
			transparent 100%
		);
		-webkit-mask-image: linear-gradient(
			90deg,
			transparent 0%,
			black 20%,
			black 80%,
			transparent 100%
		);
	}

	@keyframes orbFloatA {
		0%,
		100% {
			transform: translate3d(0, 0, 0);
		}
		50% {
			transform: translate3d(-6px, -6px, 0);
		}
	}

	@keyframes orbFloatB {
		0%,
		100% {
			transform: translate3d(0, 0, 0);
		}
		50% {
			transform: translate3d(6px, -5px, 0);
		}
	}

	@keyframes mcpPulse {
		0% {
			transform: scale(0.75);
			opacity: 0.55;
		}
		100% {
			transform: scale(1.45);
			opacity: 0;
		}
	}

	.orb-float-a {
		animation: orbFloatA 5.5s ease-in-out infinite;
	}

	.orb-float-b {
		animation: orbFloatB 6.2s ease-in-out infinite;
	}

	.mcp-float-a {
		animation: orbFloatB 5.8s ease-in-out infinite;
	}

	.mcp-float-b {
		animation: orbFloatA 5.8s ease-in-out infinite;
	}

	.mcp-ring {
		animation: mcpPulse 3.2s cubic-bezier(0.22, 1, 0.36, 1) infinite;
	}

	@media (prefers-reduced-motion: reduce) {
		.orb-float-a,
		.orb-float-b,
		.mcp-float-a,
		.mcp-float-b,
		.mcp-ring {
			animation: none;
		}
	}
</style>
