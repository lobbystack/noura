<script lang="ts">
	import type { Component } from 'svelte';
	import type { Locale } from '$lib/i18n';

	import ArrowDownIcon from '$lib/components/icons/arrow-down.svelte';
	import CalendarIcon from '$lib/components/icons/calendar.svelte';
	import CheckSquareIcon from '$lib/components/icons/check-square.svelte';
	import KanbanIcon from '$lib/components/icons/kanban.svelte';
	import MessageSquareIcon from '$lib/components/icons/message-square.svelte';
	import MicIcon from '$lib/components/icons/mic.svelte';
	import OrbIcon from '$lib/components/icons/orb.svelte';
	import RadioIcon from '$lib/components/icons/radio.svelte';
	import StickyNoteIcon from '$lib/components/icons/sticky-note.svelte';

	interface ConvergenceItem {
		label: string;
		meta: string;
		icon: Component;
	}

	let { locale = 'en' }: { locale?: Locale } = $props();

	const copyByLocale: Record<
		Locale,
		{
			heading: [string, string];
			intro: string;
			beforeLabel: string;
			beforeFooter: string;
			afterLabel: string;
			aiBar: string;
			beforeItems: ReadonlyArray<ConvergenceItem>;
			afterItems: ReadonlyArray<ConvergenceItem>;
		}
	> = {
		en: {
			heading: ['One shared brain', 'for your team and agents.'],
			intro:
				'Company docs, tasks, projects, calendars, call transcripts, and AI chats usually sit in separate proprietary silos. Noura puts all of them into one portable Markdown folder that both your team and your agents can work in directly.',
			beforeLabel: 'Before · Disconnected cloud silos',
			beforeFooter:
				'Split tabs, rising seat bills, and agents guessing without full context.',
			afterLabel: 'After · One portable Markdown folder',
			aiBar:
				'Every file is plain Markdown. Your team and long-running agents work from the same live folder.',
			beforeItems: [
				{
					label: 'Team wiki',
					meta: 'Locked cloud database',
					icon: StickyNoteIcon,
				},
				{
					label: 'Task tracker',
					meta: 'Separate seat fee',
					icon: CheckSquareIcon,
				},
				{
					label: 'Project boards',
					meta: 'Disconnected from docs',
					icon: KanbanIcon,
				},
				{
					label: 'Calendar',
					meta: 'Invisible to agents',
					icon: CalendarIcon,
				},
				{
					label: 'Meeting recorder',
					meta: 'Trapped transcripts',
					icon: RadioIcon,
				},
				{
					label: 'AI chat tools',
					meta: 'Copy-pasting context',
					icon: MessageSquareIcon,
				},
			],
			afterItems: [
				{
					label: 'Notes & docs',
					meta: 'Core',
					icon: StickyNoteIcon,
				},
				{
					label: 'Tasks',
					meta: 'Plugin',
					icon: CheckSquareIcon,
				},
				{
					label: 'Projects',
					meta: 'Plugin',
					icon: KanbanIcon,
				},
				{
					label: 'Calendar',
					meta: 'Plugin',
					icon: CalendarIcon,
				},
				{
					label: 'Voice & calls',
					meta: 'Plugin',
					icon: MicIcon,
				},
				{
					label: 'Chat & Orbs',
					meta: 'Plugins',
					icon: OrbIcon,
				},
			],
		},
		fr: {
			heading: ['Un cerveau partagé', 'pour votre équipe et vos agents.'],
			intro:
				'Documents internes, tâches, projets, calendriers, transcriptions d’appels et discussions IA vivent d’ordinaire dans des silos propriétaires séparés. Noura réunit tout cela dans un seul dossier Markdown portable où votre équipe et vos agents agissent ensemble.',
			beforeLabel: 'Avant · Silos infonuagiques séparés',
			beforeFooter:
				'Onglets dispersés, factures par siège qui grimpent et agents privés du contexte complet.',
			afterLabel: 'Après · Un seul dossier Markdown portable',
			aiBar:
				'Chaque fichier est en Markdown ordinaire. Votre équipe et vos agents autonomes travaillent sur le même dossier vivant.',
			beforeItems: [
				{
					label: 'Wiki d’équipe',
					meta: 'Base fermée en ligne',
					icon: StickyNoteIcon,
				},
				{
					label: 'Suivi de tâches',
					meta: 'Frais par siège',
					icon: CheckSquareIcon,
				},
				{
					label: 'Tableaux de projet',
					meta: 'Coupés des documents',
					icon: KanbanIcon,
				},
				{
					label: 'Calendrier',
					meta: 'Invisible aux agents',
					icon: CalendarIcon,
				},
				{
					label: 'Enregistreur d’appels',
					meta: 'Transcriptions verrouillées',
					icon: RadioIcon,
				},
				{
					label: 'Clavardages IA',
					meta: 'Contexte copié à la main',
					icon: MessageSquareIcon,
				},
			],
			afterItems: [
				{
					label: 'Notes et documents',
					meta: 'Cœur',
					icon: StickyNoteIcon,
				},
				{
					label: 'Tâches',
					meta: 'Extension',
					icon: CheckSquareIcon,
				},
				{
					label: 'Projets',
					meta: 'Extension',
					icon: KanbanIcon,
				},
				{
					label: 'Calendrier',
					meta: 'Extension',
					icon: CalendarIcon,
				},
				{
					label: 'Voix et appels',
					meta: 'Extension',
					icon: MicIcon,
				},
				{
					label: 'Chat et Orbs',
					meta: 'Extensions',
					icon: OrbIcon,
				},
			],
		},
		es: {
			heading: ['Un cerebro compartido', 'para tu equipo y tus agentes.'],
			intro:
				'Los documentos de empresa, tareas, proyectos, calendarios, transcripciones y chats de IA suelen vivir en silos propietarios separados. Noura reúne todo en una carpeta Markdown portable donde tanto tu equipo como tus agentes trabajan directamente.',
			beforeLabel: 'Antes · Silos cerrados en la nube',
			beforeFooter:
				'Pestañas repartidas, cuotas crecientes por usuario y agentes adivinando sin el contexto completo.',
			afterLabel: 'Después · Una sola carpeta Markdown portable',
			aiBar:
				'Cada archivo es Markdown plano. Tu equipo y tus agentes autónomos trabajan desde la misma carpeta viva.',
			beforeItems: [
				{
					label: 'Wiki de equipo',
					meta: 'Base cerrada en la nube',
					icon: StickyNoteIcon,
				},
				{
					label: 'Gestor de tareas',
					meta: 'Cuota por usuario',
					icon: CheckSquareIcon,
				},
				{
					label: 'Tableros de proyecto',
					meta: 'Separados de los docs',
					icon: KanbanIcon,
				},
				{
					label: 'Calendario',
					meta: 'Invisible para agentes',
					icon: CalendarIcon,
				},
				{
					label: 'Grabadora de llamadas',
					meta: 'Transcripciones cerradas',
					icon: RadioIcon,
				},
				{
					label: 'Chats de IA',
					meta: 'Contexto copiado a mano',
					icon: MessageSquareIcon,
				},
			],
			afterItems: [
				{
					label: 'Notas y docs',
					meta: 'Núcleo',
					icon: StickyNoteIcon,
				},
				{
					label: 'Tareas',
					meta: 'Plugin',
					icon: CheckSquareIcon,
				},
				{
					label: 'Proyectos',
					meta: 'Plugin',
					icon: KanbanIcon,
				},
				{
					label: 'Calendario',
					meta: 'Plugin',
					icon: CalendarIcon,
				},
				{
					label: 'Voz y llamadas',
					meta: 'Plugin',
					icon: MicIcon,
				},
				{
					label: 'Chat y Orbs',
					meta: 'Plugins',
					icon: OrbIcon,
				},
			],
		},
	};
	const copy = $derived(copyByLocale[locale]);
</script>

<section
	class="mx-auto max-w-[1040px] px-6 py-24 md:py-28"
	aria-labelledby="convergence-heading"
>
	<div class="mb-12 grid gap-6 md:grid-cols-[1.05fr_0.95fr] md:items-center">
		<h2
			id="convergence-heading"
			class="m-0 text-[clamp(32px,4.2vw,46px)] leading-[1.08] font-[550] tracking-[-0.04em] text-balance"
		>
			<span class="text-foreground">{copy.heading[0]}</span>{' '}
			<span class="text-muted-foreground">{copy.heading[1]}</span>
		</h2>
		<p class="m-0 text-base leading-relaxed text-muted-foreground">
			{copy.intro}
		</p>
	</div>

	<div class="grid gap-6 lg:grid-cols-[1fr_56px_1fr] lg:items-center">
		<div
			class="rounded-3xl bg-background p-8 shadow-[0_0_0_1px_rgba(38,34,40,0.06)]"
		>
			<p class="mb-5 text-sm font-semibold text-muted-foreground">
				{copy.beforeLabel}
			</p>
			<ul class="m-0 flex list-none flex-col divide-y divide-border p-0">
				{#each copy.beforeItems as item (item.label)}
					{@const ItemIcon = item.icon}
					<li
						class="flex items-center justify-between gap-4 py-3 first:pt-0 last:pb-0"
					>
						<span
							class="flex items-center gap-3 text-sm font-medium text-foreground"
						>
							<ItemIcon class="size-4 shrink-0 text-muted-foreground" />
							<span>{item.label}</span>
						</span>
						<span class="text-xs text-muted-foreground">{item.meta}</span>
					</li>
				{/each}
			</ul>
			<p class="mt-5 mb-0 text-xs leading-relaxed text-muted-foreground">
				{copy.beforeFooter}
			</p>
		</div>

		<div class="flex items-center justify-center">
			<svg
				class="hidden h-[240px] w-14 overflow-visible lg:block"
				viewBox="0 0 56 240"
				fill="none"
				aria-hidden="true"
			>
				<path
					d="M0 20 C 24 20, 24 120, 48 120"
					stroke="var(--border)"
					stroke-width="1.25"
				/>
				<path
					class="flow-pulse flow-delay-0"
					d="M0 20 C 24 20, 24 120, 48 120"
					stroke="var(--lavender)"
					stroke-width="1.75"
					stroke-linecap="round"
				/>
				<path
					d="M0 60 C 24 60, 24 120, 48 120"
					stroke="var(--border)"
					stroke-width="1.25"
				/>
				<path
					class="flow-pulse flow-delay-1"
					d="M0 60 C 24 60, 24 120, 48 120"
					stroke="var(--lavender)"
					stroke-width="1.75"
					stroke-linecap="round"
				/>
				<path
					d="M0 100 C 24 100, 24 120, 48 120"
					stroke="var(--lavender)"
					stroke-opacity="0.35"
					stroke-width="1.25"
				/>
				<path
					class="flow-pulse flow-delay-2"
					d="M0 100 C 24 100, 24 120, 48 120"
					stroke="var(--lavender)"
					stroke-width="1.75"
					stroke-linecap="round"
				/>
				<path
					d="M0 140 C 24 140, 24 120, 48 120"
					stroke="var(--lavender)"
					stroke-opacity="0.35"
					stroke-width="1.25"
				/>
				<path
					class="flow-pulse flow-delay-3"
					d="M0 140 C 24 140, 24 120, 48 120"
					stroke="var(--lavender)"
					stroke-width="1.75"
					stroke-linecap="round"
				/>
				<path
					d="M0 180 C 24 180, 24 120, 48 120"
					stroke="var(--border)"
					stroke-width="1.25"
				/>
				<path
					class="flow-pulse flow-delay-4"
					d="M0 180 C 24 180, 24 120, 48 120"
					stroke="var(--lavender)"
					stroke-width="1.75"
					stroke-linecap="round"
				/>
				<path
					d="M0 220 C 24 220, 24 120, 48 120"
					stroke="var(--border)"
					stroke-width="1.25"
				/>
				<path
					class="flow-pulse flow-delay-5"
					d="M0 220 C 24 220, 24 120, 48 120"
					stroke="var(--lavender)"
					stroke-width="1.75"
					stroke-linecap="round"
				/>
				<path
					d="M43 115 L49 120 L43 125"
					stroke="var(--lavender)"
					stroke-width="1.75"
					stroke-linecap="round"
					stroke-linejoin="round"
				/>
			</svg>
			<span
				class="flex size-8 items-center justify-center rounded-full bg-secondary text-brand lg:hidden"
			>
				<ArrowDownIcon class="size-4" />
			</span>
		</div>

		<div
			class="rounded-3xl bg-gradient-to-br from-[#f3f2fd] to-[#ebe8fc] p-8 shadow-[0_0_0_1px_rgba(151,142,255,0.18)]"
		>
			<p class="mb-5 text-sm font-semibold text-foreground">
				{copy.afterLabel}
			</p>

			<ul
				class="m-0 flex list-none flex-col divide-y divide-foreground/[0.07] p-0"
			>
				{#each copy.afterItems as item (item.label)}
					{@const ItemIcon = item.icon}
					<li
						class="flex items-center justify-between gap-4 py-3 first:pt-0 last:pb-0"
					>
						<span
							class="flex items-center gap-3 text-sm font-medium text-foreground"
						>
							<ItemIcon class="size-4 shrink-0 text-brand" />
							<span>{item.label}</span>
						</span>
						<span class="text-xs font-medium text-muted-foreground">
							{item.meta}
						</span>
					</li>
				{/each}
			</ul>

			<p
				class="mt-5 mb-0 flex items-start gap-2 text-xs leading-relaxed text-foreground/80"
			>
				<OrbIcon class="mt-0.5 size-3.5 shrink-0 text-brand" />
				<span>{copy.aiBar}</span>
			</p>
		</div>
	</div>
</section>

<style>
	@keyframes convergeFlow {
		0% {
			stroke-dashoffset: 160;
			opacity: 0;
		}
		20% {
			opacity: 0.85;
		}
		80% {
			opacity: 0.85;
		}
		100% {
			stroke-dashoffset: -160;
			opacity: 0;
		}
	}

	.flow-pulse {
		stroke-dasharray: 24 140;
		stroke-dashoffset: 160;
		animation: convergeFlow 3.4s cubic-bezier(0.4, 0, 0.2, 1) infinite;
	}

	.flow-delay-0 {
		animation-delay: 0s;
	}
	.flow-delay-1 {
		animation-delay: 0.45s;
	}
	.flow-delay-2 {
		animation-delay: 0.9s;
	}
	.flow-delay-3 {
		animation-delay: 1.35s;
	}
	.flow-delay-4 {
		animation-delay: 1.8s;
	}
	.flow-delay-5 {
		animation-delay: 2.25s;
	}

	@media (prefers-reduced-motion: reduce) {
		.flow-pulse {
			display: none;
		}
	}
</style>
