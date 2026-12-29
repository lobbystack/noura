<script lang="ts">
	import type { Component } from 'svelte';
	import { asset } from '$app/paths';
	import * as Tabs from '$lib/components/ui/tabs';
	import type { Locale } from '$lib/i18n';
	import { cn } from '$lib/utils';

	import CalendarIcon from '$lib/components/icons/calendar.svelte';
	import CheckSquareIcon from '$lib/components/icons/check-square.svelte';
	import GraphIcon from '$lib/components/icons/graph.svelte';
	import KanbanIcon from '$lib/components/icons/kanban.svelte';
	import MessageSquareIcon from '$lib/components/icons/message-square.svelte';
	import MicIcon from '$lib/components/icons/mic.svelte';
	import OrbIcon from '$lib/components/icons/orb.svelte';
	import RadioIcon from '$lib/components/icons/radio.svelte';
	import StickyNoteIcon from '$lib/components/icons/sticky-note.svelte';

	let { locale = 'en' }: { locale?: Locale } = $props();

	type PluginId =
		| 'tasks'
		| 'projects'
		| 'calendar'
		| 'graph'
		| 'chat'
		| 'orbs'
		| 'dictation'
		| 'transcription';

	type PresetId = 'team' | 'simple' | 'solo' | 'full';

	interface PluginOption {
		id: PluginId;
		name: string;
		purpose: string;
		icon: Component;
	}

	const pluginsByLocale: Record<Locale, ReadonlyArray<PluginOption>> = {
		en: [
			{
				id: 'tasks',
				name: 'Tasks',
				purpose: 'Owners, priorities, and due dates',
				icon: CheckSquareIcon,
			},
			{
				id: 'projects',
				name: 'Projects',
				purpose: 'Boards tied to folders',
				icon: KanbanIcon,
			},
			{
				id: 'calendar',
				name: 'Calendar',
				purpose: 'Events and deadlines',
				icon: CalendarIcon,
			},
			{
				id: 'graph',
				name: 'Graph',
				purpose: 'Links between your files',
				icon: GraphIcon,
			},
			{
				id: 'chat',
				name: 'Chat',
				purpose: 'Interactive workspace harness',
				icon: MessageSquareIcon,
			},
			{
				id: 'orbs',
				name: 'Orbs',
				purpose: 'Scheduled autonomous agents',
				icon: OrbIcon,
			},
			{
				id: 'dictation',
				name: 'Dictation',
				purpose: 'Local voice typing',
				icon: MicIcon,
			},
			{
				id: 'transcription',
				name: 'Transcription',
				purpose: 'Meeting and call transcripts',
				icon: RadioIcon,
			},
		],
		fr: [
			{
				id: 'tasks',
				name: 'Tâches',
				purpose: 'Responsables, priorités et échéances',
				icon: CheckSquareIcon,
			},
			{
				id: 'projects',
				name: 'Projets',
				purpose: 'Tableaux liés aux dossiers',
				icon: KanbanIcon,
			},
			{
				id: 'calendar',
				name: 'Calendrier',
				purpose: 'Événements et échéances',
				icon: CalendarIcon,
			},
			{
				id: 'graph',
				name: 'Graphe',
				purpose: 'Liens entre vos fichiers',
				icon: GraphIcon,
			},
			{
				id: 'chat',
				name: 'Chat',
				purpose: 'Assistant interactif sur vos fichiers',
				icon: MessageSquareIcon,
			},
			{
				id: 'orbs',
				name: 'Orbs',
				purpose: 'Agents autonomes planifiés',
				icon: OrbIcon,
			},
			{
				id: 'dictation',
				name: 'Dictée',
				purpose: 'Saisie vocale locale',
				icon: MicIcon,
			},
			{
				id: 'transcription',
				name: 'Transcription',
				purpose: 'Notes de réunion et d’appels',
				icon: RadioIcon,
			},
		],
		es: [
			{
				id: 'tasks',
				name: 'Tareas',
				purpose: 'Responsables, prioridades y vencimientos',
				icon: CheckSquareIcon,
			},
			{
				id: 'projects',
				name: 'Proyectos',
				purpose: 'Tableros ligados a carpetas',
				icon: KanbanIcon,
			},
			{
				id: 'calendar',
				name: 'Calendario',
				purpose: 'Eventos y plazos',
				icon: CalendarIcon,
			},
			{
				id: 'graph',
				name: 'Grafo',
				purpose: 'Enlaces entre tus archivos',
				icon: GraphIcon,
			},
			{
				id: 'chat',
				name: 'Chat',
				purpose: 'Asistente interactivo sobre tus archivos',
				icon: MessageSquareIcon,
			},
			{
				id: 'orbs',
				name: 'Orbs',
				purpose: 'Agentes autónomos programados',
				icon: OrbIcon,
			},
			{
				id: 'dictation',
				name: 'Dictado',
				purpose: 'Dictado por voz local',
				icon: MicIcon,
			},
			{
				id: 'transcription',
				name: 'Transcripción',
				purpose: 'Notas de reuniones y llamadas',
				icon: RadioIcon,
			},
		],
	};

	const plugins = $derived(pluginsByLocale[locale]);

	const presetsByLocale: Record<
		Locale,
		Record<
			PresetId,
			{
				label: string;
				active: ReadonlyArray<PluginId>;
				screen: 'files' | 'calendar' | 'tasks' | 'ai';
				screenAlt: string;
			}
		>
	> = {
		en: {
			team: {
				label: 'Team + AI',
				active: ['tasks', 'projects', 'calendar', 'chat', 'orbs'],
				screen: 'ai',
				screenAlt:
					'Noura AI working on team relaunch tasks and creating a new task file directly in the folder',
			},
			simple: {
				label: 'Simple notes',
				active: [],
				screen: 'files',
				screenAlt:
					'Clean Markdown note editor beside the workspace file sidebar',
			},
			solo: {
				label: 'Solo builder',
				active: ['tasks', 'calendar', 'chat', 'orbs', 'dictation'],
				screen: 'tasks',
				screenAlt: 'Project tasks grouped by due date with a detail pane',
			},
			full: {
				label: 'Full workspace',
				active: [
					'tasks',
					'projects',
					'calendar',
					'graph',
					'chat',
					'orbs',
					'dictation',
					'transcription',
				],
				screen: 'calendar',
				screenAlt:
					'Calendar view displaying scheduled events and project deadlines',
			},
		},
		fr: {
			team: {
				label: 'Équipe + IA',
				active: ['tasks', 'projects', 'calendar', 'chat', 'orbs'],
				screen: 'ai',
				screenAlt:
					'L’IA de Noura lisant une note d’équipe et ajoutant une tâche planifiée dans le dossier',
			},
			simple: {
				label: 'Notes simples',
				active: [],
				screen: 'files',
				screenAlt:
					'Éditeur Markdown épuré à côté de la barre latérale des fichiers',
			},
			solo: {
				label: 'Créateur solo',
				active: ['tasks', 'calendar', 'chat', 'orbs', 'dictation'],
				screen: 'tasks',
				screenAlt:
					'Tâches de projet regroupées par échéance avec panneau de détail',
			},
			full: {
				label: 'Espace complet',
				active: [
					'tasks',
					'projects',
					'calendar',
					'graph',
					'chat',
					'orbs',
					'dictation',
					'transcription',
				],
				screen: 'calendar',
				screenAlt:
					'Vue calendrier affichant événements d’équipe et échéances de projets',
			},
		},
		es: {
			team: {
				label: 'Equipo + IA',
				active: ['tasks', 'projects', 'calendar', 'chat', 'orbs'],
				screen: 'ai',
				screenAlt:
					'La IA de Noura leyendo una nota de equipo y creando una tarea programada en la carpeta',
			},
			simple: {
				label: 'Notas simples',
				active: [],
				screen: 'files',
				screenAlt:
					'Editor de Markdown limpio junto a la barra lateral de archivos',
			},
			solo: {
				label: 'Creador solo',
				active: ['tasks', 'calendar', 'chat', 'orbs', 'dictation'],
				screen: 'tasks',
				screenAlt:
					'Tareas de proyecto agrupadas por vencimiento con panel de detalle',
			},
			full: {
				label: 'Espacio completo',
				active: [
					'tasks',
					'projects',
					'calendar',
					'graph',
					'chat',
					'orbs',
					'dictation',
					'transcription',
				],
				screen: 'calendar',
				screenAlt:
					'Vista de calendario con eventos de equipo y fechas de entrega',
			},
		},
	};

	const presets = $derived(presetsByLocale[locale]);

	let activePreset = $state<PresetId>('team');
	let enabled = $state<Record<PluginId, boolean>>({
		tasks: true,
		projects: true,
		calendar: true,
		graph: false,
		chat: true,
		orbs: true,
		dictation: false,
		transcription: false,
	});

	function selectPreset(next: string) {
		if (
			next !== 'team' &&
			next !== 'simple' &&
			next !== 'solo' &&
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
			graph: set.has('graph'),
			chat: set.has('chat'),
			orbs: set.has('orbs'),
			dictation: set.has('dictation'),
			transcription: set.has('transcription'),
		};
	}

	function togglePlugin(id: PluginId) {
		enabled = { ...enabled, [id]: !enabled[id] };
	}

	const currentPreset = $derived(presets[activePreset]);

	const uiByLocale: Record<
		Locale,
		{
			ariaPresets: string;
			coreTitle: string;
			coreSubtitle: string;
			coreTag: string;
		}
	> = {
		en: {
			ariaPresets: 'Workspace presets',
			coreTitle: 'Files & Markdown editor',
			coreSubtitle: 'Always included in the core',
			coreTag: 'Core',
		},
		fr: {
			ariaPresets: 'Préréglages d’espace',
			coreTitle: 'Fichiers et éditeur Markdown',
			coreSubtitle: 'Toujours inclus dans le cœur',
			coreTag: 'Cœur',
		},
		es: {
			ariaPresets: 'Configuraciones predefinidas',
			coreTitle: 'Archivos y editor Markdown',
			coreSubtitle: 'Siempre incluido en el núcleo',
			coreTag: 'Núcleo',
		},
	};
	const ui = $derived(uiByLocale[locale]);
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
			<div class="flex items-center justify-between gap-3 pb-3">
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
						class="flex cursor-pointer items-center justify-between gap-3 py-2.5 text-left transition-opacity hover:opacity-80"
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
									? 'justify-end bg-brand'
									: 'justify-start bg-foreground/15',
							)}
						>
							<span class="size-4 rounded-full bg-background shadow-xs"></span>
						</span>
					</button>
				{/each}
			</div>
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
