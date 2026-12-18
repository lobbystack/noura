<script lang="ts">
	import type { Component } from 'svelte';
	import { resolve } from '$app/paths';
	import * as Card from '$lib/components/ui/card';

	import BookOpenIcon from '$lib/components/icons/book-open.svelte';
	import BracesIcon from '$lib/components/icons/braces.svelte';
	import FileCodeIcon from '$lib/components/icons/file-code.svelte';
	import FolderTreeIcon from '$lib/components/icons/folder-tree.svelte';
	import LayersIcon from '$lib/components/icons/layers.svelte';
	import LockIcon from '$lib/components/icons/lock.svelte';
	import NotebookPenIcon from '$lib/components/icons/notebook-pen.svelte';
	import PlugIcon from '$lib/components/icons/plug.svelte';
	import PuzzleIcon from '$lib/components/icons/puzzle.svelte';
	import RocketIcon from '$lib/components/icons/rocket.svelte';
	import ServerIcon from '$lib/components/icons/server.svelte';
	import ShieldCheckIcon from '$lib/components/icons/shield-check.svelte';

	interface LandingCard {
		title: string;
		description: string;
		href: string;
		icon: Component;
	}

	const getStartedCards: ReadonlyArray<LandingCard> = [
		{
			title: 'What is Noura',
			description:
				'See how plain files, a small Rust core, plugins, AI, and encrypted sync fit together.',
			href: '/docs/getting-started/what-is-noura/',
			icon: BookOpenIcon,
		},
		{
			title: 'Install and Start',
			description: 'Download Noura, open your first folder, and write a note.',
			href: '/docs/getting-started/quickstart/',
			icon: RocketIcon,
		},
		{
			title: 'How Workspaces Work',
			description:
				'Learn what lives in .noura/, how IDs survive moves, and how conflicts merge.',
			href: '/docs/getting-started/how-workspaces-work/',
			icon: FolderTreeIcon,
		},
		{
			title: 'Plugins',
			description:
				'Enable built-in workflows, install plugins, and manage permissions.',
			href: '/docs/plugins/overview/',
			icon: PuzzleIcon,
		},
	];

	const buildCards: ReadonlyArray<LandingCard> = [
		{
			title: 'Build a Plugin',
			description:
				'Create, test, and package a WebAssembly plugin in TypeScript or Rust.',
			href: '/docs/plugins/build/',
			icon: FileCodeIcon,
		},
		{
			title: 'Capabilities & Interfaces',
			description: 'Plugin permissions, runtime limits, and WIT interfaces.',
			href: '/docs/plugins/capabilities-and-interfaces/',
			icon: LayersIcon,
		},
		{
			title: 'MCP Server',
			description: 'Connect desktop AI clients to your workspace over stdio.',
			href: '/docs/developers/mcp-server/',
			icon: PlugIcon,
		},
		{
			title: 'Self-Hosting Server',
			description: 'Deploy the MIT sync server on SQLite or PostgreSQL.',
			href: '/docs/self-hosting/overview/',
			icon: ServerIcon,
		},
	];

	const quickLinkCards: ReadonlyArray<LandingCard> = [
		{
			title: 'Notes & Markdown',
			description: 'Write with the live editor, links, tables, and callouts.',
			href: '/docs/guide/notes-and-markdown/',
			icon: NotebookPenIcon,
		},
		{
			title: 'Encrypted Sync',
			description:
				'Sync across devices with end-to-end encryption and shared roles.',
			href: '/docs/guide/encrypted-sync/',
			icon: LockIcon,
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
	<header class="flex flex-col gap-4">
		<h1
			class="m-0 border-b border-border/70 pb-4 text-[28px] leading-tight font-semibold tracking-tight text-foreground md:text-[32px]"
		>
			Noura Documentation
		</h1>
		<div
			class="flex flex-col gap-3 text-[15px] leading-[1.65] text-muted-foreground"
		>
			<p class="m-0">
				Noura is an open-source, local-first workspace for humans and AI. Your
				notes, tasks, projects, calendars, dictation, meeting transcripts, and
				AI chats live as ordinary files on your computer under the MIT license.
			</p>
			<p class="m-0">
				Start locally with no account, enable built-in WebAssembly plugins per
				workspace, and connect AI providers or the MCP server when you want
				them. When you need cross-device sync or collaboration, turn on optional
				end-to-end encrypted sync using Noura’s hosted service or your own
				self-hosted server.
			</p>
			<p class="m-0">
				Every page is also available as Markdown for agents, listed in
				<a
					href={resolve('/llms.txt')}
					class="font-medium text-brand underline decoration-brand/35 underline-offset-3 transition-colors hover:decoration-brand"
				>
					LLMs.txt
				</a>.
			</p>
		</div>
	</header>

	<section class="flex flex-col gap-4" aria-labelledby="get-started-heading">
		<h2
			id="get-started-heading"
			class="m-0 text-[22px] leading-tight font-semibold tracking-tight text-foreground"
		>
			Get Familiar with Noura
		</h2>
		{@render cardGrid(getStartedCards)}
		<p class="m-0 text-[13.5px] leading-relaxed text-muted-foreground">
			Also explore
			<a
				href="/docs/guide/tasks-projects-calendar/"
				class="font-medium text-brand underline decoration-brand/35 underline-offset-3 transition-colors hover:decoration-brand"
			>
				Tasks, Projects &amp; Calendar
			</a>,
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
			</a>,
			<a
				href="/docs/getting-started/keyboard-shortcuts/"
				class="font-medium text-brand underline decoration-brand/35 underline-offset-3 transition-colors hover:decoration-brand"
			>
				Keyboard Shortcuts
			</a>, and
			<a
				href="/docs/guide/troubleshooting/"
				class="font-medium text-brand underline decoration-brand/35 underline-offset-3 transition-colors hover:decoration-brand"
			>
				Troubleshooting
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
