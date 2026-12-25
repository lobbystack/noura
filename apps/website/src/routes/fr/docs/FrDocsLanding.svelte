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
			title: 'Qu’est-ce que Noura',
			description:
				'Le second cerveau Markdown ouvert pour votre vie ou votre entreprise, bâti sur des extensions pour que l’IA gère tout dans un seul dossier.',
			href: '/fr/docs/getting-started/what-is-noura/',
			icon: BookOpenIcon,
		},
		{
			title: 'Installer et démarrer',
			description:
				'Téléchargez Noura, ouvrez votre premier dossier et écrivez une note.',
			href: '/fr/docs/getting-started/quickstart/',
			icon: RocketIcon,
		},
		{
			title: 'Fonctionnement des espaces de travail',
			description:
				'Ce qui vit dans .noura/, comment les identifiants survivent aux déplacements et comment Noura gère les modifications externes.',
			href: '/fr/docs/getting-started/how-workspaces-work/',
			icon: FolderTreeIcon,
		},
		{
			title: 'Raccourcis clavier',
			description: 'Raccourcis par défaut pour macOS, Windows et Linux.',
			href: '/fr/docs/guide/keyboard-shortcuts/',
			icon: TerminalIcon,
		},
	];

	const exploreCards: ReadonlyArray<LandingCard> = [
		{
			title: 'Notes et Markdown',
			description:
				'Écrivez dans l’éditeur en direct avec liens, tableaux et encadrés.',
			href: '/fr/docs/guide/notes-and-markdown/',
			icon: NotebookPenIcon,
		},
		{
			title: 'Fichiers et recherche',
			description:
				'Cherchez par nom ou texte intégral, ignorez des dossiers et ouvrez des PDF et des images.',
			href: '/fr/docs/guide/files-and-search/',
			icon: SearchIcon,
		},
		{
			title: 'Tâches',
			description:
				'Créez des tâches, filtrez les vues et modifiez les sous-tâches enregistrées en Markdown.',
			href: '/fr/docs/guide/tasks/',
			icon: CheckSquareIcon,
		},
		{
			title: 'Projets',
			description:
				'Regroupez tâches et fichiers dans des tableaux, listes et dossiers de projet.',
			href: '/fr/docs/guide/projects/',
			icon: KanbanIcon,
		},
		{
			title: 'Calendrier',
			description:
				'Planifiez des événements et affichez vos tâches datées par mois, semaine ou jour.',
			href: '/fr/docs/guide/calendar/',
			icon: CalendarIcon,
		},
		{
			title: 'Voix',
			description:
				'Téléchargez des modèles locaux pour dicter et transcrire vos réunions hors ligne.',
			href: '/fr/docs/guide/dictation/',
			icon: MicIcon,
		},
		{
			title: 'IA et Orbs',
			description:
				'Laissez l’IA gérer tâches, documents, mémoire et extensions dans votre dossier Markdown sous votre contrôle.',
			href: '/fr/docs/guide/ai-chat/',
			icon: OrbIcon,
		},
		{
			title: 'Synchronisation et autorisations',
			description:
				'Synchronisez avec un chiffrement de bout en bout, invitez des membres et partagez des liens de notes.',
			href: '/fr/docs/guide/encrypted-sync/',
			icon: LockIcon,
		},
	];

	const pluginsAndSelfHostingCards: ReadonlyArray<LandingCard> = [
		{
			title: 'Aperçu des extensions',
			description:
				'Tout hors fichiers et éditeur est une extension. Gérez les extensions intégrées, communautaires ou maison par dossier.',
			href: '/fr/docs/plugins/overview/',
			icon: PuzzleIcon,
		},
		{
			title: 'Créer une extension',
			description:
				'Ajoutez des outils à Noura en TypeScript ou en Rust, ou demandez à un Orb de bâtir une extension.',
			href: '/fr/docs/plugins/build/',
			icon: FileCodeIcon,
		},
		{
			title: 'Auto-hébergement',
			description:
				'Déployez le serveur de synchronisation MIT avec SQLite ou PostgreSQL.',
			href: '/fr/docs/self-hosting/overview/',
			icon: ServerIcon,
		},
		{
			title: 'Serveur MCP',
			description:
				'Branchez vos clients d’IA de bureau à votre espace de travail via stdio.',
			href: '/fr/docs/guide/mcp-server/',
			icon: PlugIcon,
		},
	];

	const referenceCards: ReadonlyArray<LandingCard> = [
		{
			title: 'Capacités et interfaces',
			description:
				'Autorisations des extensions, limites d’exécution et interfaces WIT.',
			href: '/fr/docs/plugins/capabilities-and-interfaces/',
			icon: LayersIcon,
		},
		{
			title: 'Format de l’espace de travail',
			description:
				'Structure de dossier v1, fichiers Markdown et synchronisation v2.',
			href: '/fr/docs/reference/workspace-format/',
			icon: BracesIcon,
		},
		{
			title: 'Architecture et sécurité',
			description: 'Frontières entre crates, isolation et modèle de menaces.',
			href: '/fr/docs/reference/architecture-and-security/',
			icon: ShieldCheckIcon,
		},
		{
			title: 'Dépannage',
			description:
				'Réglez les conflits de synchronisation, index obsolètes, journaux de diagnostic et erreurs d’extensions.',
			href: '/fr/docs/reference/troubleshooting/',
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
			Documentation de Noura
		</h1>
		<div
			class="flex flex-col gap-3 text-base leading-relaxed text-muted-foreground"
		>
			<p class="m-0">
				Noura est l’espace de travail ouvert sous licence MIT pour les humains
				et l’IA. Gardez votre second cerveau personnel ou les connaissances de
				votre entreprise en fichiers Markdown ordinaires dans un dossier qui
				vous appartient. Comme tout est en Markdown, l’IA peut gérer ce dossier
				directement pour créer et assigner des tâches, rédiger de la
				documentation, organiser des projets et enregistrer ce qu’elle doit
				retenir.
			</p>
			<p class="m-0">
				Tout hors fichiers et éditeur est une extension. Tâches et
				Calendrier sont livrées avec Noura. Projets, Graphe, Dictée,
				Transcription, Chat et Orbs se téléchargent quand vous les ajoutez.
				Noura s’enrichit d’extensions
				communautaires, maison ou créées avec des Orbs pour des outils comme un
				minuteur Pomodoro, un clavardage d’équipe, des appels ou un CRM.
				Branchez des clients d’IA externes via MCP ou activez la synchronisation
				chiffrée de bout en bout avec le service hébergé de Noura ou votre
				propre serveur.
			</p>
			<p class="m-0">
				Chaque page existe aussi en Markdown pour les agents à l’adresse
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
			Premiers pas
		</h2>
		{@render cardGrid(getStartedCards)}
	</section>

	<section class="flex flex-col gap-4" aria-labelledby="explore-heading">
		<h2
			id="explore-heading"
			class="m-0 text-2xl leading-tight font-semibold tracking-tight text-foreground"
		>
			Explorer Noura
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
			Extensions et auto-hébergement
		</h2>
		{@render cardGrid(pluginsAndSelfHostingCards)}
	</section>

	<section class="flex flex-col gap-4" aria-labelledby="reference-heading">
		<h2
			id="reference-heading"
			class="m-0 text-2xl leading-tight font-semibold tracking-tight text-foreground"
		>
			Référence et aide
		</h2>
		{@render cardGrid(referenceCards)}
	</section>
</div>
