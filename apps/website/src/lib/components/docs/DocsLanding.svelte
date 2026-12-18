<script lang="ts">
	import type { Component } from 'svelte';
	import * as Card from '$lib/components/ui/card';

	import BracesIcon from '@lucide/svelte/icons/braces';
	import CalendarCheckIcon from '@lucide/svelte/icons/calendar-check';
	import FileCodeIcon from '@lucide/svelte/icons/file-code';
	import LayersIcon from '@lucide/svelte/icons/layers';
	import LifeBuoyIcon from '@lucide/svelte/icons/life-buoy';
	import LockIcon from '@lucide/svelte/icons/lock';
	import NotebookPenIcon from '@lucide/svelte/icons/notebook-pen';
	import PlugIcon from '@lucide/svelte/icons/plug';
	import RocketIcon from '@lucide/svelte/icons/rocket';
	import ServerIcon from '@lucide/svelte/icons/server';
	import ShieldCheckIcon from '@lucide/svelte/icons/shield-check';
	import WrenchIcon from '@lucide/svelte/icons/wrench';

	interface LandingCard {
		title: string;
		description: string;
		href: string;
		icon: Component;
	}

	const getStartedCards: ReadonlyArray<LandingCard> = [
		{
			title: 'Quickstart',
			description: 'Install Noura and open your first folder as a workspace.',
			href: '/docs/getting-started/quickstart/',
			icon: RocketIcon,
		},
		{
			title: 'Notes & Markdown',
			description: 'Write with the live editor, links, tables, and callouts.',
			href: '/docs/guide/notes-and-markdown/',
			icon: NotebookPenIcon,
		},
		{
			title: 'Tasks, Projects & Calendar',
			description: 'Track tasks, boards, and due dates in plain files.',
			href: '/docs/guide/tasks-projects-calendar/',
			icon: CalendarCheckIcon,
		},
		{
			title: 'Encrypted Sync',
			description: 'Sync across devices with end-to-end encryption.',
			href: '/docs/guide/encrypted-sync/',
			icon: LockIcon,
		},
	];

	const buildCards: ReadonlyArray<LandingCard> = [
		{
			title: 'Self-Hosting Server',
			description: 'Deploy the MIT sync server on SQLite or PostgreSQL.',
			href: '/docs/self-hosting/overview/',
			icon: ServerIcon,
		},
		{
			title: 'TypeScript Plugins',
			description: 'Create and test a WebAssembly plugin with the author kit.',
			href: '/docs/developers/plugins-quickstart/',
			icon: FileCodeIcon,
		},
		{
			title: 'Rust Plugins',
			description: 'Compile a plugin crate to WebAssembly with plugin-sdk.',
			href: '/docs/developers/plugins-rust/',
			icon: WrenchIcon,
		},
		{
			title: 'MCP Server',
			description: 'Connect desktop AI clients to your workspace over stdio.',
			href: '/docs/developers/mcp-server/',
			icon: PlugIcon,
		},
	];

	const quickLinkCards: ReadonlyArray<LandingCard> = [
		{
			title: 'Capabilities Reference',
			description: 'Plugin permissions, runtime limits, and WIT interfaces.',
			href: '/docs/developers/capabilities-and-interfaces/',
			icon: LayersIcon,
		},
		{
			title: 'Workspace Format',
			description: 'Layout of v1 folders, Markdown files, and sync v2.',
			href: '/docs/developers/workspace-format/',
			icon: BracesIcon,
		},
		{
			title: 'Architecture & Security',
			description: 'Crate boundaries, sandboxing, and the threat model.',
			href: '/docs/developers/architecture-and-security/',
			icon: ShieldCheckIcon,
		},
		{
			title: 'Troubleshooting',
			description: 'Fix sync conflicts, rebuild indexes, and collect logs.',
			href: '/docs/guide/troubleshooting/',
			icon: LifeBuoyIcon,
		},
	];
</script>

{#snippet cardGrid(cards: ReadonlyArray<LandingCard>)}
	<div class="grid gap-4 sm:grid-cols-2">
		{#each cards as card (card.href)}
			{@const CardIcon = card.icon}
			<a href={card.href} class="group block no-underline">
				<Card.Root
					size="sm"
					class="h-full flex-row items-start gap-4 rounded-2xl border border-border/80 bg-background p-5 shadow-none transition-colors group-hover:border-brand/35 group-hover:bg-card/50"
				>
					<CardIcon
						class="mt-0.5 size-6 shrink-0 text-brand"
						strokeWidth={1.75}
					/>
					<Card.Header class="min-w-0 flex-1 gap-1 p-0">
						<Card.Title
							class="text-[15px] leading-snug font-semibold text-foreground transition-colors group-hover:text-brand"
						>
							{card.title}
						</Card.Title>
						<Card.Description class="text-[13.5px] leading-relaxed">
							{card.description}
						</Card.Description>
					</Card.Header>
				</Card.Root>
			</a>
		{/each}
	</div>
{/snippet}

<div
	class="mx-auto flex w-full max-w-[880px] flex-col gap-10 px-5 py-10 md:px-10 md:py-12"
>
	<section class="flex flex-col gap-4" aria-labelledby="get-started-heading">
		<h1
			id="get-started-heading"
			class="m-0 text-[22px] leading-tight font-semibold tracking-tight text-foreground"
		>
			Get Started with Noura
		</h1>
		{@render cardGrid(getStartedCards)}
		<p class="m-0 text-[13.5px] leading-relaxed text-muted-foreground">
			Also explore
			<a
				href="/docs/guide/ai-and-orbs/"
				class="font-medium text-brand underline decoration-brand/35 underline-offset-3 transition-colors hover:decoration-brand"
			>
				AI &amp; Orbs
			</a>,
			<a
				href="/docs/guide/dictation-and-transcription/"
				class="font-medium text-brand underline decoration-brand/35 underline-offset-3 transition-colors hover:decoration-brand"
			>
				Dictation &amp; Transcription
			</a>, and
			<a
				href="/docs/getting-started/keyboard-shortcuts/"
				class="font-medium text-brand underline decoration-brand/35 underline-offset-3 transition-colors hover:decoration-brand"
			>
				Keyboard Shortcuts
			</a>.
		</p>
	</section>

	<section class="flex flex-col gap-4" aria-labelledby="build-heading">
		<h2
			id="build-heading"
			class="m-0 text-[22px] leading-tight font-semibold tracking-tight text-foreground"
		>
			Build &amp; Self-Host
		</h2>
		{@render cardGrid(buildCards)}
	</section>

	<section class="flex flex-col gap-4" aria-labelledby="quick-links-heading">
		<h2
			id="quick-links-heading"
			class="m-0 text-[22px] leading-tight font-semibold tracking-tight text-foreground"
		>
			Quick Links
		</h2>
		{@render cardGrid(quickLinkCards)}
	</section>
</div>
