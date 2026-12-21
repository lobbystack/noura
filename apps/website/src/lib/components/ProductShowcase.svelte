<script lang="ts">
	import type { Component } from 'svelte';
	import { asset } from '$app/paths';
	import { onMount } from 'svelte';
	import * as Tabs from '$lib/components/ui/tabs';
	import type { Locale } from '$lib/i18n';
	import { cn } from '$lib/utils';

	import CalendarIcon from '$lib/components/icons/calendar.svelte';
	import CheckIcon from '$lib/components/icons/check.svelte';
	import CheckSquareIcon from '$lib/components/icons/check-square.svelte';
	import FileTextIcon from '$lib/components/icons/file-text.svelte';
	import KanbanIcon from '$lib/components/icons/kanban.svelte';
	import LockIcon from '$lib/components/icons/lock.svelte';
	import OrbIcon from '$lib/components/icons/orb.svelte';
	import SearchIcon from '$lib/components/icons/search.svelte';
	import ShieldCheckIcon from '$lib/components/icons/shield-check.svelte';

	let { locale = 'en' }: { locale?: Locale } = $props();

	type Screen =
		| {
				id: 'orbs';
				kind: 'orbs-harness';
				label: string;
				icon: Component;
				caption: string;
		  }
		| {
				id: 'files' | 'tasks' | 'calendar';
				kind: 'image';
				label: string;
				icon: Component;
				src: string;
				alt: string;
				caption: string;
		  };

	const screensByLocale = $derived<Record<Locale, ReadonlyArray<Screen>>>({
		en: [
			{
				id: 'orbs',
				kind: 'orbs-harness',
				label: 'Orbs',
				icon: OrbIcon,
				caption:
					'Orbs check your Markdown workspace on a schedule, create tasks, and pause for device-signed approval before risky actions.',
			},
			{
				id: 'files',
				kind: 'image',
				label: 'Files',
				icon: FileTextIcon,
				src: asset('/screens/files.webp'),
				alt: 'Noura with the Website relaunch note open in the Markdown editor, next to the sidebar’s folders and notes',
				caption:
					'Every note, brief, and agent memory record stays as plain Markdown in a folder you own.',
			},
			{
				id: 'tasks',
				kind: 'image',
				label: 'Tasks',
				icon: CheckSquareIcon,
				src: asset('/screens/tasks.webp'),
				alt: 'The Spring launch project in Noura’s Tasks view, with tasks grouped by due date and one task, assigned to Theo, open beside the list',
				caption:
					'Track owners, due dates, and priorities where both your team and your agents can update them.',
			},
			{
				id: 'calendar',
				kind: 'image',
				label: 'Calendar',
				icon: CalendarIcon,
				src: asset('/screens/calendar.webp'),
				alt: 'The Noura calendar showing November 2026 by month, with events from four calendars and tasks on their due dates',
				caption:
					'See team events and due tasks by month, week, or day from the same open folder.',
			},
		],
		fr: [
			{
				id: 'orbs',
				kind: 'orbs-harness',
				label: 'Orbs',
				icon: OrbIcon,
				caption:
					'Les Orbs vérifient votre espace Markdown selon un horaire, créent des tâches et attendent une approbation signée par votre appareil avant tout geste risqué.',
			},
			{
				id: 'files',
				kind: 'image',
				label: 'Fichiers',
				icon: FileTextIcon,
				src: asset('/screens/files.webp'),
				alt: 'Noura avec une note ouverte dans l’éditeur Markdown à côté des dossiers de l’espace',
				caption:
					'Chaque note, dossier et mémoire d’agent reste en Markdown ordinaire dans un dossier qui vous appartient.',
			},
			{
				id: 'tasks',
				kind: 'image',
				label: 'Tâches',
				icon: CheckSquareIcon,
				src: asset('/screens/tasks.webp'),
				alt: 'Vue Tâches de Noura regroupant les tâches par échéance avec le panneau de détail',
				caption:
					'Suivez responsables, échéances et priorités là où votre équipe et vos agents peuvent agir ensemble.',
			},
			{
				id: 'calendar',
				kind: 'image',
				label: 'Calendrier',
				icon: CalendarIcon,
				src: asset('/screens/calendar.webp'),
				alt: 'Vue mensuelle du calendrier Noura affichant événements et tâches à leur échéance',
				caption:
					'Consultez événements d’équipe et tâches dues par mois, semaine ou jour dans le même dossier.',
			},
		],
		es: [
			{
				id: 'orbs',
				kind: 'orbs-harness',
				label: 'Orbs',
				icon: OrbIcon,
				caption:
					'Los Orbs revisan tu espacio Markdown según un horario, crean tareas y se detienen a pedir una aprobación firmada por tu dispositivo antes de cualquier acción riesgosa.',
			},
			{
				id: 'files',
				kind: 'image',
				label: 'Archivos',
				icon: FileTextIcon,
				src: asset('/screens/files.webp'),
				alt: 'Noura con una nota abierta en el editor Markdown junto a las carpetas del espacio',
				caption:
					'Cada nota, documento y memoria de agente queda en Markdown plano dentro de una carpeta tuya.',
			},
			{
				id: 'tasks',
				kind: 'image',
				label: 'Tareas',
				icon: CheckSquareIcon,
				src: asset('/screens/tasks.webp'),
				alt: 'Vista de Tareas en Noura agrupando tareas por vencimiento con el panel de detalle',
				caption:
					'Coordina responsables, vencimientos y prioridades donde tanto tu equipo como tus agentes actualizan el estado.',
			},
			{
				id: 'calendar',
				kind: 'image',
				label: 'Calendario',
				icon: CalendarIcon,
				src: asset('/screens/calendar.webp'),
				alt: 'Vista mensual del calendario de Noura con eventos y tareas en su fecha de vencimiento',
				caption:
					'Consulta eventos del equipo y tareas pendientes por mes, semana o día desde la misma carpeta.',
			},
		],
	});

	const orbPreviewByLocale = {
		en: {
			regionLabel: 'Interactive preview of a scheduled Orb inside Noura',
			tab1: 'Ops handbook',
			tab2: 'Q4 roadmap',
			tabActive: 'Orbs',
			sandboxPill: 'Local sandbox',
			searchPlaceholder: 'Search',
			sidebarOrbs: 'Orbs',
			orbPrimary: 'Daily briefing',
			orbPrimaryMeta: '08:00',
			orbSecond: 'Meeting follow-ups',
			orbSecondMeta: 'After call',
			orbThird: 'Release triage',
			orbThirdMeta: 'On edit',
			newOrb: '+ New orb',
			sidebarFiles: 'Touched files',
			fileNew: 'new',
			runMeta: 'Schedule 08:00 · Auto · OS sandbox',
			runIntro:
				'Checked overnight logs and open tasks across Acme Ops. The OpenProfit snapshot is 14 hours overdue, so I opened a task file and staged a fix check.',
			step1Title: 'Read Tasks/ and Ops/backups.log',
			step1Meta: '14 files · 0.4s',
			step2Title: 'Created Tasks/OpenProfit backups.md',
			step2Meta: 'Plain Markdown',
			mdTaskTitle: '# Verify OpenProfit nightly backups',
			mdTaskMeta: 'Assigned: Maya · Due: Today · Priority: High',
			mdTaskBody:
				'Last verified snapshot completed 38h ago (threshold 24h). Inspect worker logs before the 11:00 standup.',
			gateBadge: 'New external host',
			gateTitlePending: 'Waiting for your approval',
			gateTitleApproved: 'Approved · signed on this device',
			gateTitleHeld: 'Held · run paused safely',
			gateDetail:
				'Run read-only status probe on backup.openprofit.internal and append the result to Ops/Daily log.md.',
			holdBtn: 'Hold',
			approveBtn: 'Approve once',
			undoBtn: 'Undo run',
			resetBtn: 'Reset preview',
			approvedNote:
				'Probe completed (200 OK). Appended summary to Ops/Daily log.md.',
			heldNote:
				'External probe blocked. Tasks/OpenProfit backups.md remains saved locally.',
			composerPlaceholder:
				'Message Daily briefing, or switch model (Anthropic, DeepSeek, Ollama)...',
			modelTag: 'Your keys · $0 markup',
		},
		fr: {
			regionLabel: 'Aperçu interactif d’un Orb planifié dans Noura',
			tab1: 'Manuel ops',
			tab2: 'Feuille de route T4',
			tabActive: 'Orbs',
			sandboxPill: 'Bac à sable local',
			searchPlaceholder: 'Rechercher',
			sidebarOrbs: 'Orbs',
			orbPrimary: 'Point du matin',
			orbPrimaryMeta: '08:00',
			orbSecond: 'Suivi de réunions',
			orbSecondMeta: 'Après appel',
			orbThird: 'Tri des versions',
			orbThirdMeta: 'À l’édition',
			newOrb: '+ Nouvel orb',
			sidebarFiles: 'Fichiers modifiés',
			fileNew: 'nouveau',
			runMeta: 'Horaire 08:00 · Auto · Bac à sable système',
			runIntro:
				'Journaux de nuit et tâches ouvertes vérifiés dans Opérations Acme. La sauvegarde OpenProfit a 14 h de retard : j’ai créé une tâche et préparé une vérification.',
			step1Title: 'Lu Tasks/ et Ops/backups.log',
			step1Meta: '14 fichiers · 0,4 s',
			step2Title: 'Créé Tasks/OpenProfit backups.md',
			step2Meta: 'Markdown ordinaire',
			mdTaskTitle: '# Vérifier les sauvegardes OpenProfit',
			mdTaskMeta: 'Responsable : Maya · Aujourd’hui · Priorité haute',
			mdTaskBody:
				'Dernière copie validée il y a 38 h (seuil 24 h). Contrôler les journaux avant la mêlée de 11 h.',
			gateBadge: 'Nouvel hôte externe',
			gateTitlePending: 'En attente de votre approbation',
			gateTitleApproved: 'Approuvé · signé sur cet appareil',
			gateTitleHeld: 'Mis en pause en toute sécurité',
			gateDetail:
				'Lancer une sonde en lecture seule sur backup.openprofit.internal et noter le résultat dans Ops/Daily log.md.',
			holdBtn: 'Mettre en pause',
			approveBtn: 'Approuver une fois',
			undoBtn: 'Annuler l’exécution',
			resetBtn: 'Réinitialiser',
			approvedNote:
				'Sonde réussie (200 OK). Résumé ajouté dans Ops/Daily log.md.',
			heldNote:
				'Appel externe bloqué. Tasks/OpenProfit backups.md reste enregistré en local.',
			composerPlaceholder:
				'Écrire à Point du matin, ou changer de modèle (Anthropic, DeepSeek, Ollama)...',
			modelTag: 'Vos clés · 0 $ marge',
		},
		es: {
			regionLabel: 'Vista previa interactiva de un Orb programado en Noura',
			tab1: 'Manual ops',
			tab2: 'Hoja de ruta T4',
			tabActive: 'Orbs',
			sandboxPill: 'Entorno local aislado',
			searchPlaceholder: 'Buscar',
			sidebarOrbs: 'Orbs',
			orbPrimary: 'Resumen diario',
			orbPrimaryMeta: '08:00',
			orbSecond: 'Notas de llamadas',
			orbSecondMeta: 'Tras llamada',
			orbThird: 'Triaje de envíos',
			orbThirdMeta: 'Al editar',
			newOrb: '+ Nuevo orb',
			sidebarFiles: 'Archivos tocados',
			fileNew: 'nuevo',
			runMeta: 'Horario 08:00 · Auto · Entorno aislado',
			runIntro:
				'Revisé los registros nocturnos y las tareas abiertas en Operaciones Acme. El respaldo de OpenProfit lleva 14 h de retraso, así que creé una tarea y preparé una comprobación.',
			step1Title: 'Leídos Tasks/ y Ops/backups.log',
			step1Meta: '14 archivos · 0,4 s',
			step2Title: 'Creado Tasks/OpenProfit backups.md',
			step2Meta: 'Markdown plano',
			mdTaskTitle: '# Verificar respaldos nocturnos de OpenProfit',
			mdTaskMeta: 'Responsable: Maya · Hoy · Prioridad alta',
			mdTaskBody:
				'Última copia verificada hace 38 h (límite 24 h). Revisar registros antes de la reunión de las 11:00.',
			gateBadge: 'Nuevo host externo',
			gateTitlePending: 'Esperando tu aprobación',
			gateTitleApproved: 'Aprobado · firmado en este dispositivo',
			gateTitleHeld: 'Pausado de forma segura',
			gateDetail:
				'Ejecutar verificación de solo lectura en backup.openprofit.internal y añadir el resultado a Ops/Daily log.md.',
			holdBtn: 'Pausar',
			approveBtn: 'Aprobar una vez',
			undoBtn: 'Deshacer ejecución',
			resetBtn: 'Reiniciar vista',
			approvedNote:
				'Verificación completada (200 OK). Resumen guardado en Ops/Daily log.md.',
			heldNote:
				'Consulta externa bloqueada. Tasks/OpenProfit backups.md sigue guardado en local.',
			composerPlaceholder:
				'Escribe a Resumen diario o cambia de modelo (Anthropic, DeepSeek, Ollama)...',
			modelTag: 'Tus claves · 0 $ recargo',
		},
	} as const;

	const screens = $derived(screensByLocale[locale]);
	const orb = $derived(orbPreviewByLocale[locale]);

	const tourLabelByLocale: Record<Locale, string> = {
		en: 'Product tour',
		fr: 'Aperçu du produit',
		es: 'Recorrido del producto',
	};

	const advanceAfter = 6500;

	let root: HTMLElement | undefined = $state();
	let activeId = $state('orbs');
	let approvalState = $state<'pending' | 'approved' | 'held'>('pending');
	let mounted = $state(false);
	let reducedMotion = $state(false);
	let tabHovered = $state(false);
	let stageHovered = $state(false);
	let userInteracted = $state(false);
	let inView = $state(true);
	let pageHidden = $state(false);
	let progress = $state(0);

	const cycling = $derived(mounted && !reducedMotion && !userInteracted);
	const paused = $derived(tabHovered || stageHovered || !inView || pageHidden);

	function onValueChange(next: string) {
		activeId = next;
		progress = 0;
	}

	function setApproval(next: 'pending' | 'approved' | 'held') {
		approvalState = next;
		userInteracted = true;
		progress = 0;
	}

	onMount(() => {
		mounted = true;

		const motion = window.matchMedia('(prefers-reduced-motion: reduce)');
		reducedMotion = motion.matches;
		const onMotion = (event: MediaQueryListEvent) =>
			(reducedMotion = event.matches);
		motion.addEventListener('change', onMotion);

		pageHidden = document.hidden;
		const onVisibility = () => (pageHidden = document.hidden);
		document.addEventListener('visibilitychange', onVisibility);

		const observer = new IntersectionObserver(
			([entry]) => (inView = entry.isIntersecting),
			{ threshold: 0.01 },
		);
		if (root) observer.observe(root);

		let rafId = 0;
		let lastTime = performance.now();

		const tick = (now: number) => {
			const dt = Math.min(now - lastTime, 250);
			lastTime = now;

			if (
				!reducedMotion &&
				!userInteracted &&
				!tabHovered &&
				!stageHovered &&
				inView &&
				!pageHidden
			) {
				const next = progress + dt / advanceAfter;
				if (next >= 1) {
					const idx = screens.findIndex((s) => s.id === activeId);
					activeId = screens[(idx + 1) % screens.length].id;
					progress = 0;
				} else {
					progress = next;
				}
			}

			rafId = requestAnimationFrame(tick);
		};

		rafId = requestAnimationFrame(tick);

		return () => {
			cancelAnimationFrame(rafId);
			motion.removeEventListener('change', onMotion);
			document.removeEventListener('visibilitychange', onVisibility);
			observer.disconnect();
		};
	});
</script>

<div bind:this={root}>
	<Tabs.Root value={activeId} {onValueChange} class="gap-6">
		<div class="flex justify-center">
			<div
				role="presentation"
				onpointerenter={() => (tabHovered = true)}
				onpointerleave={() => (tabHovered = false)}
			>
				<Tabs.List
					aria-label={tourLabelByLocale[locale]}
					class="flex-nowrap justify-center gap-1 rounded-full bg-background/85 p-1 shadow-[0_1px_3px_rgba(15,15,16,0.04)] group-data-horizontal/tabs:h-auto"
				>
					{#each screens as screen (screen.id)}
						{@const ScreenIcon = screen.icon}
						{@const selected = activeId === screen.id}
						<Tabs.Trigger
							value={screen.id}
							class={cn(
								'relative h-auto flex-none overflow-hidden rounded-full py-2 text-sm font-semibold sm:px-4',
								selected ? 'px-3.5' : 'gap-0 px-2.5 sm:gap-1.5',
							)}
						>
							{#if selected && cycling}
								<span
									class="showcase-fill"
									class:paused
									style:transform={`scaleX(${progress})`}
									aria-hidden="true"
								></span>
							{/if}
							<ScreenIcon />
							<span class={cn(!selected && 'sr-only sm:not-sr-only')}>
								{screen.label}
							</span>
						</Tabs.Trigger>
					{/each}
				</Tabs.List>
			</div>
		</div>

		{#each screens as screen, index (screen.id)}
			<Tabs.Content value={screen.id} class="outline-none">
				<div
					role="presentation"
					onpointerenter={() => (stageHovered = true)}
					onpointerleave={() => (stageHovered = false)}
					class="overflow-hidden rounded-3xl bg-background/85 p-2 shadow-[0_20px_60px_rgba(22,22,26,0.08)]"
				>
					{#if screen.kind === 'orbs-harness'}
						<div
							role="region"
							aria-label={orb.regionLabel}
							class="flex w-full flex-col overflow-hidden rounded-xl border border-[#262228]/[0.08] bg-background text-left md:aspect-[2400/1560]"
						>
							<!-- Native Noura top window chrome -->
							<div
								class="flex h-10 shrink-0 items-center justify-between gap-3 border-b border-border bg-[#f8f8fa] px-3.5"
							>
								<div class="flex min-w-0 items-center gap-4">
									<div class="flex items-center gap-1.5" aria-hidden="true">
										<span class="size-2.5 rounded-full bg-[#ff5f56]"></span>
										<span class="size-2.5 rounded-full bg-[#ffbd2e]"></span>
										<span class="size-2.5 rounded-full bg-[#27c93f]"></span>
									</div>

									<div class="flex items-center gap-1 overflow-hidden text-xs">
										<span
											class="hidden truncate rounded-md px-2.5 py-1 text-muted-foreground sm:inline"
										>
											{orb.tab1}
										</span>
										<span
											class="hidden truncate rounded-md px-2.5 py-1 text-muted-foreground md:inline"
										>
											{orb.tab2}
										</span>
										<span
											class="inline-flex items-center gap-1.5 rounded-md border border-border bg-background px-2.5 py-1 font-semibold text-foreground shadow-2xs"
										>
											<OrbIcon class="size-3.5 text-brand" />
											<span>{orb.tabActive}</span>
										</span>
									</div>
								</div>

								<span
									class="inline-flex shrink-0 items-center gap-1.5 rounded-full border border-border bg-background px-2.5 py-0.5 text-[11px] font-medium text-muted-foreground"
								>
									<span class="size-1.5 rounded-full bg-[#1e8a5e]"></span>
									<span>{orb.sandboxPill}</span>
								</span>
							</div>

							<!-- App body: left rail + sidebar + Orbs harness canvas -->
							<div class="flex min-h-0 flex-1">
								<!-- Narrow icon rail -->
								<div
									class="hidden w-11 shrink-0 flex-col items-center justify-between border-r border-border bg-[#f8f8fa] py-3 sm:flex"
									aria-hidden="true"
								>
									<div class="flex flex-col items-center gap-2.5">
										<span
											class="flex size-7 items-center justify-center rounded-lg text-muted-foreground"
										>
											<FileTextIcon class="size-4" />
										</span>
										<span
											class="relative flex size-7 items-center justify-center rounded-lg bg-[#efedff] text-brand"
										>
											<span
												class="absolute top-1.5 bottom-1.5 -left-2 w-0.5 rounded-r-full bg-brand"
											></span>
											<OrbIcon class="size-4" />
										</span>
										<span
											class="flex size-7 items-center justify-center rounded-lg text-muted-foreground"
										>
											<CheckSquareIcon class="size-4" />
										</span>
										<span
											class="flex size-7 items-center justify-center rounded-lg text-muted-foreground"
										>
											<CalendarIcon class="size-4" />
										</span>
										<span
											class="flex size-7 items-center justify-center rounded-lg text-muted-foreground"
										>
											<KanbanIcon class="size-4" />
										</span>
									</div>
									<span
										class="flex size-6 items-center justify-center rounded-md border border-border bg-background text-[11px] font-bold text-foreground"
									>
										A
									</span>
								</div>

								<!-- Secondary Orbs & files sidebar -->
								<aside
									class="hidden w-[232px] shrink-0 flex-col justify-between border-r border-border bg-[#fafafc] p-3 md:flex"
									aria-hidden="true"
								>
									<div class="flex flex-col gap-4">
										<div
											class="flex items-center justify-between rounded-lg border border-border bg-background px-2.5 py-1.5 text-xs text-muted-foreground"
										>
											<span class="inline-flex items-center gap-1.5">
												<SearchIcon class="size-3.5" />
												<span>{orb.searchPlaceholder}</span>
											</span>
											<span class="font-mono text-[10px]">⌘K</span>
										</div>

										<div class="flex flex-col gap-1">
											<p class="m-0 px-2 pb-0.5 text-[11px] font-semibold text-muted-foreground">
												{orb.sidebarOrbs}
											</p>
											<div
												class="flex items-center justify-between rounded-lg bg-[#efedff] px-2 py-1.5 text-xs font-semibold text-foreground"
											>
												<span class="inline-flex min-w-0 items-center gap-2">
													<span class="size-2 shrink-0 rounded-full bg-brand"></span>
													<span class="truncate">{orb.orbPrimary}</span>
												</span>
												<span class="shrink-0 whitespace-nowrap font-mono text-[10px] text-brand">
													{orb.orbPrimaryMeta}
												</span>
											</div>
											<div
												class="flex items-center justify-between gap-2 rounded-lg px-2 py-1.5 text-xs text-muted-foreground"
											>
												<span class="inline-flex min-w-0 items-center gap-2">
													<span class="size-2 shrink-0 rounded-full bg-foreground/25"></span>
													<span class="truncate">{orb.orbSecond}</span>
												</span>
												<span class="shrink-0 whitespace-nowrap text-[10px]">{orb.orbSecondMeta}</span>
											</div>
											<div
												class="flex items-center justify-between gap-2 rounded-lg px-2 py-1.5 text-xs text-muted-foreground"
											>
												<span class="inline-flex min-w-0 items-center gap-2">
													<span class="size-2 shrink-0 rounded-full bg-foreground/25"></span>
													<span class="truncate">{orb.orbThird}</span>
												</span>
												<span class="shrink-0 whitespace-nowrap text-[10px]">{orb.orbThirdMeta}</span>
											</div>
											<span class="px-2 pt-1 text-xs text-muted-foreground">
												{orb.newOrb}
											</span>
										</div>

										<div class="flex flex-col gap-1 border-t border-border pt-3">
											<p class="m-0 px-2 pb-0.5 text-[11px] font-semibold text-muted-foreground">
												{orb.sidebarFiles}
											</p>
											<div
												class="flex items-center justify-between gap-1 rounded-md px-2 py-1 text-[11.5px] font-medium text-foreground"
											>
												<span class="truncate font-mono text-[10.5px]">
													Tasks/OpenProfit...md
												</span>
												<span
													class="shrink-0 rounded bg-[#efedff] px-1.5 py-0.5 text-[9.5px] font-semibold text-brand"
												>
													{orb.fileNew}
												</span>
											</div>
											<span
												class="truncate px-2 py-1 font-mono text-[10.5px] text-muted-foreground"
											>
												Orbs/Daily/Memory.md
											</span>
											<span
												class="truncate px-2 py-1 font-mono text-[10.5px] text-muted-foreground"
											>
												Ops/Daily log.md
											</span>
										</div>
									</div>

									<div
										class="flex items-center gap-1.5 rounded-lg border border-border bg-background px-2.5 py-1.5 text-[11px] text-muted-foreground"
									>
										<LockIcon class="size-3 shrink-0 text-brand" />
										<span class="truncate">{orb.modelTag}</span>
									</div>
								</aside>

								<!-- Main DeepSeek Harness-style execution view -->
								<div
									class="flex min-w-0 flex-1 flex-col justify-between gap-4 bg-background p-4 sm:p-6 md:px-8 md:py-5"
								>
									<div class="flex flex-col gap-3.5">
										<!-- Run header -->
										<div class="flex flex-wrap items-center justify-between gap-2">
											<span
												class="inline-flex items-center gap-2 rounded-full border border-border bg-card px-3 py-1 text-xs font-semibold text-foreground"
											>
												<OrbIcon class="size-3.5 text-brand" />
												<span>{orb.orbPrimary}</span>
											</span>
											<span class="font-mono text-[11px] text-muted-foreground">
												{orb.runMeta}
											</span>
										</div>

										<p class="m-0 text-[13.5px] leading-relaxed text-foreground">
											{orb.runIntro}
										</p>

										<!-- Structured execution trace -->
										<div
											class="relative ml-2 flex flex-col gap-3 border-l border-border pl-4"
										>
											<!-- Step 1 -->
											<div class="flex flex-wrap items-center justify-between gap-2">
												<span class="inline-flex items-center gap-2 text-xs font-medium text-foreground">
													<span
														class="flex size-4 shrink-0 items-center justify-center rounded-full bg-[#1e8a5e]/12 text-[#1e8a5e]"
													>
														<CheckIcon class="size-2.5" />
													</span>
													<span>{orb.step1Title}</span>
												</span>
												<span class="font-mono text-[11px] text-muted-foreground">
													{orb.step1Meta}
												</span>
											</div>

											<!-- Step 2 + plain Markdown task card -->
											<div class="flex flex-col gap-2">
												<div class="flex flex-wrap items-center justify-between gap-2">
													<span class="inline-flex items-center gap-2 text-xs font-medium text-foreground">
														<span
															class="flex size-4 shrink-0 items-center justify-center rounded-full bg-[#1e8a5e]/12 text-[#1e8a5e]"
														>
															<CheckIcon class="size-2.5" />
														</span>
														<span>{orb.step2Title}</span>
													</span>
													<span class="font-mono text-[11px] text-muted-foreground">
														{orb.step2Meta}
													</span>
												</div>

												<div
													class="rounded-xl border border-border bg-[#fafafc] px-3.5 py-2.5 font-mono text-[11.5px] leading-relaxed"
												>
													<div class="font-semibold text-foreground">
														{orb.mdTaskTitle}
													</div>
													<div class="mt-0.5 text-[11px] text-brand">
														{orb.mdTaskMeta}
													</div>
													<div class="mt-1 font-sans text-xs text-muted-foreground">
														{orb.mdTaskBody}
													</div>
												</div>
											</div>

											<!-- Step 3: Interactive approval gate -->
											<div
												class={cn(
													'rounded-2xl border p-3.5 transition-colors',
													approvalState === 'pending'
														? 'border-brand/25 bg-[#f7f6ff]'
														: approvalState === 'approved'
															? 'border-[#1e8a5e]/25 bg-[#f4fbf7]'
															: 'border-border bg-card',
												)}
											>
												<div class="flex flex-wrap items-center justify-between gap-2">
													<span class="inline-flex items-center gap-2 text-xs font-semibold text-foreground">
														<ShieldCheckIcon
															class={cn(
																'size-4 shrink-0',
																approvalState === 'approved'
																	? 'text-[#1e8a5e]'
																	: 'text-brand',
															)}
														/>
														<span>
															{#if approvalState === 'pending'}
																{orb.gateTitlePending}
															{:else if approvalState === 'approved'}
																{orb.gateTitleApproved}
															{:else}
																{orb.gateTitleHeld}
															{/if}
														</span>
													</span>
													<span
														class="rounded-full border border-border bg-background px-2 py-0.5 text-[10.5px] font-medium text-muted-foreground"
													>
														{orb.gateBadge}
													</span>
												</div>

												<p class="mt-1.5 mb-0 text-xs leading-relaxed text-muted-foreground">
													{#if approvalState === 'pending'}
														{orb.gateDetail}
													{:else if approvalState === 'approved'}
														{orb.approvedNote}
													{:else}
														{orb.heldNote}
													{/if}
												</p>

												<div class="mt-3 flex flex-wrap items-center gap-2">
													{#if approvalState === 'pending'}
														<button
															type="button"
															onclick={() => setApproval('held')}
															class="cursor-pointer rounded-lg border border-border bg-background px-3 py-1.5 text-xs font-semibold text-foreground transition-colors hover:bg-muted"
														>
															{orb.holdBtn}
														</button>
														<button
															type="button"
															onclick={() => setApproval('approved')}
															class="cursor-pointer rounded-lg bg-brand px-3 py-1.5 text-xs font-semibold text-white transition-opacity hover:opacity-90"
														>
															{orb.approveBtn}
														</button>
													{:else}
														<button
															type="button"
															onclick={() => setApproval('pending')}
															class="cursor-pointer rounded-lg border border-border bg-background px-3 py-1.5 text-xs font-semibold text-foreground transition-colors hover:bg-muted"
														>
															{approvalState === 'approved'
																? orb.undoBtn
																: orb.resetBtn}
														</button>
													{/if}
												</div>
											</div>
										</div>
									</div>

									<!-- Bottom composer bar matching real Noura app -->
									<div
										class="flex items-center justify-between gap-3 rounded-xl border border-[#978eff]/45 bg-background px-3.5 py-2.5 shadow-[0_0_0_3px_rgba(151,142,255,0.1)]"
										aria-hidden="true"
									>
										<span class="truncate text-xs text-muted-foreground">
											{orb.composerPlaceholder}
										</span>
										<span
											class="flex size-7 shrink-0 items-center justify-center rounded-lg bg-primary text-primary-foreground"
										>
											<svg
												class="size-3.5"
												viewBox="0 0 24 24"
												fill="none"
												stroke="currentColor"
												stroke-width="2"
												stroke-linecap="round"
												stroke-linejoin="round"
											>
												<path d="M5 12h14" />
												<path d="m12 5 7 7-7 7" />
											</svg>
										</span>
									</div>
								</div>
							</div>
						</div>
					{:else}
						<img
							class="block h-auto w-full rounded-xl"
							src={screen.src}
							alt={screen.alt}
							width="2400"
							height="1560"
							decoding="async"
							loading={index === 0 ? 'eager' : 'lazy'}
							fetchpriority={index === 0 ? 'high' : undefined}
						/>
					{/if}
				</div>
				<p class="mt-4 mb-0 text-center text-sm text-muted-foreground">
					{screen.caption}
				</p>
			</Tabs.Content>
		{/each}
	</Tabs.Root>
</div>

<style>
	.showcase-fill {
		position: absolute;
		inset: 0;
		background: color-mix(in oklch, var(--brand) 16%, transparent);
		transform-origin: left center;
		will-change: transform;
		pointer-events: none;
	}
	.showcase-fill.paused {
		opacity: 0.7;
	}
</style>
