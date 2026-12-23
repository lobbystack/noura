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
			title: 'Qué es Noura',
			description:
				'El cerebro abierto en Markdown para tu vida o empresa, basado en plugins para que la IA gestione todo en una sola carpeta.',
			href: '/es/docs/getting-started/what-is-noura/',
			icon: BookOpenIcon,
		},
		{
			title: 'Instalar y empezar',
			description:
				'Descarga Noura, abre tu primera carpeta y escribe una nota.',
			href: '/es/docs/getting-started/quickstart/',
			icon: RocketIcon,
		},
		{
			title: 'Cómo funcionan los espacios de trabajo',
			description:
				'Qué vive en .noura/, cómo sobreviven los ID a los cambios de ruta y cómo se gestionan las ediciones externas.',
			href: '/es/docs/getting-started/how-workspaces-work/',
			icon: FolderTreeIcon,
		},
		{
			title: 'Atajos de teclado',
			description: 'Atajos predeterminados para macOS, Windows y Linux.',
			href: '/es/docs/guide/keyboard-shortcuts/',
			icon: TerminalIcon,
		},
	];

	const exploreCards: ReadonlyArray<LandingCard> = [
		{
			title: 'Notas y Markdown',
			description:
				'Escribe con el editor en vivo, enlaces, tablas y bloques destacados.',
			href: '/es/docs/guide/notes-and-markdown/',
			icon: NotebookPenIcon,
		},
		{
			title: 'Archivos y búsqueda',
			description:
				'Busca por nombre y texto completo, ignora carpetas y abre archivos PDF e imágenes.',
			href: '/es/docs/guide/files-and-search/',
			icon: SearchIcon,
		},
		{
			title: 'Tareas',
			description:
				'Crea tareas, filtra vistas y edita subtareas guardadas en Markdown.',
			href: '/es/docs/guide/tasks/',
			icon: CheckSquareIcon,
		},
		{
			title: 'Proyectos',
			description:
				'Agrupa tareas y archivos en tableros, listas y carpetas de proyecto.',
			href: '/es/docs/guide/projects/',
			icon: KanbanIcon,
		},
		{
			title: 'Calendario',
			description:
				'Programa eventos y consulta tareas con fecha por mes, semana o día.',
			href: '/es/docs/guide/calendar/',
			icon: CalendarIcon,
		},
		{
			title: 'Voz',
			description:
				'Descarga modelos locales para dictar y transcribir reuniones sin conexión.',
			href: '/es/docs/guide/dictation/',
			icon: MicIcon,
		},
		{
			title: 'IA y Orbs',
			description:
				'Deja que la IA gestione tareas, documentos, memoria y plugins en tu carpeta Markdown con aprobaciones por herramienta.',
			href: '/es/docs/guide/ai-chat/',
			icon: OrbIcon,
		},
		{
			title: 'Sincronización y permisos',
			description:
				'Sincroniza con cifrado de extremo a extremo, invita a miembros y comparte enlaces de notas.',
			href: '/es/docs/guide/encrypted-sync/',
			icon: LockIcon,
		},
	];

	const pluginsAndSelfHostingCards: ReadonlyArray<LandingCard> = [
		{
			title: 'Descripción general de plugins',
			description:
				'Todo fuera de archivos y editor es un plugin. Gestiona plugins integrados, de la comunidad o propios por carpeta.',
			href: '/es/docs/plugins/overview/',
			icon: PuzzleIcon,
		},
		{
			title: 'Crear un plugin',
			description:
				'Amplía Noura con nuevas herramientas en TypeScript o Rust, o usa Orbs para crear plugins.',
			href: '/es/docs/plugins/build/',
			icon: FileCodeIcon,
		},
		{
			title: 'Autoalojamiento',
			description:
				'Despliega el servidor de sincronización MIT con SQLite o PostgreSQL.',
			href: '/es/docs/self-hosting/overview/',
			icon: ServerIcon,
		},
		{
			title: 'Servidor MCP',
			description:
				'Conecta clientes de IA de escritorio a tu espacio de trabajo por stdio.',
			href: '/es/docs/guide/mcp-server/',
			icon: PlugIcon,
		},
	];

	const referenceCards: ReadonlyArray<LandingCard> = [
		{
			title: 'Capacidades e interfaces',
			description: 'Permisos de plugins, límites de ejecución e interfaces WIT.',
			href: '/es/docs/plugins/capabilities-and-interfaces/',
			icon: LayersIcon,
		},
		{
			title: 'Formato del espacio de trabajo',
			description:
				'Estructura de carpetas v1, archivos Markdown y sincronización v2.',
			href: '/es/docs/reference/workspace-format/',
			icon: BracesIcon,
		},
		{
			title: 'Arquitectura y seguridad',
			description: 'Límites entre crates, aislamiento y modelo de amenazas.',
			href: '/es/docs/reference/architecture-and-security/',
			icon: ShieldCheckIcon,
		},
		{
			title: 'Solución de problemas',
			description:
				'Resuelve conflictos de sincronización, índices desactualizados, diagnósticos y errores de plugins.',
			href: '/es/docs/reference/troubleshooting/',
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
			Documentación de Noura
		</h1>
		<div
			class="flex flex-col gap-3 text-base leading-relaxed text-muted-foreground"
		>
			<p class="m-0">
				Noura es el espacio de trabajo abierto bajo licencia MIT para personas e
				IA. Guarda tu segundo cerebro personal o el conocimiento de tu empresa
				como archivos Markdown simples en una carpeta que es tuya. Como todo es
				Markdown, la IA puede gestionar esa carpeta directamente para crear y
				asignar tareas, redactar documentación, organizar proyectos y guardar lo
				que quieras que recuerde.
			</p>
			<p class="m-0">
				Todo fuera de los archivos y el editor es un plugin. Noura incluye ocho
				plugins integrados (Tareas, Proyectos, Calendario, Grafo, Dictado,
				Transcripción de reuniones, Chat y Orbs), y puedes ampliarlo con plugins de la
				comunidad, propios o creados con Orbs para herramientas como
				temporizadores Pomodoro, chat de equipo, llamadas o CRM. Conecta
				clientes de IA externos por MCP o activa la sincronización cifrada de
				extremo a extremo mediante el servicio alojado de Noura o tu propio
				servidor.
			</p>
			<p class="m-0">
				Cada página también está disponible en Markdown para agentes en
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
			Primeros pasos
		</h2>
		{@render cardGrid(getStartedCards)}
	</section>

	<section class="flex flex-col gap-4" aria-labelledby="explore-heading">
		<h2
			id="explore-heading"
			class="m-0 text-2xl leading-tight font-semibold tracking-tight text-foreground"
		>
			Explorar Noura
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
			Plugins y autoalojamiento
		</h2>
		{@render cardGrid(pluginsAndSelfHostingCards)}
	</section>

	<section class="flex flex-col gap-4" aria-labelledby="reference-heading">
		<h2
			id="reference-heading"
			class="m-0 text-2xl leading-tight font-semibold tracking-tight text-foreground"
		>
			Referencia y ayuda
		</h2>
		{@render cardGrid(referenceCards)}
	</section>
</div>
