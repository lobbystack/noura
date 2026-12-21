<script lang="ts">
	import type { Component } from 'svelte';
	import { asset } from '$app/paths';
	import { onMount } from 'svelte';
	import * as Tabs from '$lib/components/ui/tabs';
	import type { Locale } from '$lib/i18n';
	import { cn } from '$lib/utils';
	import CalendarIcon from '$lib/components/icons/calendar.svelte';
	import CheckSquareIcon from '$lib/components/icons/check-square.svelte';
	import FileTextIcon from '$lib/components/icons/file-text.svelte';
	import MessageSquareIcon from '$lib/components/icons/message-square.svelte';

	let { locale = 'en' }: { locale?: Locale } = $props();

	type Screen = {
		id: string;
		label: string;
		icon: Component;
		src: string;
		alt: string;
		caption: string;
	};

	const screensByLocale = $derived<Record<Locale, ReadonlyArray<Screen>>>({
		en: [
			{
				id: 'files',
				label: 'Files',
				icon: FileTextIcon,
				src: asset('/screens/files.webp'),
				alt: 'Noura with the Website relaunch note open in the Markdown editor, next to the sidebar’s folders and notes',
				caption: 'Each note is a Markdown file in a folder you choose.',
			},
			{
				id: 'tasks',
				label: 'Tasks',
				icon: CheckSquareIcon,
				src: asset('/screens/tasks.webp'),
				alt: 'The Spring launch project in Noura’s Tasks view, with tasks grouped by due date and one task, assigned to Theo, open beside the list',
				caption:
					'Track due dates and priorities. Each task is its own Markdown file.',
			},
			{
				id: 'calendar',
				label: 'Calendar',
				icon: CalendarIcon,
				src: asset('/screens/calendar.webp'),
				alt: 'The Noura calendar showing November 2026 by month, with events from four calendars and tasks on their due dates',
				caption: 'See events and due tasks by month, week, or day.',
			},
			{
				id: 'ai',
				label: 'AI',
				icon: MessageSquareIcon,
				src: asset('/screens/ai.webp'),
				alt: 'An AI chat in Noura answering what’s left before the website relaunch with four tasks, then a finished “create from Tasks” step and the reply “Added Settle the shop redirects and analytics, due tomorrow”',
				caption:
					'Ask about your tasks, and the AI creates and updates them with the provider you choose.',
			},
		],
		fr: [
			{
				id: 'files',
				label: 'Fichiers',
				icon: FileTextIcon,
				src: asset('/screens/files.webp'),
				alt: 'Noura avec une note ouverte dans l’éditeur Markdown à côté des dossiers de l’espace',
				caption:
					'Chaque note est un fichier Markdown dans le dossier de votre choix.',
			},
			{
				id: 'tasks',
				label: 'Tâches',
				icon: CheckSquareIcon,
				src: asset('/screens/tasks.webp'),
				alt: 'Vue Tâches de Noura regroupant les tâches par échéance avec le panneau de détail',
				caption:
					'Suivez vos échéances et priorités. Chaque tâche est son propre fichier Markdown.',
			},
			{
				id: 'calendar',
				label: 'Calendrier',
				icon: CalendarIcon,
				src: asset('/screens/calendar.webp'),
				alt: 'Vue mensuelle du calendrier Noura affichant événements et tâches à leur échéance',
				caption:
					'Consultez événements et tâches dues par mois, semaine ou jour.',
			},
			{
				id: 'ai',
				label: 'IA',
				icon: MessageSquareIcon,
				src: asset('/screens/ai.webp'),
				alt: 'Clavardage IA dans Noura lisant une note et ajoutant une tâche planifiée',
				caption:
					'Interrogez vos notes et laissez l’IA créer ou mettre à jour vos tâches avec le fournisseur de votre choix.',
			},
		],
		es: [
			{
				id: 'files',
				label: 'Archivos',
				icon: FileTextIcon,
				src: asset('/screens/files.webp'),
				alt: 'Noura con una nota abierta en el editor Markdown junto a las carpetas del espacio',
				caption:
					'Cada nota es un archivo Markdown dentro de la carpeta que tú elijas.',
			},
			{
				id: 'tasks',
				label: 'Tareas',
				icon: CheckSquareIcon,
				src: asset('/screens/tasks.webp'),
				alt: 'Vista de Tareas en Noura agrupando tareas por vencimiento con el panel de detalle',
				caption:
					'Controla vencimientos y prioridades. Cada tarea es su propio archivo Markdown.',
			},
			{
				id: 'calendar',
				label: 'Calendario',
				icon: CalendarIcon,
				src: asset('/screens/calendar.webp'),
				alt: 'Vista mensual del calendario de Noura con eventos y tareas en su fecha de vencimiento',
				caption: 'Ve eventos y tareas pendientes por mes, semana o día.',
			},
			{
				id: 'ai',
				label: 'IA',
				icon: MessageSquareIcon,
				src: asset('/screens/ai.webp'),
				alt: 'Chat de IA en Noura leyendo una nota y agregando una tarea programada',
				caption:
					'Pregunta por tus tareas y la IA las crea y actualiza con el proveedor que tú elijas.',
			},
		],
	});

	const screens = $derived(screensByLocale[locale]);
	const tourLabelByLocale: Record<Locale, string> = {
		en: 'Product tour',
		fr: 'Aperçu du produit',
		es: 'Recorrido del producto',
	};

	const advanceAfter = 5500;

	let root: HTMLElement | undefined = $state();
	let activeId = $state('files');
	let mounted = $state(false);
	let reducedMotion = $state(false);
	let tabHovered = $state(false);
	let inView = $state(true);
	let pageHidden = $state(false);
	let progress = $state(0);

	const cycling = $derived(mounted && !reducedMotion);
	const paused = $derived(tabHovered || !inView || pageHidden);

	function onValueChange(next: string) {
		activeId = next;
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

			if (!reducedMotion && !tabHovered && inView && !pageHidden) {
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
					class="overflow-hidden rounded-3xl bg-background/85 p-2 shadow-[0_20px_60px_rgba(22,22,26,0.08)]"
				>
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
