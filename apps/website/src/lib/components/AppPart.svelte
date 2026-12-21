<script lang="ts" module>
	/** Viewports this narrow get a part's `compact` crop. Keep in step with the media query in the styles. */
	const compactMedia = '(max-width: 600px)';

	type Part = {
		/** Image size in pixels; the page draws it at half that in CSS pixels. */
		width: number;
		height: number;
		alt: string;
		/**
		 * False when the image carries its own rounded corners and shadow on a
		 * transparent background, so the page adds no frame around it.
		 */
		framed?: boolean;
		/** A narrower crop of the same interface for phones. */
		compact?: { file: string; width: number; height: number };
	};

	/**
	 * Real pieces of the app's interface, cropped at 2 pixels per point by
	 * `scripts/website-screens.sh`. See `static/parts/README.md`.
	 */
	export const parts = {
		'ai-chat': {
			width: 1494,
			height: 656,
			alt: 'An AI chat in Noura: a request to turn the open questions in the Website relaunch note into tasks, the answer, a finished “create from Tasks” step, and the reply “Added Decide on the shop redirects to Spring launch, due Monday”',
		},
		plugins: {
			width: 1414,
			height: 990,
			alt: 'Plugin settings in Noura: AI, Calendar, Projects and Tasks turned on, Dictation and Transcription turned off',
			compact: { file: 'plugins-compact', width: 676, height: 872 },
		},
		'task-rows': {
			width: 878,
			height: 448,
			alt: 'Three upcoming tasks with their due dates and one completed task',
		},
		'file-tree': {
			width: 430,
			height: 948,
			alt: 'The sidebar’s list of folders and notes, with the Website relaunch note selected',
		},
		mcp: {
			width: 1416,
			height: 710,
			alt: 'The MCP configuration in Noura’s settings, with a Copy button and a warning to connect only assistants you trust',
		},
		palette: {
			width: 1208,
			height: 740,
			alt: 'Search for “journal”, listing four matching files, then a task and a note that mention it, such as the line “Move the journal off the old CMS without breaking a single link”',
		},
		'calendar-day': {
			width: 1170,
			height: 866,
			alt: 'Monday in the calendar’s day view, with a task due that day and three events',
		},
	} satisfies Record<string, Part>;

	export type PartName = keyof typeof parts;
</script>

<script lang="ts">
	import { asset } from '$app/paths';
	import { page } from '$app/state';
	import { localeFromPath, type Locale } from '$lib/i18n';

	const localizedAlt: Record<Locale, Record<PartName, string>> = {
		en: {
			'ai-chat': parts['ai-chat'].alt,
			plugins: parts.plugins.alt,
			'task-rows': parts['task-rows'].alt,
			'file-tree': parts['file-tree'].alt,
			mcp: parts.mcp.alt,
			palette: parts.palette.alt,
			'calendar-day': parts['calendar-day'].alt,
		},
		fr: {
			'ai-chat':
				'Un clavardage IA dans Noura transformant des questions d’une note en tâches planifiées',
			plugins:
				'Paramètres des extensions dans Noura\u00a0: IA, Calendrier, Projets et Tâches activés, Dictée et Transcription désactivés',
			'task-rows':
				'Trois tâches à venir avec leurs dates d’échéance et une tâche terminée',
			'file-tree':
				'La liste des dossiers et notes dans la barre latérale de Noura',
			mcp: 'La configuration MCP dans les paramètres de Noura, avec un bouton Copier et un avertissement',
			palette:
				'La palette de recherche de Noura affichant les fichiers, tâches et notes correspondants',
			'calendar-day':
				'Vue journalière du calendrier Noura avec une tâche due ce jour-là et trois événements',
		},
		es: {
			'ai-chat':
				'Un chat de IA en Noura convirtiendo preguntas abiertas de una nota en tareas programadas',
			plugins:
				'Ajustes de complementos en Noura: IA, Calendario, Proyectos y Tareas activados; Dictado y Transcripción desactivados',
			'task-rows':
				'Tres tareas próximas con sus fechas de vencimiento y una tarea completada',
			'file-tree':
				'La lista de carpetas y notas en la barra lateral de Noura',
			mcp: 'La configuración de MCP en los ajustes de Noura, con un botón Copiar y una advertencia',
			palette:
				'La búsqueda de Noura mostrando archivos, tareas y notas que coinciden',
			'calendar-day':
				'Vista diaria del calendario de Noura con una tarea que vence ese día y tres eventos',
		},
	};

	let {
		name,
		theme = 'light',
		fluid = false,
	}: {
		name: PartName;
		theme?: 'light';
		/** Shrinks with its container instead of overflowing it. */
		fluid?: boolean;
	} = $props();

	const locale = $derived(localeFromPath(page.url.pathname));
	const part: Part = $derived(parts[name]);
	const altText = $derived(localizedAlt[locale][name]);
	const src = (file: string) => asset(`/parts/${file}-${theme}.webp`);
</script>

<!-- Drawn at 1 CSS pixel per point, never larger, so the 2x crop stays sharp. -->
<picture>
	{#if part.compact}
		<source
			media={compactMedia}
			srcset={src(part.compact.file)}
			width={part.compact.width / 2}
			height={part.compact.height / 2}
		/>
	{/if}
	<img
		class={[
			'part',
			theme,
			{
				fluid,
				framed: part.framed !== false,
				'has-compact': part.compact,
			},
		]}
		src={src(name)}
		alt={altText}
		width={part.width / 2}
		height={part.height / 2}
		style:--wide-width={`${part.width / 2}px`}
		style:--compact-width={part.compact
			? `${part.compact.width / 2}px`
			: undefined}
		loading="lazy"
		decoding="async"
	/>
</picture>

<style>
	picture {
		display: contents;
	}
	.part {
		--native-width: var(--wide-width);
		display: block;
		width: calc(var(--native-width) * var(--part-scale, 1));
		max-width: none;
		height: auto;
	}
	.fluid {
		width: 100%;
		max-width: var(--native-width);
	}
	.framed {
		border-radius: 12px;
	}
	.framed.light {
		box-shadow:
			0 0 0 1px rgba(15, 15, 16, 0.08),
			0 30px 70px -24px rgba(83, 73, 145, 0.4);
	}
	/* Same breakpoint as `compactMedia`. */
	@media (max-width: 600px) {
		.has-compact {
			--native-width: var(--compact-width);
		}
	}
</style>
