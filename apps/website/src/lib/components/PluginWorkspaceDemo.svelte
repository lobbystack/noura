<script lang="ts">
	import type { Component } from 'svelte';
	import { asset } from '$app/paths';
	import * as Tabs from '$lib/components/ui/tabs';
	import type { Locale } from '$lib/i18n';
	import { cn } from '$lib/utils';

	import CalendarIcon from '$lib/components/icons/calendar.svelte';
	import CheckSquareIcon from '$lib/components/icons/check-square.svelte';
	import KanbanIcon from '$lib/components/icons/kanban.svelte';
	import MicIcon from '$lib/components/icons/mic.svelte';
	import RadioIcon from '$lib/components/icons/radio.svelte';
	import MessageSquareIcon from '$lib/components/icons/message-square.svelte';
	import StickyNoteIcon from '$lib/components/icons/sticky-note.svelte';

	let { locale = 'en' }: { locale?: Locale } = $props();

	type PluginId =
		'tasks' | 'projects' | 'calendar' | 'ai' | 'dictation' | 'transcription';

	type PresetId = 'simple' | 'student' | 'team' | 'full';

	interface PluginOption {
		id: PluginId;
		name: string;
		purpose: string;
		aiAction: string;
		icon: Component;
	}

	const plugins = $derived<ReadonlyArray<PluginOption>>(
		locale === 'fr'
			? [
					{
						id: 'tasks',
						name: 'Tâches',
						purpose: 'Boîte de réception et échéances',
						aiAction: 'créer et modifier des tâches',
						icon: CheckSquareIcon,
					},
					{
						id: 'projects',
						name: 'Projets',
						purpose: 'Tableaux liés aux dossiers',
						aiAction: 'déplacer des éléments de projet',
						icon: KanbanIcon,
					},
					{
						id: 'calendar',
						name: 'Calendrier',
						purpose: 'Événements et échéances',
						aiAction: 'consulter les événements planifiés',
						icon: CalendarIcon,
					},
					{
						id: 'ai',
						name: 'Clavardage IA',
						purpose: 'Clavardage et Orbs planifiés',
						aiAction: '',
						icon: MessageSquareIcon,
					},
					{
						id: 'dictation',
						name: 'Dictée',
						purpose: 'Saisie vocale locale',
						aiAction: 'utiliser les notes dictées',
						icon: MicIcon,
					},
					{
						id: 'transcription',
						name: 'Transcription',
						purpose: 'Notes de réunion et de cours',
						aiAction: 'résumer les transcriptions',
						icon: RadioIcon,
					},
				]
			: [
					{
						id: 'tasks',
						name: 'Tasks',
						purpose: 'Inbox and due dates',
						aiAction: 'create & update tasks',
						icon: CheckSquareIcon,
					},
					{
						id: 'projects',
						name: 'Projects',
						purpose: 'Boards tied to folders',
						aiAction: 'move project items',
						icon: KanbanIcon,
					},
					{
						id: 'calendar',
						name: 'Calendar',
						purpose: 'Events and deadlines',
						aiAction: 'check scheduled events',
						icon: CalendarIcon,
					},
					{
						id: 'ai',
						name: 'AI chat',
						purpose: 'Chat and scheduled Orbs',
						aiAction: '',
						icon: MessageSquareIcon,
					},
					{
						id: 'dictation',
						name: 'Dictation',
						purpose: 'Local voice typing',
						aiAction: 'use dictated notes',
						icon: MicIcon,
					},
					{
						id: 'transcription',
						name: 'Transcription',
						purpose: 'Meeting and lecture notes',
						aiAction: 'summarize transcripts',
						icon: RadioIcon,
					},
				],
	);

	const presets = $derived<
		Record<
			PresetId,
			{
				label: string;
				active: ReadonlyArray<PluginId>;
				screen: 'files' | 'calendar' | 'tasks' | 'ai';
				screenAlt: string;
			}
		>
	>(
		locale === 'fr'
			? {
					simple: {
						label: 'Notes simples',
						active: [],
						screen: 'files',
						screenAlt:
							'Éditeur Markdown épuré à côté de la barre latérale des fichiers',
					},
					student: {
						label: 'Étudiant',
						active: ['tasks', 'calendar', 'transcription'],
						screen: 'calendar',
						screenAlt:
							'Vue calendrier affichant cours, événements et dates d’examens',
					},
					team: {
						label: 'Petite équipe',
						active: ['tasks', 'projects', 'calendar', 'ai'],
						screen: 'tasks',
						screenAlt:
							'Tâches de projet regroupées par échéance avec panneau de détail',
					},
					full: {
						label: 'Complet',
						active: [
							'tasks',
							'projects',
							'calendar',
							'ai',
							'dictation',
							'transcription',
						],
						screen: 'ai',
						screenAlt:
							'Clavardage IA dans Noura lisant une note et créant une tâche planifiée',
					},
				}
			: {
					simple: {
						label: 'Simple notes',
						active: [],
						screen: 'files',
						screenAlt:
							'Clean Markdown note editor beside the workspace file sidebar',
					},
					student: {
						label: 'Student',
						active: ['tasks', 'calendar', 'transcription'],
						screen: 'calendar',
						screenAlt:
							'Calendar view displaying scheduled events and course deadlines',
					},
					team: {
						label: 'Small team',
						active: ['tasks', 'projects', 'calendar', 'ai'],
						screen: 'tasks',
						screenAlt: 'Project tasks grouped by due date with a detail pane',
					},
					full: {
						label: 'Full stack',
						active: [
							'tasks',
							'projects',
							'calendar',
							'ai',
							'dictation',
							'transcription',
						],
						screen: 'ai',
						screenAlt:
							'AI chat in Noura reading a note and creating a scheduled task',
					},
				},
	);

	let activePreset = $state<PresetId>('team');
	let enabled = $state<Record<PluginId, boolean>>({
		tasks: true,
		projects: true,
		calendar: true,
		ai: true,
		dictation: false,
		transcription: false,
	});

	function selectPreset(next: string) {
		if (
			next !== 'simple' &&
			next !== 'student' &&
			next !== 'team' &&
			next !== 'full'
		) {
			return;
		}
		activePreset = next;
		const set = new Set(presets[next].active);
		enabled = {
			tasks: set.has('tasks'),
			projects: set.has('projects'),
			calendar: set.has('calendar'),
			ai: set.has('ai'),
			dictation: set.has('dictation'),
			transcription: set.has('transcription'),
		};
	}

	function togglePlugin(id: PluginId) {
		enabled = { ...enabled, [id]: !enabled[id] };
	}

	const currentPreset = $derived(presets[activePreset]);
	const enabledPlugins = $derived(plugins.filter((p) => enabled[p.id]));

	const aiSummary = $derived.by(() => {
		if (!enabled.ai) {
			return locale === 'fr'
				? 'L’IA est désactivée pour ce dossier.'
				: 'AI is turned off for this folder.';
		}
		const extras = enabledPlugins
			.filter((p) => p.id !== 'ai' && p.aiAction)
			.map((p) => p.aiAction);
		if (locale === 'fr') {
			return extras.length === 0
				? 'L’IA lit et modifie vos notes Markdown; Noura demande avant toute action conséquente.'
				: `L’IA lit vos notes et peut ${extras.join(', ')}; Noura demande avant toute action conséquente.`;
		}
		return extras.length === 0
			? 'AI reads and edits Markdown notes, and Noura asks before consequential actions.'
			: `AI reads notes and can ${extras.join(', ')}; Noura asks before consequential actions.`;
	});

	const ui = $derived(
		locale === 'fr'
			? {
					ariaPresets: 'Préréglages d’espace',
					coreTitle: 'Fichiers et éditeur Markdown',
					coreSubtitle: 'Toujours inclus dans le cœur',
					coreTag: 'Cœur',
				}
			: {
					ariaPresets: 'Workspace presets',
					coreTitle: 'Files & Markdown editor',
					coreSubtitle: 'Always included in the core',
					coreTag: 'Core',
				},
	);
</script>

<div class="flex flex-col gap-6">
	<div class="flex justify-center">
		<Tabs.Root value={activePreset} onValueChange={selectPreset}>
			<Tabs.List
				aria-label={ui.ariaPresets}
				class="flex-wrap justify-center gap-1 rounded-2xl bg-card p-1 group-data-horizontal/tabs:h-auto sm:rounded-full"
			>
				{#each Object.entries(presets) as [id, preset] (id)}
					<Tabs.Trigger
						value={id}
						class="h-auto flex-none rounded-full px-4 py-2 text-sm font-medium"
					>
						{preset.label}
					</Tabs.Trigger>
				{/each}
			</Tabs.List>
		</Tabs.Root>
	</div>

	<div
		class="grid gap-8 rounded-3xl bg-gradient-to-b from-[#fbfbfe] to-[#f4f3f9] p-6 shadow-[0_0_0_1px_rgba(38,34,40,0.05)] md:p-8 lg:grid-cols-[0.88fr_1.12fr] lg:items-center"
	>
		<div class="flex flex-col">
			<div class="flex items-center justify-between gap-3 pb-3.5">
				<span class="flex items-center gap-3">
					<StickyNoteIcon class="size-4 shrink-0 text-foreground" />
					<span>
						<span class="block text-sm font-semibold text-foreground">
							{ui.coreTitle}
						</span>
						<span class="block text-xs text-muted-foreground">
							{ui.coreSubtitle}
						</span>
					</span>
				</span>
				<span class="text-xs font-medium text-muted-foreground"
					>{ui.coreTag}</span
				>
			</div>

			<div class="flex flex-col divide-y divide-border border-t border-border">
				{#each plugins as plugin (plugin.id)}
					{@const PluginIcon = plugin.icon}
					{@const isOn = enabled[plugin.id]}
					<button
						type="button"
						aria-pressed={isOn}
						onclick={() => togglePlugin(plugin.id)}
						class="flex cursor-pointer items-center justify-between gap-3 py-3 text-left transition-opacity hover:opacity-80"
					>
						<span class="flex min-w-0 items-center gap-3">
							<PluginIcon
								class={cn(
									'size-4 shrink-0 transition-colors',
									isOn ? 'text-foreground' : 'text-muted-foreground/60',
								)}
							/>
							<span class="min-w-0">
								<span
									class={cn(
										'block text-sm font-medium transition-colors',
										isOn ? 'text-foreground' : 'text-muted-foreground',
									)}
								>
									{plugin.name}
								</span>
								<span class="block text-xs text-muted-foreground">
									{plugin.purpose}
								</span>
							</span>
						</span>

						<span
							aria-hidden="true"
							class={cn(
								'flex h-5 w-9 shrink-0 items-center rounded-full p-0.5 transition-colors',
								isOn
									? 'justify-end bg-primary'
									: 'justify-start bg-foreground/15',
							)}
						>
							<span class="size-4 rounded-full bg-background shadow-xs"></span>
						</span>
					</button>
				{/each}
			</div>

			<p
				class="mt-4 mb-0 border-t border-border pt-4 text-xs leading-relaxed text-muted-foreground"
			>
				{aiSummary}
			</p>
		</div>

		<div
			class="overflow-hidden rounded-2xl bg-background p-2 shadow-[0_6px_28px_rgba(38,34,40,0.06)] ring-1 ring-[#262228]/[0.05]"
		>
			{#key currentPreset.screen}
				<img
					class="screen-fade block h-auto w-full rounded-xl"
					src={asset(`/screens/${currentPreset.screen}.webp`)}
					alt={currentPreset.screenAlt}
					width="2400"
					height="1560"
					loading="lazy"
					decoding="async"
				/>
			{/key}
		</div>
	</div>
</div>

<style>
	@keyframes screenFadeIn {
		from {
			opacity: 0.45;
			transform: translateY(4px) scale(0.992);
		}
		to {
			opacity: 1;
			transform: translateY(0) scale(1);
		}
	}

	.screen-fade {
		animation: screenFadeIn 320ms cubic-bezier(0.22, 1, 0.36, 1);
	}

	@media (prefers-reduced-motion: reduce) {
		.screen-fade {
			animation: none;
		}
	}
</style>
