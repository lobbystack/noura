<script lang="ts">
	import type { Component } from 'svelte';
	import { resolve } from '$app/paths';
	import * as Card from '$lib/components/ui/card';

	import BookOpenIcon from '$lib/components/icons/book-open.svelte';
	import BracesIcon from '$lib/components/icons/braces.svelte';
	import CalendarIcon from '$lib/components/icons/calendar.svelte';
	import CheckSquareIcon from '$lib/components/icons/check-square.svelte';
	import FileCodeIcon from '$lib/components/icons/file-code.svelte';
	import FolderTreeIcon from '$lib/components/icons/folder-tree.svelte';
	import KanbanIcon from '$lib/components/icons/kanban.svelte';
	import LayersIcon from '$lib/components/icons/layers.svelte';
	import LifeBuoyIcon from '$lib/components/icons/life-buoy.svelte';
	import LockIcon from '$lib/components/icons/lock.svelte';
	import MicIcon from '$lib/components/icons/mic.svelte';
	import NotebookPenIcon from '$lib/components/icons/notebook-pen.svelte';
	import OrbIcon from '$lib/components/icons/orb.svelte';
	import PlugIcon from '$lib/components/icons/plug.svelte';
	import PuzzleIcon from '$lib/components/icons/puzzle.svelte';
	import RocketIcon from '$lib/components/icons/rocket.svelte';
	import SearchIcon from '$lib/components/icons/search.svelte';
	import ServerIcon from '$lib/components/icons/server.svelte';
	import ShieldCheckIcon from '$lib/components/icons/shield-check.svelte';
	import TerminalIcon from '$lib/components/icons/terminal.svelte';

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
				'The open Markdown brain for your life or company, built on plugins so AI can manage everything in one folder.',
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
				'What lives in .noura/, how IDs survive moves, and how Noura handles external edits.',
			href: '/docs/getting-started/how-workspaces-work/',
			icon: FolderTreeIcon,
		},
		{
			title: 'Keyboard Shortcuts',
			description: 'Default shortcuts for macOS, Windows, and Linux.',
			href: '/docs/guide/keyboard-shortcuts/',
			icon: TerminalIcon,
		},
	];

	const exploreCards: ReadonlyArray<LandingCard> = [
		{
			title: 'Notes & Markdown',
			description: 'Write with the live editor, links, tables, and callouts.',
			href: '/docs/guide/notes-and-markdown/',
			icon: NotebookPenIcon,
		},
		{
			title: 'Files & Search',
			description:
				'Search file names and full text, ignore folders, and view PDFs and images.',
			href: '/docs/guide/files-and-search/',
			icon: SearchIcon,
		},
		{
			title: 'Tasks',
			description:
				'Capture tasks, filter views, and edit subtasks stored in Markdown.',
			href: '/docs/guide/tasks/',
			icon: CheckSquareIcon,
		},
		{
			title: 'Projects',
			description:
				'Group existing tasks and files into boards, lists, and project folders.',
			href: '/docs/guide/projects/',
			icon: KanbanIcon,
		},
		{
			title: 'Calendar',
			description:
				'Schedule events and see dated tasks by month, week, or day.',
			href: '/docs/guide/calendar/',
			icon: CalendarIcon,
		},
		{
			title: 'Voice',
			description:
				'Download local speech models to dictate and transcribe meetings offline.',
			href: '/docs/guide/dictation/',
			icon: MicIcon,
		},
		{
			title: 'AI & Orbs',
			description:
				'Let AI manage tasks, docs, memory, and custom plugins across your Markdown folder with tool approvals.',
			href: '/docs/guide/ai-chat/',
			icon: OrbIcon,
		},
		{
			title: 'Sync & Sharing',
			description:
				'Sync with end-to-end encryption, invite members, and share note links.',
			href: '/docs/guide/encrypted-sync/',
			icon: LockIcon,
		},
	];

	const pluginsAndSelfHostingCards: ReadonlyArray<LandingCard> = [
		{
			title: 'Plugins Overview',
			description:
				'Everything beyond files and the editor is a plugin. Manage built-in, community, or custom plugins per folder.',
			href: '/docs/plugins/overview/',
			icon: PuzzleIcon,
		},
		{
			title: 'Build a Plugin',
			description:
				'Extend Noura with new Markdown tools in TypeScript or Rust, or build plugins with Orbs.',
			href: '/docs/plugins/build/',
			icon: FileCodeIcon,
		},
		{
			title: 'Self-Hosting',
			description: 'Deploy the MIT sync server on SQLite or PostgreSQL.',
			href: '/docs/self-hosting/overview/',
			icon: ServerIcon,
		},
		{
			title: 'MCP Server',
			description: 'Connect desktop AI clients to your workspace over stdio.',
			href: '/docs/guide/mcp-server/',
			icon: PlugIcon,
		},
	];

	const referenceCards: ReadonlyArray<LandingCard> = [
		{
			title: 'Capabilities & Interfaces',
			description: 'Plugin permissions, runtime limits, and WIT interfaces.',
			href: '/docs/plugins/capabilities-and-interfaces/',
			icon: LayersIcon,
		},
		{
			title: 'Workspace Format',
			description: 'Layout of v1 folders, Markdown files, and sync v2.',
			href: '/docs/reference/workspace-format/',
			icon: BracesIcon,
		},
		{
			title: 'Architecture & Security',
			description: 'Crate boundaries, sandboxing, and the threat model.',
			href: '/docs/reference/architecture-and-security/',
			icon: ShieldCheckIcon,
		},
		{
			title: 'Troubleshooting',
			description:
				'Fix sync conflicts, stale indexes, diagnostics, and plugin errors.',
			href: '/docs/reference/troubleshooting/',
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
					<CardIcon class="mt-0.5 size-6 shrink-0 text-brand" />
					<Card.Header class="min-w-0 flex-1 gap-1 p-0">
						<Card.Title
							class="text-base leading-snug font-semibold text-foreground transition-colors group-hover:text-brand"
						>
							{card.title}
						</Card.Title>
						<Card.Description class="text-sm leading-relaxed">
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
			class="m-0 border-b border-border/70 pb-4 text-3xl leading-tight font-semibold tracking-tight text-foreground md:text-4xl"
		>
			Noura Documentation
		</h1>
		<div
			class="flex flex-col gap-3 text-base leading-relaxed text-muted-foreground"
		>
			<p class="m-0">
				Noura is the open, MIT-licensed workspace for humans and AI. Keep your
				personal second brain or company knowledge as plain Markdown files in
				one folder you own. Because everything is Markdown, AI can manage that
				folder directly to create and assign tasks, write docs, organize
				projects, and save what you want it to remember.
			</p>
			<p class="m-0">
				Everything beyond files and the editor is a plugin. Noura ships with eight
				built-in plugins (Tasks, Projects, Calendar, Graph, Dictation, Meeting
				Transcription, Chat, and Orbs), and you can expand it with community, custom, or
				Orb-built plugins for tools such as Pomodoro timers, team chat, calls,
				or CRMs. Connect external AI clients over MCP, or turn on optional
				end-to-end encrypted sync through Noura’s hosted service or your own
				server.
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
			class="m-0 text-2xl leading-tight font-semibold tracking-tight text-foreground"
		>
			Get Started
		</h2>
		{@render cardGrid(getStartedCards)}
	</section>

	<section class="flex flex-col gap-4" aria-labelledby="explore-heading">
		<h2
			id="explore-heading"
			class="m-0 text-2xl leading-tight font-semibold tracking-tight text-foreground"
		>
			Explore Noura
		</h2>
		{@render cardGrid(exploreCards)}
	</section>

	<section
		class="flex flex-col gap-4"
		aria-labelledby="plugins-self-hosting-heading"
	>
		<h2
			id="plugins-self-hosting-heading"
			class="m-0 text-2xl leading-tight font-semibold tracking-tight text-foreground"
		>
			Plugins &amp; Self-Hosting
		</h2>
		{@render cardGrid(pluginsAndSelfHostingCards)}
	</section>

	<section class="flex flex-col gap-4" aria-labelledby="reference-heading">
		<h2
			id="reference-heading"
			class="m-0 text-2xl leading-tight font-semibold tracking-tight text-foreground"
		>
			Reference &amp; Help
		</h2>
		{@render cardGrid(referenceCards)}
	</section>
</div>
