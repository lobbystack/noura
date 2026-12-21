<script lang="ts">
	import type { Component } from 'svelte';
	import type { Locale } from '$lib/i18n';

	import ArrowDownIcon from '$lib/components/icons/arrow-down.svelte';
	import CalendarIcon from '$lib/components/icons/calendar.svelte';
	import CheckSquareIcon from '$lib/components/icons/check-square.svelte';
	import KanbanIcon from '$lib/components/icons/kanban.svelte';
	import MicIcon from '$lib/components/icons/mic.svelte';
	import RadioIcon from '$lib/components/icons/radio.svelte';
	import MessageSquareIcon from '$lib/components/icons/message-square.svelte';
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
			heading: ['Replace scattered apps', 'with one open Markdown folder.'],
			intro:
				'Notes, tasks, projects, calendars, dictation, and transcripts usually live in separate closed databases. Noura starts by bringing all six into one plain Markdown folder. Add more plugins over time for Pomodoro timers, team chat, calls, or custom company tools.',
			beforeLabel: 'Before · Separate apps',
			beforeFooter:
				'Closed databases, split tabs, and an AI that can only see a fraction of your life or company.',
			afterLabel: 'After · One Markdown folder, open to any plugin',
			aiBar:
				'Because every file is Markdown, AI works across the whole folder to create tasks, write docs, and save what you want it to remember.',
			beforeItems: [
				{
					label: 'Notes app',
					meta: 'Locked database',
					icon: StickyNoteIcon,
				},
				{
					label: 'To-do app',
					meta: 'Separate account',
					icon: CheckSquareIcon,
				},
				{
					label: 'Project tool',
					meta: 'Cloud silo',
					icon: KanbanIcon,
				},
				{
					label: 'Calendar app',
					meta: 'Split context',
					icon: CalendarIcon,
				},
				{
					label: 'Dictation tool',
					meta: 'Extra subscription',
					icon: MicIcon,
				},
				{
					label: 'Meeting recorder',
					meta: 'Locked transcripts',
					icon: RadioIcon,
				},
			],
			afterItems: [
				{
					label: 'Notes',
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
					label: 'Dictation',
					meta: 'Plugin',
					icon: MicIcon,
				},
				{
					label: 'Transcription',
					meta: 'Plugin',
					icon: RadioIcon,
				},
			],
		},
		fr: {
			heading: [
				'Remplacez vos outils épars',
				'par un dossier Markdown ouvert.',
			],
			intro:
				'Notes, tâches, projets, calendriers, dictée et transcriptions vivent souvent dans des bases fermées et séparées. Noura réunit d’abord ces six outils dans un seul dossier Markdown. Ajoutez ensuite des extensions pour un minuteur Pomodoro, un clavardage d’équipe, des appels ou des outils internes.',
			beforeLabel: 'Avant · Outils séparés',
			beforeFooter:
				'Bases fermées, onglets éparpillés et une IA qui ne voit qu’une fraction de votre vie ou de votre entreprise.',
			afterLabel: 'Après · Un dossier Markdown, ouvert aux extensions',
			aiBar:
				'Comme chaque fichier est en Markdown, l’IA agit dans tout le dossier pour créer des tâches, rédiger des documents et retenir ce qui compte.',
			beforeItems: [
				{
					label: 'App de notes',
					meta: 'Base propriétaire',
					icon: StickyNoteIcon,
				},
				{
					label: 'App de tâches',
					meta: 'Compte séparé',
					icon: CheckSquareIcon,
				},
				{
					label: 'Outil projet',
					meta: 'Silo infonuagique',
					icon: KanbanIcon,
				},
				{
					label: 'Calendrier',
					meta: 'Contexte isolé',
					icon: CalendarIcon,
				},
				{
					label: 'Dictée vocale',
					meta: 'Abonnement en plus',
					icon: MicIcon,
				},
				{
					label: 'Transcriptions',
					meta: 'Appels verrouillés',
					icon: RadioIcon,
				},
			],
			afterItems: [
				{
					label: 'Notes',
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
					label: 'Dictée',
					meta: 'Extension',
					icon: MicIcon,
				},
				{
					label: 'Transcription',
					meta: 'Extension',
					icon: RadioIcon,
				},
			],
		},
		es: {
			heading: [
				'Reemplaza las apps dispersas',
				'por una carpeta Markdown abierta.',
			],
			intro:
				'Las notas, tareas, proyectos, calendarios, dictado y transcripciones suelen vivir en bases cerradas y separadas. Noura empieza reuniendo las seis en una sola carpeta de Markdown plano. Luego puedes añadir complementos para temporizadores Pomodoro, chat de equipo, llamadas o herramientas internas.',
			beforeLabel: 'Antes · Apps separadas',
			beforeFooter:
				'Bases cerradas, pestañas repartidas y una IA que solo ve una parte de tu vida o tu empresa.',
			afterLabel: 'Después · Una carpeta Markdown abierta a complementos',
			aiBar:
				'Como cada archivo está en Markdown, la IA trabaja en toda la carpeta para crear tareas, redactar documentos y guardar lo que quieres recordar.',
			beforeItems: [
				{
					label: 'App de notas',
					meta: 'Base cerrada',
					icon: StickyNoteIcon,
				},
				{
					label: 'App de tareas',
					meta: 'Cuenta separada',
					icon: CheckSquareIcon,
				},
				{
					label: 'Gestor de proyectos',
					meta: 'Silo en la nube',
					icon: KanbanIcon,
				},
				{
					label: 'Calendario',
					meta: 'Contexto aislado',
					icon: CalendarIcon,
				},
				{
					label: 'Dictado por voz',
					meta: 'Suscripción extra',
					icon: MicIcon,
				},
				{
					label: 'Grabadora de reuniones',
					meta: 'Transcripciones cerradas',
					icon: RadioIcon,
				},
			],
			afterItems: [
				{
					label: 'Notas',
					meta: 'Núcleo',
					icon: StickyNoteIcon,
				},
				{
					label: 'Tareas',
					meta: 'Complemento',
					icon: CheckSquareIcon,
				},
				{
					label: 'Proyectos',
					meta: 'Complemento',
					icon: KanbanIcon,
				},
				{
					label: 'Calendario',
					meta: 'Complemento',
					icon: CalendarIcon,
				},
				{
					label: 'Dictado',
					meta: 'Complemento',
					icon: MicIcon,
				},
				{
					label: 'Transcripción',
					meta: 'Complemento',
					icon: RadioIcon,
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
				<MessageSquareIcon class="mt-0.5 size-3.5 shrink-0 text-brand" />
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
