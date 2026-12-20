export type DiagramIcon =
	| 'folder'
	| 'file-md'
	| 'database'
	| 'archive'
	| 'lock'
	| 'cloud'
	| 'calendar'
	| 'check-square'
	| 'mic'
	| 'sparkles'
	| 'code'
	| 'terminal'
	| 'shield'
	| 'alert'
	| 'git'
	| 'layers'
	| 'arrow-right'
	| 'globe'
	| 'cpu'
	| 'hard-drive'
	| 'box'
	| 'file-code'
	| 'settings'
	| 'download';

export type BadgeTone = 'neutral' | 'brand' | 'positive' | 'warning' | 'danger';

export interface DiagramBadge {
	label: string;
	tone: BadgeTone;
}

export interface TreeNode {
	icon: DiagramIcon;
	name: string;
	depth?: 0 | 1 | 2;
	badge?: DiagramBadge;
	muted?: boolean;
	highlight?: boolean;
}

export interface TreeCard {
	title: string;
	subtitle?: string;
	accent?: boolean;
	icon?: DiagramIcon;
	nodes: ReadonlyArray<TreeNode>;
	codeSnippet?: {
		label: string;
		lines: ReadonlyArray<{ text: string; tone?: 'normal' | 'muted' | 'warn' }>;
	};
	footerPoints?: ReadonlyArray<{ text: string; tone?: 'positive' | 'neutral' | 'warning' }>;
}

export interface ComparisonPoint {
	text: string;
	tone: 'positive' | 'negative' | 'neutral' | 'warning';
}

export interface CodeLine {
	tokens: ReadonlyArray<{
		text: string;
		kind?: 'plain' | 'key' | 'string' | 'section' | 'flag' | 'cmd' | 'comment' | 'meta' | 'punct' | 'num';
	}>;
}

export interface StepItem {
	number: string;
	title: string;
	detail?: string;
	codeChip?: string;
	badge?: DiagramBadge;
	tone?: 'default' | 'brand' | 'warning' | 'danger' | 'positive';
}

export interface BarItem {
	label: string;
	sublabel: string;
	value: number;
	valueLabel: string;
	tone: 'muted' | 'brand' | 'free';
}

export interface TaskPreviewRow {
	title: string;
	due: string;
	priority: string;
	priorityTone: 'high' | 'medium';
	repeat?: string;
}

export interface StackLayer {
	title: string;
	subtitle?: string;
	chips?: ReadonlyArray<string>;
	tone?: 'default' | 'warn' | 'brand' | 'muted';
	badge?: DiagramBadge;
}

export type DiagramSpec =
	| {
			kind: 'trees';
			id: string;
			lang: 'en' | 'fr';
			width: number;
			height: number;
			title: string;
			eyebrow?: string;
			left: TreeCard;
			right: TreeCard;
	  }
	| {
			kind: 'three-col';
			id: string;
			lang: 'en' | 'fr';
			width: number;
			height: number;
			title: string;
			eyebrow?: string;
			columns: ReadonlyArray<{
				title: string;
				subtitle: string;
				badge?: DiagramBadge;
				accent?: boolean;
				points: ReadonlyArray<ComparisonPoint>;
			}>;
	  }
	| {
			kind: 'kv-vs-points';
			id: string;
			lang: 'en' | 'fr';
			width: number;
			height: number;
			title: string;
			eyebrow?: string;
			left: {
				title: string;
				icon: DiagramIcon;
				badge?: DiagramBadge;
				rows: ReadonlyArray<{ label: string; value: string; mono?: boolean }>;
			};
			right: {
				title: string;
				icon: DiagramIcon;
				badge?: DiagramBadge;
				nodes: ReadonlyArray<TreeNode>;
				points: ReadonlyArray<string>;
			};
	  }
	| {
			kind: 'flow-compare';
			id: string;
			lang: 'en' | 'fr';
			width: number;
			height: number;
			title: string;
			eyebrow?: string;
			top: {
				title: string;
				badge: DiagramBadge;
				accent?: boolean;
				nodes: ReadonlyArray<{ label: string; sub: string; icon: DiagramIcon; mono?: boolean }>;
				connectors: ReadonlyArray<{ label: string; style: 'one-way' | 'two-way' | 'dashed' }>;
				notes: ReadonlyArray<{ text: string; tone: 'warning' | 'positive' | 'neutral' }>;
			};
			bottom: {
				title: string;
				badge: DiagramBadge;
				accent?: boolean;
				nodes: ReadonlyArray<{ label: string; sub: string; icon: DiagramIcon; mono?: boolean }>;
				connectors: ReadonlyArray<{ label: string; style: 'one-way' | 'two-way' | 'dashed' }>;
				notes: ReadonlyArray<{ text: string; tone: 'warning' | 'positive' | 'neutral' }>;
			};
	  }
	| {
			kind: 'silos-vs-hub';
			id: string;
			lang: 'en' | 'fr';
			width: number;
			height: number;
			title: string;
			eyebrow?: string;
			left: {
				title: string;
				subtitle?: string;
				items: ReadonlyArray<{ icon: DiagramIcon; label: string; detail: string; badge: DiagramBadge }>;
			};
			right: {
				title: string;
				subtitle?: string;
				badge: DiagramBadge;
				chips: ReadonlyArray<{ icon: DiagramIcon; label: string }>;
				points: ReadonlyArray<string>;
			};
	  }
	| {
			kind: 'code-and-list';
			id: string;
			lang: 'en' | 'fr';
			width: number;
			height: number;
			title: string;
			eyebrow?: string;
			code: {
				filename: string;
				mode: 'editor' | 'terminal';
				lines: ReadonlyArray<CodeLine>;
				fontSize?: number;
				lineNumbers?: boolean;
			};
			right: {
				title: string;
				badge?: DiagramBadge;
				accent?: boolean;
				steps: ReadonlyArray<{
					label: string;
					title: string;
					detail?: string;
					monoChip?: string;
					icon?: DiagramIcon;
				}>;
			};
			leftRatio?: string;
	  }
	| {
			kind: 'stacks';
			id: string;
			lang: 'en' | 'fr';
			width: number;
			height: number;
			title: string;
			eyebrow?: string;
			left: {
				title: string;
				badge: DiagramBadge;
				layers: ReadonlyArray<StackLayer>;
				connectorLabel?: string;
			};
			right: {
				title: string;
				badge: DiagramBadge;
				accent?: boolean;
				layers: ReadonlyArray<StackLayer>;
				connectorLabel?: string;
				note?: string;
			};
	  }
	| {
			kind: 'timeline-and-guard';
			id: string;
			lang: 'en' | 'fr';
			width: number;
			height: number;
			title: string;
			eyebrow?: string;
			left: {
				title: string;
				badge?: DiagramBadge;
				steps: ReadonlyArray<StepItem>;
				callout?: { label: string; text: string; tone: 'warning' | 'danger' | 'neutral' };
			};
			right: {
				title: string;
				badge?: DiagramBadge;
				accent?: boolean;
				points: ReadonlyArray<{ icon: DiagramIcon; title: string; detail: string }>;
			};
	  }
	| {
			kind: 'bar-chart';
			id: string;
			lang: 'en' | 'fr';
			width: number;
			height: number;
			title: string;
			eyebrow?: string;
			maxValue: number;
			bars: ReadonlyArray<BarItem>;
			footerTitle: string;
			footerItems: ReadonlyArray<{ label: string; value: string; accent?: boolean }>;
	  }
	| {
			kind: 'code-vs-ui';
			id: string;
			lang: 'en' | 'fr';
			width: number;
			height: number;
			title: string;
			eyebrow?: string;
			left: {
				title: string;
				filename: string;
				lines: ReadonlyArray<string>;
				queryLines: ReadonlyArray<string>;
			};
			right: {
				title: string;
				badge: DiagramBadge;
				toolbarLabel: string;
				filterChips: ReadonlyArray<string>;
				tasks: ReadonlyArray<TaskPreviewRow>;
				points: ReadonlyArray<string>;
			};
	  }
	| {
			kind: 'steps-vs-benefits';
			id: string;
			lang: 'en' | 'fr';
			width: number;
			height: number;
			title: string;
			eyebrow?: string;
			left: {
				title: string;
				badge: DiagramBadge;
				steps: ReadonlyArray<{ number: string; title: string; detail: string }>;
			};
			right: {
				title: string;
				badge: DiagramBadge;
				accent?: boolean;
				items: ReadonlyArray<{ icon: DiagramIcon; title: string; detail: string }>;
			};
	  };

export const diagrams: ReadonlyArray<DiagramSpec> = [
	// 1. obsidian-vs-trilium (EN & FR)
	{
		kind: 'trees',
		id: 'obsidian-vs-trilium-storage-en',
		lang: 'en',
		width: 1840,
		height: 820,
		eyebrow: 'Storage architecture',
		title: 'Where your notes live on disk',
		left: {
			title: 'Obsidian vault',
			subtitle: 'Ordinary Markdown files',
			icon: 'folder',
			accent: true,
			nodes: [
				{ icon: 'folder', name: 'vault/', depth: 0 },
				{ icon: 'folder', name: 'projects/', depth: 1 },
				{
					icon: 'file-md',
					name: 'q1-roadmap.md',
					depth: 2,
					highlight: true,
					badge: { label: 'Git-diffable', tone: 'brand' },
				},
				{ icon: 'folder', name: 'daily/', depth: 1 },
				{
					icon: 'file-md',
					name: '2026-12-20.md',
					depth: 2,
					badge: { label: 'Plain Markdown', tone: 'positive' },
				},
			],
			footerPoints: [
				{
					text: 'Any editor, script, backup tool, or local agent can read and edit files directly.',
					tone: 'positive',
				},
			],
		},
		right: {
			title: 'TriliumNext data directory',
			subtitle: 'Centralized SQLite database',
			icon: 'database',
			nodes: [
				{ icon: 'folder', name: 'trilium-data/', depth: 0 },
				{
					icon: 'database',
					name: 'document.db',
					depth: 1,
					highlight: false,
					badge: { label: 'Single SQLite DB', tone: 'warning' },
				},
				{
					icon: 'archive',
					name: 'backup/',
					depth: 1,
					badge: { label: 'DB snapshots', tone: 'neutral' },
				},
			],
			footerPoints: [
				{
					text: 'Note cloning, subtree hoisting, and attribute inheritance work without duplicating text.',
					tone: 'neutral',
				},
				{
					text: 'Requires Markdown or HTML export before external tools can read individual notes.',
					tone: 'warning',
				},
			],
		},
	},
	{
		kind: 'trees',
		id: 'obsidian-vs-trilium-storage-fr',
		lang: 'fr',
		width: 1840,
		height: 820,
		eyebrow: 'Architecture de stockage',
		title: 'Où vos notes vivent sur le disque',
		left: {
			title: 'Coffre Obsidian',
			subtitle: 'Fichiers Markdown ordinaires',
			icon: 'folder',
			accent: true,
			nodes: [
				{ icon: 'folder', name: 'coffre/', depth: 0 },
				{ icon: 'folder', name: 'projets/', depth: 1 },
				{
					icon: 'file-md',
					name: 'feuille-de-route.md',
					depth: 2,
					highlight: true,
					badge: { label: 'Suivi Git', tone: 'brand' },
				},
				{ icon: 'folder', name: 'journal/', depth: 1 },
				{
					icon: 'file-md',
					name: '2026-12-20.md',
					depth: 2,
					badge: { label: 'Markdown brut', tone: 'positive' },
				},
			],
			footerPoints: [
				{
					text: 'Tout éditeur, script, outil de sauvegarde ou agent local lit et modifie vos fichiers.',
					tone: 'positive',
				},
			],
		},
		right: {
			title: 'Dossier TriliumNext',
			subtitle: 'Base SQLite centralisée',
			icon: 'database',
			nodes: [
				{ icon: 'folder', name: 'trilium-data/', depth: 0 },
				{
					icon: 'database',
					name: 'document.db',
					depth: 1,
					badge: { label: 'Base SQLite unique', tone: 'warning' },
				},
				{
					icon: 'archive',
					name: 'backup/',
					depth: 1,
					badge: { label: 'Sauvegardes DB', tone: 'neutral' },
				},
			],
			footerPoints: [
				{
					text: 'Clonage de notes, hissage et héritage d’attributs sans dupliquer le texte.',
					tone: 'neutral',
				},
				{
					text: 'Export Markdown ou HTML requis pour lire une note depuis un outil externe.',
					tone: 'warning',
				},
			],
		},
	},

	// 2. notion-vs-trilium (EN & FR)
	{
		kind: 'three-col',
		id: 'notion-vs-trilium-gap-en',
		lang: 'en',
		width: 1840,
		height: 820,
		eyebrow: 'Trade-off comparison',
		title: 'What each workspace asks you to trade',
		columns: [
			{
				title: 'Notion',
				subtitle: 'Hosted cloud database',
				badge: { label: '$10–$20 / seat', tone: 'neutral' },
				points: [
					{ text: 'Polished tasks, boards, and zero-ops setup', tone: 'positive' },
					{ text: 'Vendor holds encryption keys', tone: 'negative' },
					{ text: 'Cloud AI runs over hosted notes', tone: 'negative' },
					{ text: 'Messy Markdown & CSV exports', tone: 'negative' },
				],
			},
			{
				title: 'TriliumNext',
				subtitle: 'Self-hosted tree app',
				badge: { label: 'AGPL-3.0', tone: 'neutral' },
				points: [
					{ text: 'Free Docker sync and deep tree cloning', tone: 'positive' },
					{ text: 'Notes locked inside document.db SQLite', tone: 'negative' },
					{ text: 'Custom JS scripts needed for tasks', tone: 'negative' },
					{ text: 'Dated interface, no native iOS app', tone: 'negative' },
				],
			},
			{
				title: 'Noura',
				subtitle: 'One local Markdown folder',
				badge: { label: 'MIT · Per account', tone: 'brand' },
				accent: true,
				points: [
					{ text: 'Plain Markdown files + disposable SQLite cache', tone: 'positive' },
					{ text: 'Built-in Tasks, Projects, Calendar & Transcription', tone: 'positive' },
					{ text: 'Native Rust + egui desktop app', tone: 'positive' },
					{ text: 'MIT E2EE sync server or per-account plans', tone: 'positive' },
				],
			},
		],
	},
	{
		kind: 'three-col',
		id: 'notion-vs-trilium-gap-fr',
		lang: 'fr',
		width: 1840,
		height: 820,
		eyebrow: 'Comparatif des compromis',
		title: 'Ce que chaque outil vous demande de céder',
		columns: [
			{
				title: 'Notion',
				subtitle: 'Base infonuagique hébergée',
				badge: { label: '10–20 $ / siège', tone: 'neutral' },
				points: [
					{ text: 'Tâches, tableaux et mise en route immédiate', tone: 'positive' },
					{ text: 'Clés de chiffrement chez l’éditeur', tone: 'negative' },
					{ text: 'IA dans le nuage sur vos notes', tone: 'negative' },
					{ text: 'Exports Markdown et CSV fragiles', tone: 'negative' },
				],
			},
			{
				title: 'TriliumNext',
				subtitle: 'Arbre auto-hébergé',
				badge: { label: 'AGPL-3.0', tone: 'neutral' },
				points: [
					{ text: 'Synchro Docker libre et clonage de notes', tone: 'positive' },
					{ text: 'Tout stocké dans document.db (SQLite)', tone: 'negative' },
					{ text: 'Scripts JS requis pour gérer des tâches', tone: 'negative' },
					{ text: 'Interface datée et aucune app iOS', tone: 'negative' },
				],
			},
			{
				title: 'Noura',
				subtitle: 'Un seul dossier Markdown',
				badge: { label: 'MIT · Par compte', tone: 'brand' },
				accent: true,
				points: [
					{ text: 'Fichiers Markdown + index SQLite jetable', tone: 'positive' },
					{ text: 'Tâches, Projets, Calendrier et Transcription inclus', tone: 'positive' },
					{ text: 'Application de bureau native en Rust et egui', tone: 'positive' },
					{ text: 'Synchro chiffrée MIT ou forfait par compte', tone: 'positive' },
				],
			},
		],
	},

	// 3. noura-vs-trilium (EN & FR)
	{
		kind: 'kv-vs-points',
		id: 'noura-vs-trilium-storage-en',
		lang: 'en',
		width: 1840,
		height: 820,
		eyebrow: 'Storage & workflows',
		title: 'SQLite document tree vs. plain Markdown folder',
		left: {
			title: 'TriliumNext',
			icon: 'database',
			badge: { label: 'Database-first', tone: 'warning' },
			rows: [
				{ label: 'Storage', value: '~/.local/share/trilium-data/document.db', mono: true },
				{ label: 'Format', value: 'SQLite rows with HTML note bodies' },
				{ label: 'Edits', value: 'Desktop or web interface only' },
				{ label: 'Tasks', value: 'Note template + #dueDate attributes' },
				{ label: 'Queries', value: 'Attached JS backend/frontend script' },
			],
		},
		right: {
			title: 'Noura',
			icon: 'folder',
			badge: { label: 'File-first', tone: 'brand' },
			nodes: [
				{
					icon: 'folder',
					name: 'workspace/',
					depth: 0,
					badge: { label: 'Canonical', tone: 'positive' },
				},
				{ icon: 'file-md', name: 'notes · tasks · projects · transcripts', depth: 1 },
				{
					icon: 'database',
					name: 'index.sqlite',
					depth: 0,
					muted: true,
					badge: { label: 'Outside · Cache', tone: 'neutral' },
				},
			],
			points: [
				'Every record stays plain Markdown inside one ordinary folder.',
				'Delete index.sqlite anytime; Noura rebuilds it cleanly from disk.',
				'Tasks, Projects, Calendar, and Transcription need zero scripting.',
			],
		},
	},
	{
		kind: 'kv-vs-points',
		id: 'noura-vs-trilium-storage-fr',
		lang: 'fr',
		width: 1840,
		height: 820,
		eyebrow: 'Stockage et flux de travail',
		title: 'Base SQLite contre dossier Markdown ordinaire',
		left: {
			title: 'TriliumNext',
			icon: 'database',
			badge: { label: 'Base centrale', tone: 'warning' },
			rows: [
				{ label: 'Stockage', value: '~/.local/share/trilium-data/document.db', mono: true },
				{ label: 'Format', value: 'Tables SQLite et contenu HTML' },
				{ label: 'Édition', value: 'Via l’app ou l’interface web uniquement' },
				{ label: 'Tâches', value: 'Modèle de note + attribut #dueDate' },
				{ label: 'Vues', value: 'Script JS attaché à une note' },
			],
		},
		right: {
			title: 'Noura',
			icon: 'folder',
			badge: { label: 'Fichiers d’abord', tone: 'brand' },
			nodes: [
				{
					icon: 'folder',
					name: 'espace/',
					depth: 0,
					badge: { label: 'Canonique', tone: 'positive' },
				},
				{ icon: 'file-md', name: 'notes · tâches · projets · transcriptions', depth: 1 },
				{
					icon: 'database',
					name: 'index.sqlite',
					depth: 0,
					muted: true,
					badge: { label: 'Externe · Cache', tone: 'neutral' },
				},
			],
			points: [
				'Chaque donnée reste un fichier Markdown lisible dans un dossier.',
				'Supprimez index.sqlite : Noura le reconstruit depuis le disque.',
				'Tâches, Projets, Calendrier et Transcription marchent sans coder.',
			],
		},
	},

	// 4. noura-vs-joplin (EN & FR)
	{
		kind: 'trees',
		id: 'noura-vs-joplin-folder-en',
		lang: 'en',
		width: 1840,
		height: 860,
		eyebrow: 'On-disk layout',
		title: 'UUID sync blobs vs. human-readable folders',
		left: {
			title: 'Joplin sync target folder',
			subtitle: 'Opaque IDs generated for sync',
			icon: 'database',
			nodes: [
				{
					icon: 'file-md',
					name: '1a2b3c4d9f8e7a6b...8d.md',
					depth: 0,
					badge: { label: 'UUID name', tone: 'warning' },
				},
				{ icon: 'file-md', name: '8e7f6a5b4c3d2e1f...3b.md', depth: 0 },
				{ icon: 'folder', name: 'locks/', depth: 0, muted: true },
				{ icon: 'folder', name: '.resource/', depth: 0, muted: true },
			],
			codeSnippet: {
				label: 'Inside 1a2b3c4d...md',
				lines: [
					{ text: 'Q3 roadmap notes' },
					{ text: 'id: 1a2b3c4d9f8e7a6b5c4d3e2f1a0b9c8d', tone: 'muted' },
					{ text: 'parent_id: 8e7f6a5b4c3d2e1f0a9b8c7d6e5f4a3b', tone: 'muted' },
					{ text: 'type_: 1   # editing directly breaks sync', tone: 'warn' },
				],
			},
		},
		right: {
			title: 'Noura workspace folder',
			subtitle: 'Readable paths you own',
			icon: 'folder',
			accent: true,
			nodes: [
				{ icon: 'folder', name: 'projects/', depth: 0 },
				{
					icon: 'file-md',
					name: 'q3-roadmap.md',
					depth: 1,
					highlight: true,
					badge: { label: 'Git-friendly', tone: 'brand' },
				},
				{ icon: 'folder', name: 'tasks/', depth: 0 },
				{
					icon: 'file-md',
					name: 'review-api-prs.md',
					depth: 1,
					badge: { label: 'Editable', tone: 'positive' },
				},
				{
					icon: 'database',
					name: 'index.sqlite',
					depth: 0,
					muted: true,
					badge: { label: 'Outside · Cache', tone: 'neutral' },
				},
			],
			footerPoints: [
				{ text: 'Open and edit any file directly in VS Code, Vim, or Git.', tone: 'positive' },
				{ text: 'Revision checks and stable IDs protect external edits and moves.', tone: 'positive' },
			],
		},
	},
	{
		kind: 'trees',
		id: 'noura-vs-joplin-folder-fr',
		lang: 'fr',
		width: 1840,
		height: 860,
		eyebrow: 'Organisation sur disque',
		title: 'Blobs UUID contre dossiers lisibles',
		left: {
			title: 'Dossier de synchronisation Joplin',
			subtitle: 'Identifiants opaques réservés à la synchro',
			icon: 'database',
			nodes: [
				{
					icon: 'file-md',
					name: '1a2b3c4d9f8e7a6b...8d.md',
					depth: 0,
					badge: { label: 'Nom UUID', tone: 'warning' },
				},
				{ icon: 'file-md', name: '8e7f6a5b4c3d2e1f...3b.md', depth: 0 },
				{ icon: 'folder', name: 'locks/', depth: 0, muted: true },
				{ icon: 'folder', name: '.resource/', depth: 0, muted: true },
			],
			codeSnippet: {
				label: 'Contenu de 1a2b3c4d...md',
				lines: [
					{ text: 'Notes feuille de route T3' },
					{ text: 'id: 1a2b3c4d9f8e7a6b5c4d3e2f1a0b9c8d', tone: 'muted' },
					{ text: 'parent_id: 8e7f6a5b4c3d2e1f0a9b8c7d6e5f4a3b', tone: 'muted' },
					{ text: 'type_: 1   # éditer ici casse la synchro', tone: 'warn' },
				],
			},
		},
		right: {
			title: 'Dossier de travail Noura',
			subtitle: 'Chemins clairs sous votre contrôle',
			icon: 'folder',
			accent: true,
			nodes: [
				{ icon: 'folder', name: 'projets/', depth: 0 },
				{
					icon: 'file-md',
					name: 'feuille-de-route-t3.md',
					depth: 1,
					highlight: true,
					badge: { label: 'Compatible Git', tone: 'brand' },
				},
				{ icon: 'folder', name: 'taches/', depth: 0 },
				{
					icon: 'file-md',
					name: 'relire-pr-api.md',
					depth: 1,
					badge: { label: 'Éditable', tone: 'positive' },
				},
				{
					icon: 'database',
					name: 'index.sqlite',
					depth: 0,
					muted: true,
					badge: { label: 'Externe · Cache', tone: 'neutral' },
				},
			],
			footerPoints: [
				{ text: 'Ouvrez et modifiez vos fichiers dans VS Code, Vim ou Git.', tone: 'positive' },
				{ text: 'Contrôles de révision et identifiants stables protègent vos ajouts.', tone: 'positive' },
			],
		},
	},

	// 5. noura-vs-logseq (EN & FR)
	{
		kind: 'flow-compare',
		id: 'noura-vs-logseq-sqlite-shift-en',
		lang: 'en',
		width: 1840,
		height: 860,
		eyebrow: 'Source of truth',
		title: 'One-way Markdown Mirror vs. canonical Markdown files',
		top: {
			title: 'Logseq 2.0 DB mode',
			badge: { label: 'SQLite canonical', tone: 'warning' },
			nodes: [
				{ icon: 'database', label: 'graph.sqlite', sub: 'Binary canonical store', mono: true },
				{ icon: 'folder', label: 'mirror/markdown/', sub: 'One-way projection', mono: true },
				{ icon: 'code', label: 'VS Code / Git', sub: 'External edit overwritten' },
			],
			connectors: [
				{ label: 'Export only', style: 'one-way' },
				{ label: 'Overwritten', style: 'dashed' },
			],
			notes: [
				{ text: 'Syncthing, Git, and iCloud are unsafe on a live SQLite file.', tone: 'warning' },
				{ text: 'Legacy Markdown plugins break in DB mode.', tone: 'warning' },
			],
		},
		bottom: {
			title: 'Noura workspace',
			badge: { label: 'Files canonical', tone: 'brand' },
			accent: true,
			nodes: [
				{ icon: 'folder', label: 'workspace/*.md', sub: 'Plain Markdown on disk', mono: true },
				{ icon: 'code', label: 'VS Code / Neovim / Git', sub: 'Revision-checked edits' },
				{ icon: 'database', label: 'index.sqlite', sub: 'Disposable search cache', mono: true },
			],
			connectors: [
				{ label: 'Two-way safe', style: 'two-way' },
				{ label: 'Rebuildable', style: 'dashed' },
			],
			notes: [
				{ text: 'Edit files anywhere; expected_revision prevents silent overwrites.', tone: 'positive' },
				{ text: 'Delete index.sqlite anytime and Noura rebuilds state from disk.', tone: 'positive' },
			],
		},
	},
	{
		kind: 'flow-compare',
		id: 'noura-vs-logseq-sqlite-shift-fr',
		lang: 'fr',
		width: 1840,
		height: 860,
		eyebrow: 'Source de vérité',
		title: 'Miroir Markdown à sens unique contre fichiers canoniques',
		top: {
			title: 'Mode Logseq 2.0 DB',
			badge: { label: 'SQLite canonique', tone: 'warning' },
			nodes: [
				{ icon: 'database', label: 'graph.sqlite', sub: 'Base binaire principale', mono: true },
				{ icon: 'folder', label: 'mirror/markdown/', sub: 'Export à sens unique', mono: true },
				{ icon: 'code', label: 'VS Code / Git', sub: 'Édition externe écrasée' },
			],
			connectors: [
				{ label: 'Export seul', style: 'one-way' },
				{ label: 'Écrasé', style: 'dashed' },
			],
			notes: [
				{ text: 'Syncthing, Git et iCloud sont risqués sur un SQLite actif.', tone: 'warning' },
				{ text: 'Les anciennes extensions Markdown ne marchent plus en DB.', tone: 'warning' },
			],
		},
		bottom: {
			title: 'Espace Noura',
			badge: { label: 'Fichiers canoniques', tone: 'brand' },
			accent: true,
			nodes: [
				{ icon: 'folder', label: 'espace/*.md', sub: 'Markdown brut sur disque', mono: true },
				{ icon: 'code', label: 'VS Code / Neovim / Git', sub: 'Révisions vérifiées' },
				{ icon: 'database', label: 'index.sqlite', sub: 'Cache jetable', mono: true },
			],
			connectors: [
				{ label: 'Double sens', style: 'two-way' },
				{ label: 'Reconstructible', style: 'dashed' },
			],
			notes: [
				{ text: 'Modifiez vos notes ailleurs sans écrasement silencieux.', tone: 'positive' },
				{ text: 'Supprimez index.sqlite : Noura reconstruit tout depuis le disque.', tone: 'positive' },
			],
		},
	},

	// 6. interoperable-context-needs-more-than-local-notes (EN & FR)
	{
		kind: 'silos-vs-hub',
		id: 'interoperable-context-silos-en',
		lang: 'en',
		width: 1840,
		height: 860,
		eyebrow: 'Workspace interoperability',
		title: 'Local notes beside cloud silos vs. one folder',
		left: {
			title: 'Local notes + five cloud silos',
			subtitle: 'Agents only see a slice of your work',
			items: [
				{ icon: 'file-md', label: 'Notes', detail: 'Local Markdown folder', badge: { label: 'On disk', tone: 'positive' } },
				{ icon: 'check-square', label: 'Tasks', detail: 'Cloud task tracker', badge: { label: 'OAuth API', tone: 'warning' } },
				{ icon: 'calendar', label: 'Calendar', detail: 'Hosted calendar service', badge: { label: 'Hosted API', tone: 'warning' } },
				{ icon: 'mic', label: 'Meetings', detail: 'Cloud recorder & transcripts', badge: { label: 'Cloud silo', tone: 'warning' } },
				{ icon: 'sparkles', label: 'AI chats & memory', detail: 'Locked inside chat host', badge: { label: 'Closed', tone: 'danger' } },
			],
		},
		right: {
			title: 'One Markdown folder',
			subtitle: 'Every tool reads the same disk state',
			badge: { label: 'Offline · No API key', tone: 'brand' },
			chips: [
				{ icon: 'file-md', label: 'notes/' },
				{ icon: 'check-square', label: 'tasks/' },
				{ icon: 'layers', label: 'projects/' },
				{ icon: 'calendar', label: 'calendar/' },
				{ icon: 'mic', label: 'transcripts/' },
				{ icon: 'sparkles', label: 'ai-memory/' },
			],
			points: [
				'Notes, tasks, projects, calendar, and transcripts stay as plain Markdown files.',
				'AI chat history and Orb memory live in the same folder instead of a host cloud.',
				'Any local tool, script, or agent works on the folder offline with no API key.',
			],
		},
	},
	{
		kind: 'silos-vs-hub',
		id: 'interoperable-context-silos-fr',
		lang: 'fr',
		width: 1840,
		height: 860,
		eyebrow: 'Interopérabilité',
		title: 'Notes locales en silos contre un seul dossier',
		left: {
			title: 'Notes locales + cinq silos en ligne',
			subtitle: 'Les agents ne voient qu’une partie du travail',
			items: [
				{ icon: 'file-md', label: 'Notes', detail: 'Dossier Markdown local', badge: { label: 'Sur disque', tone: 'positive' } },
				{ icon: 'check-square', label: 'Tâches', detail: 'Outil en ligne séparé', badge: { label: 'API OAuth', tone: 'warning' } },
				{ icon: 'calendar', label: 'Calendrier', detail: 'Agenda hébergé', badge: { label: 'API distante', tone: 'warning' } },
				{ icon: 'mic', label: 'Réunions', detail: 'Enregistreur infonuagique', badge: { label: 'Silo cloud', tone: 'warning' } },
				{ icon: 'sparkles', label: 'Chats et mémoire IA', detail: 'Enfermés chez l’éditeur', badge: { label: 'Fermé', tone: 'danger' } },
			],
		},
		right: {
			title: 'Un seul dossier Markdown',
			subtitle: 'Tout votre espace sur votre disque',
			badge: { label: 'Hors ligne · Sans clé', tone: 'brand' },
			chips: [
				{ icon: 'file-md', label: 'notes/' },
				{ icon: 'check-square', label: 'taches/' },
				{ icon: 'layers', label: 'projets/' },
				{ icon: 'calendar', label: 'calendrier/' },
				{ icon: 'mic', label: 'transcriptions/' },
				{ icon: 'sparkles', label: 'memoire-ia/' },
			],
			points: [
				'Notes, tâches, projets, calendrier et transcriptions restent en Markdown.',
				'L’historique de chat IA et la mémoire des Orbs vivent dans le même dossier.',
				'N’importe quel outil, script ou agent lit le dossier hors ligne sans clé API.',
			],
		},
	},

	// 7. connect-claude-cursor-local-llms-to-markdown-via-mcp (EN & FR)
	{
		kind: 'code-and-list',
		id: 'mcp-config-en',
		lang: 'en',
		width: 1840,
		height: 800,
		eyebrow: 'MCP configuration',
		title: 'Connect Claude or Cursor to your local folder',
		leftRatio: '1.18fr 1fr',
		code: {
			filename: 'mcp.json',
			mode: 'editor',
			fontSize: 20,
			lineNumbers: true,
			lines: [
				{ tokens: [{ text: '{', kind: 'punct' }] },
				{ tokens: [{ text: '  ' }, { text: '"mcpServers"', kind: 'key' }, { text: ': {', kind: 'punct' }] },
				{ tokens: [{ text: '    ' }, { text: '"noura"', kind: 'key' }, { text: ': {', kind: 'punct' }] },
				{
					tokens: [
						{ text: '      ' },
						{ text: '"command"', kind: 'key' },
						{ text: ': ', kind: 'punct' },
						{ text: '"/Applications/Noura.app/Contents/MacOS/noura"', kind: 'string' },
						{ text: ',', kind: 'punct' },
					],
				},
				{
					tokens: [
						{ text: '      ' },
						{ text: '"args"', kind: 'key' },
						{ text: ': [', kind: 'punct' },
						{ text: '"mcp"', kind: 'string' },
						{ text: ', ', kind: 'punct' },
						{ text: '"--workspace"', kind: 'string' },
						{ text: ', ', kind: 'punct' },
						{ text: '"/path/to/workspace"', kind: 'string' },
						{ text: ']', kind: 'punct' },
					],
				},
				{ tokens: [{ text: '    }', kind: 'punct' }] },
				{ tokens: [{ text: '  }', kind: 'punct' }] },
				{ tokens: [{ text: '}', kind: 'punct' }] },
			],
		},
		right: {
			title: 'Binary path by platform',
			badge: { label: 'Local stdio', tone: 'brand' },
			accent: true,
			steps: [
				{
					label: 'macOS',
					title: 'Move Noura to /Applications first',
					detail: 'Avoids temporary AppTranslocation paths.',
					monoChip: '/Applications/Noura.app/.../noura',
				},
				{
					label: 'Linux (package)',
					title: 'Use the installed binary path',
					monoChip: '/usr/bin/noura',
				},
				{
					label: 'Linux (AppImage)',
					title: 'Point directly to the .AppImage file',
					detail: 'Do not point to /tmp/.mount_... directories.',
				},
				{
					label: 'Windows',
					title: 'Use your installed executable path',
					monoChip: 'noura.exe',
				},
			],
		},
	},
	{
		kind: 'code-and-list',
		id: 'mcp-config-fr',
		lang: 'fr',
		width: 1840,
		height: 800,
		eyebrow: 'Configuration MCP',
		title: 'Connecter Claude ou Cursor à votre dossier local',
		leftRatio: '1.18fr 1fr',
		code: {
			filename: 'mcp.json',
			mode: 'editor',
			fontSize: 20,
			lineNumbers: true,
			lines: [
				{ tokens: [{ text: '{', kind: 'punct' }] },
				{ tokens: [{ text: '  ' }, { text: '"mcpServers"', kind: 'key' }, { text: ': {', kind: 'punct' }] },
				{ tokens: [{ text: '    ' }, { text: '"noura"', kind: 'key' }, { text: ': {', kind: 'punct' }] },
				{
					tokens: [
						{ text: '      ' },
						{ text: '"command"', kind: 'key' },
						{ text: ': ', kind: 'punct' },
						{ text: '"/Applications/Noura.app/Contents/MacOS/noura"', kind: 'string' },
						{ text: ',', kind: 'punct' },
					],
				},
				{
					tokens: [
						{ text: '      ' },
						{ text: '"args"', kind: 'key' },
						{ text: ': [', kind: 'punct' },
						{ text: '"mcp"', kind: 'string' },
						{ text: ', ', kind: 'punct' },
						{ text: '"--workspace"', kind: 'string' },
						{ text: ', ', kind: 'punct' },
						{ text: '"/chemin/vers/espace"', kind: 'string' },
						{ text: ']', kind: 'punct' },
					],
				},
				{ tokens: [{ text: '    }', kind: 'punct' }] },
				{ tokens: [{ text: '  }', kind: 'punct' }] },
				{ tokens: [{ text: '}', kind: 'punct' }] },
			],
		},
		right: {
			title: 'Chemin d’exécutable par système',
			badge: { label: 'Stdio local', tone: 'brand' },
			accent: true,
			steps: [
				{
					label: 'macOS',
					title: 'Déplacez Noura dans /Applications',
					detail: 'Évite un chemin temporaire AppTranslocation.',
					monoChip: '/Applications/Noura.app/.../noura',
				},
				{
					label: 'Linux (paquet)',
					title: 'Utilisez le binaire installé',
					monoChip: '/usr/bin/noura',
				},
				{
					label: 'Linux (AppImage)',
					title: 'Pointez vers le fichier .AppImage',
					detail: 'Évitez les dossiers temporaires /tmp/.mount_... .',
				},
				{
					label: 'Windows',
					title: 'Indiquez le chemin de l’exécutable',
					monoChip: 'noura.exe',
				},
			],
		},
	},

	// 8. why-every-feature-is-a-webassembly-plugin (EN & FR)
	{
		kind: 'code-and-list',
		id: 'wasm-plugin-manifest-en',
		lang: 'en',
		width: 1840,
		height: 880,
		eyebrow: 'Plugin capability boundary',
		title: 'How a WebAssembly manifest maps to Noura',
		leftRatio: '1.05fr 1fr',
		code: {
			filename: 'plugin.toml',
			mode: 'editor',
			fontSize: 21,
			lineNumbers: true,
			lines: [
				{ tokens: [{ text: 'id', kind: 'key' }, { text: ' = ', kind: 'punct' }, { text: '"tasks"', kind: 'string' }] },
				{ tokens: [{ text: 'name', kind: 'key' }, { text: ' = ', kind: 'punct' }, { text: '"Tasks"', kind: 'string' }] },
				{ tokens: [{ text: 'version', kind: 'key' }, { text: ' = ', kind: 'punct' }, { text: '"0.1.0"', kind: 'string' }] },
				{ tokens: [{ text: 'interface-version', kind: 'key' }, { text: ' = ', kind: 'punct' }, { text: '"0.1.0"', kind: 'string' }] },
				{ tokens: [{ text: 'entry', kind: 'key' }, { text: ' = ', kind: 'punct' }, { text: '"tasks_plugin.wasm"', kind: 'string' }] },
				{ tokens: [{ text: 'platforms', kind: 'key' }, { text: ' = [', kind: 'punct' }, { text: '"desktop"', kind: 'string' }, { text: ']', kind: 'punct' }] },
				{ tokens: [] },
				{ tokens: [{ text: '[[capabilities]]', kind: 'section' }] },
				{ tokens: [{ text: 'name', kind: 'key' }, { text: ' = ', kind: 'punct' }, { text: '"workspace-read"', kind: 'string' }] },
				{ tokens: [{ text: '[[capabilities]]', kind: 'section' }] },
				{ tokens: [{ text: 'name', kind: 'key' }, { text: ' = ', kind: 'punct' }, { text: '"object-types"', kind: 'string' }] },
				{ tokens: [{ text: '[[capabilities]]', kind: 'section' }] },
				{ tokens: [{ text: 'name', kind: 'key' }, { text: ' = ', kind: 'punct' }, { text: '"views"', kind: 'string' }] },
				{ tokens: [{ text: '[[capabilities]]', kind: 'section' }] },
				{ tokens: [{ text: 'name', kind: 'key' }, { text: ' = ', kind: 'punct' }, { text: '"commands"', kind: 'string' }] },
				{ tokens: [{ text: '[[capabilities]]', kind: 'section' }] },
				{ tokens: [{ text: 'name', kind: 'key' }, { text: ' = ', kind: 'punct' }, { text: '"tools"', kind: 'string' }] },
				{ tokens: [{ text: 'read-only', kind: 'key' }, { text: ' = [', kind: 'punct' }, { text: '"list"', kind: 'string' }, { text: ']', kind: 'punct' }] },
			],
		},
		right: {
			title: 'Enforced by plugin-host',
			badge: { label: 'Wasmtime sandbox', tone: 'brand' },
			accent: true,
			steps: [
				{
					label: '01 · Capabilities',
					title: 'Checked on every boundary call',
					detail: 'Host imports and plugin exports are validated against user-approved grants before code runs.',
					icon: 'shield',
				},
				{
					label: '02 · Views',
					title: 'Drawn with native egui widgets',
					detail: 'UI trees returned by views are validated and styled with Noura theme tokens.',
					icon: 'layers',
				},
				{
					label: '03 · Objects',
					title: 'Saved as plain Markdown files',
					detail: 'Durable task records include YAML frontmatter and stable IDs right in your folder.',
					icon: 'file-md',
				},
			],
		},
	},
	{
		kind: 'code-and-list',
		id: 'wasm-plugin-manifest-fr',
		lang: 'fr',
		width: 1840,
		height: 880,
		eyebrow: 'Frontière de permissions',
		title: 'Ce que Noura applique à partir de plugin.toml',
		leftRatio: '1.05fr 1fr',
		code: {
			filename: 'plugin.toml',
			mode: 'editor',
			fontSize: 21,
			lineNumbers: true,
			lines: [
				{ tokens: [{ text: 'id', kind: 'key' }, { text: ' = ', kind: 'punct' }, { text: '"tasks"', kind: 'string' }] },
				{ tokens: [{ text: 'name', kind: 'key' }, { text: ' = ', kind: 'punct' }, { text: '"Tasks"', kind: 'string' }] },
				{ tokens: [{ text: 'version', kind: 'key' }, { text: ' = ', kind: 'punct' }, { text: '"0.1.0"', kind: 'string' }] },
				{ tokens: [{ text: 'interface-version', kind: 'key' }, { text: ' = ', kind: 'punct' }, { text: '"0.1.0"', kind: 'string' }] },
				{ tokens: [{ text: 'entry', kind: 'key' }, { text: ' = ', kind: 'punct' }, { text: '"tasks_plugin.wasm"', kind: 'string' }] },
				{ tokens: [{ text: 'platforms', kind: 'key' }, { text: ' = [', kind: 'punct' }, { text: '"desktop"', kind: 'string' }, { text: ']', kind: 'punct' }] },
				{ tokens: [] },
				{ tokens: [{ text: '[[capabilities]]', kind: 'section' }] },
				{ tokens: [{ text: 'name', kind: 'key' }, { text: ' = ', kind: 'punct' }, { text: '"workspace-read"', kind: 'string' }] },
				{ tokens: [{ text: '[[capabilities]]', kind: 'section' }] },
				{ tokens: [{ text: 'name', kind: 'key' }, { text: ' = ', kind: 'punct' }, { text: '"object-types"', kind: 'string' }] },
				{ tokens: [{ text: '[[capabilities]]', kind: 'section' }] },
				{ tokens: [{ text: 'name', kind: 'key' }, { text: ' = ', kind: 'punct' }, { text: '"views"', kind: 'string' }] },
				{ tokens: [{ text: '[[capabilities]]', kind: 'section' }] },
				{ tokens: [{ text: 'name', kind: 'key' }, { text: ' = ', kind: 'punct' }, { text: '"commands"', kind: 'string' }] },
				{ tokens: [{ text: '[[capabilities]]', kind: 'section' }] },
				{ tokens: [{ text: 'name', kind: 'key' }, { text: ' = ', kind: 'punct' }, { text: '"tools"', kind: 'string' }] },
				{ tokens: [{ text: 'read-only', kind: 'key' }, { text: ' = [', kind: 'punct' }, { text: '"list"', kind: 'string' }, { text: ']', kind: 'punct' }] },
			],
		},
		right: {
			title: 'Appliqué par plugin-host',
			badge: { label: 'Bac à sable Wasmtime', tone: 'brand' },
			accent: true,
			steps: [
				{
					label: '01 · Permissions',
					title: 'Vérifiées à chaque appel',
					detail: 'Chaque import et export est validé selon les autorisations accordées sur l’appareil.',
					icon: 'shield',
				},
				{
					label: '02 · Vues',
					title: 'Dessinées en egui natif',
					detail: 'Les arbres d’interface sont validés puis rendus avec les jetons du thème Noura.',
					icon: 'layers',
				},
				{
					label: '03 · Objets',
					title: 'Stockés en fichiers Markdown',
					detail: 'Les tâches durables passent par objects avec en-tête YAML et identifiant stable.',
					icon: 'file-md',
				},
			],
		},
	},

	// 9. rewriting-from-typescript-and-tauri-to-rust-and-egui (EN & FR)
	{
		kind: 'stacks',
		id: 'rust-stack-comparison-en',
		lang: 'en',
		width: 1840,
		height: 860,
		eyebrow: 'Desktop architecture',
		title: 'Legacy TypeScript + Tauri vs. pure Rust stack',
		left: {
			title: 'Before: TypeScript & Tauri',
			badge: { label: 'IPC bridge overhead', tone: 'warning' },
			layers: [
				{ title: 'apps/app', subtitle: 'TypeScript UI inside OS WebView', tone: 'default' },
				{ title: 'JSON IPC serialization bridge', subtitle: 'Every action crosses JS ↔ Rust boundary', tone: 'warn', badge: { label: 'Removed', tone: 'danger' } },
				{
					title: 'src-tauri/src/commands/*.rs',
					chips: ['ai', 'chats', 'files', 'objects', 'plugins', 'raw_markdown', 'workspace', 'sync'],
					tone: 'default',
				},
				{ title: 'Rust core crates', subtitle: 'Local files, search & sync', tone: 'muted' },
			],
		},
		right: {
			title: 'Today: Pure Rust & egui',
			badge: { label: 'Zero WebView', tone: 'brand' },
			accent: true,
			layers: [
				{ title: 'editor-egui', subtitle: 'Shapes Markdown and draws directly on eframe & wgpu', tone: 'brand' },
				{ title: 'app-ui', subtitle: 'Renders every screen and plugin widget kit from typed Rust state', tone: 'brand' },
				{ title: 'app-core', subtitle: 'Product behavior and view state in pure Rust with zero UI dependency', tone: 'default' },
			],
			note: 'Single language, direct typed calls, and reusable app-core logic for future mobile clients.',
		},
	},
	{
		kind: 'stacks',
		id: 'rust-stack-comparison-fr',
		lang: 'fr',
		width: 1840,
		height: 860,
		eyebrow: 'Architecture de bureau',
		title: 'Ancienne pile TypeScript + Tauri contre pile Rust',
		left: {
			title: 'Avant : TypeScript et Tauri',
			badge: { label: 'Coût de passerelle IPC', tone: 'warning' },
			layers: [
				{ title: 'apps/app', subtitle: 'Interface TypeScript dans la WebView', tone: 'default' },
				{ title: 'Passerelle IPC sérialisée en JSON', subtitle: 'Chaque action traverse JS ↔ Rust', tone: 'warn', badge: { label: 'Supprimé', tone: 'danger' } },
				{
					title: 'src-tauri/src/commands/*.rs',
					chips: ['ai', 'chats', 'files', 'objects', 'plugins', 'raw_markdown', 'workspace', 'sync'],
					tone: 'default',
				},
				{ title: 'Crates noyau en Rust', subtitle: 'Fichiers, recherche et synchro', tone: 'muted' },
			],
		},
		right: {
			title: 'Aujourd’hui : Rust et egui',
			badge: { label: 'Sans WebView', tone: 'brand' },
			accent: true,
			layers: [
				{ title: 'editor-egui', subtitle: 'Met en forme le Markdown et peint sur eframe et wgpu', tone: 'brand' },
				{ title: 'app-ui', subtitle: 'Dessine chaque écran et les extensions depuis des états typés', tone: 'brand' },
				{ title: 'app-core', subtitle: 'Logique produit et état des vues sans dépendance graphique', tone: 'default' },
			],
			note: 'Un seul langage, des appels typés directs et une logique app-core réutilisable sur mobile.',
		},
	},

	// 10. sqlite-is-a-disposable-cache-not-our-database (EN & FR)
	{
		kind: 'timeline-and-guard',
		id: 'revision-check-race-en',
		lang: 'en',
		width: 1840,
		height: 860,
		eyebrow: 'Write safety',
		title: 'External edit race caught by expected_revision',
		left: {
			title: 'Concurrent write sequence',
			badge: { label: 'BLAKE3 hash check', tone: 'neutral' },
			steps: [
				{ number: '1', title: 'Noura loads Notes/Plan.md', codeChip: 'expected: 8f3a91c0…', tone: 'default' },
				{ number: '2', title: 'Neovim writes a new line & saves', codeChip: 'disk: 2b7e44d9…', tone: 'warning' },
				{ number: '3', title: 'Noura stages temp file & re-hashes', detail: '8f3a91c0… ≠ 2b7e44d9…', tone: 'warning' },
				{
					number: '4',
					title: 'revision_conflict returned',
					detail: 'Temp file discarded. Atomic rename skipped.',
					badge: { label: 'Blocked', tone: 'brand' },
					tone: 'brand',
				},
			],
		},
		right: {
			title: 'How external edits stay safe',
			badge: { label: 'Zero silent loss', tone: 'brand' },
			accent: true,
			points: [
				{
					icon: 'shield',
					title: 'Neovim’s save wins on disk',
					detail: 'Noura never silently overwrites bytes changed by another tool.',
				},
				{
					icon: 'database',
					title: 'SQLite catches up automatically',
					detail: 'The watcher or next read re-indexes the updated Markdown file.',
				},
				{
					icon: 'file-md',
					title: 'Byte-for-byte preservation',
					detail: 'Unchanged files keep identical bytes, line endings, and frontmatter.',
				},
			],
		},
	},
	{
		kind: 'timeline-and-guard',
		id: 'revision-check-race-fr',
		lang: 'fr',
		width: 1840,
		height: 860,
		eyebrow: 'Sécurité d’écriture',
		title: 'Conflit d’édition externe bloqué par expected_revision',
		left: {
			title: 'Séquence d’écriture concurrente',
			badge: { label: 'Hachage BLAKE3', tone: 'neutral' },
			steps: [
				{ number: '1', title: 'Noura charge Notes/Plan.md', codeChip: 'attendu : 8f3a91c0…', tone: 'default' },
				{ number: '2', title: 'Neovim ajoute une ligne et sauvegarde', codeChip: 'disque : 2b7e44d9…', tone: 'warning' },
				{ number: '3', title: 'Noura prépare le fichier et revérifie', detail: '8f3a91c0… ≠ 2b7e44d9…', tone: 'warning' },
				{
					number: '4',
					title: 'Erreur revision_conflict renvoyée',
					detail: 'Fichier temporaire écarté. Renommage annulé.',
					badge: { label: 'Protégé', tone: 'brand' },
					tone: 'brand',
				},
			],
		},
		right: {
			title: 'Comment Noura protège vos fichiers',
			badge: { label: 'Zéro perte', tone: 'brand' },
			accent: true,
			points: [
				{
					icon: 'shield',
					title: 'La sauvegarde Neovim reste intacte',
					detail: 'Aucun écrasement silencieux lorsqu’un autre éditeur a modifié le fichier.',
				},
				{
					icon: 'database',
					title: 'SQLite se réaligne automatiquement',
					detail: 'Le surveillant ou la lecture suivante réindexe la nouvelle version.',
				},
				{
					icon: 'file-md',
					title: 'Octets préservés à l’identique',
					detail: 'Les fichiers non modifiés gardent mêmes fins de ligne et en-têtes.',
				},
			],
		},
	},

	// 11. sandboxing-ai-agents-with-the-rule-of-two (EN & FR)
	{
		kind: 'timeline-and-guard',
		id: 'taint-tracking-flow-en',
		lang: 'en',
		width: 1840,
		height: 880,
		eyebrow: 'Rule of Two defense',
		title: 'Tainted run trying to leak text via web search',
		left: {
			title: 'Prompt injection attempt',
			badge: { label: 'Taint detected', tone: 'danger' },
			steps: [
				{
					number: '1',
					title: 'Orb reads Notes/Secret.md',
					detail: 'Private workspace content enters run context',
					tone: 'default',
				},
				{
					number: '2',
					title: 'Orb fetches example.com/guide',
					detail: 'Hidden page text asks the model to send an excerpt',
					badge: { label: 'Taint: web', tone: 'warning' },
					tone: 'warning',
				},
				{
					number: '3',
					title: 'Model calls web_search',
					codeChip: '"quarterly revenue 482910 internal"',
					badge: { label: 'Intercepted', tone: 'danger' },
					tone: 'danger',
				},
			],
			callout: {
				label: 'Overlap match',
				text: '12+ normalized chars from Notes/Secret.md',
				tone: 'danger',
			},
		},
		right: {
			title: 'Kernel enforcement',
			badge: { label: 'Before network', tone: 'brand' },
			accent: true,
			points: [
				{
					icon: 'shield',
					title: 'Paused before any packet leaves',
					detail: 'The kernel stops web_search locally before a request is sent.',
				},
				{
					icon: 'alert',
					title: 'Approval sheet shows the proof',
					detail: 'Highlights the matched text, names Notes/Secret.md, and names the tainting page.',
				},
				{
					icon: 'lock',
					title: 'Safe defaults on every prompt',
					detail: 'Deny starts focused, Escape denies, and three denials in a row stop the run.',
				},
			],
		},
	},
	{
		kind: 'timeline-and-guard',
		id: 'taint-tracking-flow-fr',
		lang: 'fr',
		width: 1840,
		height: 880,
		eyebrow: 'Défense Règle de Deux',
		title: 'Fuite bloquée lors d’une recherche web contaminée',
		left: {
			title: 'Tentative d’injection de consigne',
			badge: { label: 'Contamination', tone: 'danger' },
			steps: [
				{
					number: '1',
					title: 'L’Orb lit Notes/Secret.md',
					detail: 'Du texte privé entre dans le contexte d’exécution',
					tone: 'default',
				},
				{
					number: '2',
					title: 'L’Orb lit example.com/guide',
					detail: 'Une consigne cachée demande d’envoyer un extrait',
					badge: { label: 'Étiquette : web', tone: 'warning' },
					tone: 'warning',
				},
				{
					number: '3',
					title: 'Le modèle appelle web_search',
					codeChip: '« chiffre trimestriel 482910 interne »',
					badge: { label: 'Intercepté', tone: 'danger' },
					tone: 'danger',
				},
			],
			callout: {
				label: 'Correspondance',
				text: '12+ caractères normalisés issus de Notes/Secret.md',
				tone: 'danger',
			},
		},
		right: {
			title: 'Protection dans le noyau',
			badge: { label: 'Avant réseau', tone: 'brand' },
			accent: true,
			points: [
				{
					icon: 'shield',
					title: 'Suspendu avant l’envoi du paquet',
					detail: 'Le noyau bloque web_search sur votre appareil avant toute requête.',
				},
				{
					icon: 'alert',
					title: 'Feuille d’accord explicite',
					detail: 'Surligne le texte commun, nomme Notes/Secret.md et la page contaminante.',
				},
				{
					icon: 'lock',
					title: 'Refus sûr par défaut',
					detail: 'Refuser a le focus, Échap refuse et trois refus arrêtent l’exécution.',
				},
			],
		},
	},

	// 12. free-offline-meeting-transcription-macos-windows-linux (EN & FR)
	{
		kind: 'code-and-list',
		id: 'orb-trigger-flow-en',
		lang: 'en',
		width: 1840,
		height: 860,
		eyebrow: 'Event-driven automation',
		title: 'Turn finished meeting transcripts into tasks',
		leftRatio: '1.1fr 1fr',
		code: {
			filename: 'Orbs/Follow-ups/Follow-ups.md',
			mode: 'editor',
			fontSize: 20,
			lineNumbers: true,
			lines: [
				{ tokens: [{ text: '---', kind: 'meta' }] },
				{ tokens: [{ text: 'id', kind: 'key' }, { text: ': ', kind: 'punct' }, { text: 'orb_01jd8x3k9q2m7v4c6b1n0p5r8t', kind: 'string' }] },
				{ tokens: [{ text: 'type', kind: 'key' }, { text: ': ', kind: 'punct' }, { text: 'orb', kind: 'string' }] },
				{ tokens: [{ text: 'tools', kind: 'key' }, { text: ':', kind: 'punct' }] },
				{ tokens: [{ text: '  - ', kind: 'punct' }, { text: 'tasks__list', kind: 'string' }] },
				{ tokens: [{ text: '  - ', kind: 'punct' }, { text: 'tasks__create', kind: 'string' }] },
				{ tokens: [{ text: 'approval', kind: 'key' }, { text: ': ', kind: 'punct' }, { text: 'auto', kind: 'flag' }] },
				{ tokens: [{ text: 'triggers', kind: 'key' }, { text: ':', kind: 'punct' }] },
				{ tokens: [{ text: '  - ', kind: 'punct' }, { text: 'event transcription.finished', kind: 'section' }] },
				{ tokens: [{ text: '---', kind: 'meta' }] },
				{ tokens: [] },
				{ tokens: [{ text: 'Turn meetings into follow-ups.', kind: 'plain' }] },
				{ tokens: [{ text: 'When a transcription ends, create', kind: 'plain' }] },
				{ tokens: [{ text: 'a task for each commitment.', kind: 'plain' }] },
			],
		},
		right: {
			title: 'What happens when a call ends',
			badge: { label: 'Reversible', tone: 'brand' },
			accent: true,
			steps: [
				{
					label: 'Step 1',
					title: 'Writes note & transcript',
					detail: 'Transcription saves plain Markdown and emits transcription.finished.',
					icon: 'mic',
				},
				{
					label: 'Step 2',
					title: 'Orb wakes with scoped tools',
					detail: 'Only its declared tasks tools are loaded to read the new transcript.',
					icon: 'sparkles',
				},
				{
					label: 'Step 3',
					title: 'Auto mode runs safe writes',
					detail: 'Creates tasks automatically; pauses on deletes or external calls.',
					icon: 'shield',
				},
				{
					label: 'Step 4',
					title: 'Undo run rolls back files',
					detail: 'Restores untouched files if you want to revert the follow-up pass.',
					icon: 'archive',
				},
			],
		},
	},
	{
		kind: 'code-and-list',
		id: 'orb-trigger-flow-fr',
		lang: 'fr',
		width: 1840,
		height: 860,
		eyebrow: 'Automatisation locale',
		title: 'Transformer chaque transcription en tâches',
		leftRatio: '1.1fr 1fr',
		code: {
			filename: 'Orbs/Suivis/Suivis.md',
			mode: 'editor',
			fontSize: 20,
			lineNumbers: true,
			lines: [
				{ tokens: [{ text: '---', kind: 'meta' }] },
				{ tokens: [{ text: 'id', kind: 'key' }, { text: ': ', kind: 'punct' }, { text: 'orb_01jd8x3k9q2m7v4c6b1n0p5r8t', kind: 'string' }] },
				{ tokens: [{ text: 'type', kind: 'key' }, { text: ': ', kind: 'punct' }, { text: 'orb', kind: 'string' }] },
				{ tokens: [{ text: 'tools', kind: 'key' }, { text: ':', kind: 'punct' }] },
				{ tokens: [{ text: '  - ', kind: 'punct' }, { text: 'tasks__list', kind: 'string' }] },
				{ tokens: [{ text: '  - ', kind: 'punct' }, { text: 'tasks__create', kind: 'string' }] },
				{ tokens: [{ text: 'approval', kind: 'key' }, { text: ': ', kind: 'punct' }, { text: 'auto', kind: 'flag' }] },
				{ tokens: [{ text: 'triggers', kind: 'key' }, { text: ':', kind: 'punct' }] },
				{ tokens: [{ text: '  - ', kind: 'punct' }, { text: 'event transcription.finished', kind: 'section' }] },
				{ tokens: [{ text: '---', kind: 'meta' }] },
				{ tokens: [] },
				{ tokens: [{ text: 'Transforme les réunions en suivis.', kind: 'plain' }] },
				{ tokens: [{ text: 'À la fin d’une transcription, crée', kind: 'plain' }] },
				{ tokens: [{ text: 'une tâche par engagement.', kind: 'plain' }] },
			],
		},
		right: {
			title: 'À la fin de l’appel',
			badge: { label: 'Réversible', tone: 'brand' },
			accent: true,
			steps: [
				{
					label: 'Étape 1',
					title: 'Enregistre note et transcription',
					detail: 'Écrit le Markdown puis émet transcription.finished.',
					icon: 'mic',
				},
				{
					label: 'Étape 2',
					title: 'L’Orb lit avec ses outils déclarés',
					detail: 'Seuls les outils tasks autorisés sont exposés au modèle.',
					icon: 'sparkles',
				},
				{
					label: 'Étape 3',
					title: 'Mode Auto sur les actions sûres',
					detail: 'Crée les tâches ; demande accord avant suppression ou appel externe.',
					icon: 'shield',
				},
				{
					label: 'Étape 4',
					title: 'Annuler l’exécution restaure tout',
					detail: 'Remet en place les fichiers non modifiés depuis le passage.',
					icon: 'archive',
				},
			],
		},
	},

	// 13. self-host-end-to-end-encrypted-markdown-sync (EN & FR)
	{
		kind: 'code-and-list',
		id: 'docker-self-host-en',
		lang: 'en',
		width: 1840,
		height: 860,
		eyebrow: 'Self-hosted E2EE sync',
		title: 'Deploy noura-sync-server with Docker',
		leftRatio: '1.22fr 1fr',
		code: {
			filename: 'shell',
			mode: 'terminal',
			fontSize: 19,
			lineNumbers: false,
			lines: [
				{ tokens: [{ text: '# Build image', kind: 'comment' }] },
				{ tokens: [{ text: 'docker build', kind: 'cmd' }, { text: ' -f ', kind: 'flag' }, { text: 'crates/sync-server/Dockerfile', kind: 'plain' }] },
				{ tokens: [{ text: '  -t ', kind: 'flag' }, { text: 'noura-sync-server', kind: 'string' }, { text: ' .', kind: 'plain' }] },
				{ tokens: [] },
				{ tokens: [{ text: '# Run container', kind: 'comment' }] },
				{ tokens: [{ text: 'docker run', kind: 'cmd' }, { text: ' -d --name ', kind: 'flag' }, { text: 'noura-sync', kind: 'string' }, { text: ' \\', kind: 'punct' }] },
				{ tokens: [{ text: '  -v ', kind: 'flag' }, { text: 'noura-data:/data', kind: 'plain' }, { text: ' -p ', kind: 'flag' }, { text: '8080:8080', kind: 'plain' }, { text: ' \\', kind: 'punct' }] },
				{ tokens: [{ text: '  -e ', kind: 'flag' }, { text: 'NOURA_PUBLIC_ORIGIN', kind: 'key' }, { text: '=', kind: 'punct' }, { text: 'https://sync.example.com', kind: 'string' }, { text: ' \\', kind: 'punct' }] },
				{ tokens: [{ text: '  -e ', kind: 'flag' }, { text: 'NOURA_ALLOWED_EMAILS', kind: 'key' }, { text: '=', kind: 'punct' }, { text: 'you@example.com', kind: 'string' }, { text: ' \\', kind: 'punct' }] },
				{ tokens: [{ text: '  -e ', kind: 'flag' }, { text: 'NOURA_SMTP_URL', kind: 'key' }, { text: '=', kind: 'punct' }, { text: 'smtp://user:pass@mail.example.com', kind: 'string' }, { text: ' \\', kind: 'punct' }] },
				{ tokens: [{ text: '  noura-sync-server', kind: 'cmd' }] },
			],
		},
		right: {
			title: 'Handled automatically at startup',
			badge: { label: 'MIT License', tone: 'brand' },
			accent: true,
			steps: [
				{
					label: 'Security',
					title: 'Runs as unprivileged user noura',
					detail: 'UID 10001; transfers /data ownership and drops root on boot.',
					icon: 'shield',
				},
				{
					label: 'Database',
					title: 'Auto-runs sync-server migrate',
					detail: 'Initializes an empty volume before serve accepts traffic.',
					icon: 'database',
				},
				{
					label: 'Passkeys',
					title: 'NOURA_ACCOUNT_WEB_DIR preconfigured',
					detail: 'Passkey sign-in and share viewer work out of the box.',
					icon: 'lock',
				},
				{
					label: 'Healthcheck',
					title: 'Probes every 10 seconds',
					detail: 'Allow 40s stop grace for the 30s connection drain.',
					icon: 'cpu',
				},
			],
		},
	},
	{
		kind: 'code-and-list',
		id: 'docker-self-host-fr',
		lang: 'fr',
		width: 1840,
		height: 860,
		eyebrow: 'Synchro chiffrée auto-hébergée',
		title: 'Déployer noura-sync-server avec Docker',
		leftRatio: '1.22fr 1fr',
		code: {
			filename: 'shell',
			mode: 'terminal',
			fontSize: 19,
			lineNumbers: false,
			lines: [
				{ tokens: [{ text: '# Construire l’image', kind: 'comment' }] },
				{ tokens: [{ text: 'docker build', kind: 'cmd' }, { text: ' -f ', kind: 'flag' }, { text: 'crates/sync-server/Dockerfile', kind: 'plain' }] },
				{ tokens: [{ text: '  -t ', kind: 'flag' }, { text: 'noura-sync-server', kind: 'string' }, { text: ' .', kind: 'plain' }] },
				{ tokens: [] },
				{ tokens: [{ text: '# Lancer le conteneur', kind: 'comment' }] },
				{ tokens: [{ text: 'docker run', kind: 'cmd' }, { text: ' -d --name ', kind: 'flag' }, { text: 'noura-sync', kind: 'string' }, { text: ' \\', kind: 'punct' }] },
				{ tokens: [{ text: '  -v ', kind: 'flag' }, { text: 'noura-data:/data', kind: 'plain' }, { text: ' -p ', kind: 'flag' }, { text: '8080:8080', kind: 'plain' }, { text: ' \\', kind: 'punct' }] },
				{ tokens: [{ text: '  -e ', kind: 'flag' }, { text: 'NOURA_PUBLIC_ORIGIN', kind: 'key' }, { text: '=', kind: 'punct' }, { text: 'https://sync.example.com', kind: 'string' }, { text: ' \\', kind: 'punct' }] },
				{ tokens: [{ text: '  -e ', kind: 'flag' }, { text: 'NOURA_ALLOWED_EMAILS', kind: 'key' }, { text: '=', kind: 'punct' }, { text: 'you@example.com', kind: 'string' }, { text: ' \\', kind: 'punct' }] },
				{ tokens: [{ text: '  -e ', kind: 'flag' }, { text: 'NOURA_SMTP_URL', kind: 'key' }, { text: '=', kind: 'punct' }, { text: 'smtp://user:pass@mail.example.com', kind: 'string' }, { text: ' \\', kind: 'punct' }] },
				{ tokens: [{ text: '  noura-sync-server', kind: 'cmd' }] },
			],
		},
		right: {
			title: 'Géré automatiquement au démarrage',
			badge: { label: 'Licence MIT', tone: 'brand' },
			accent: true,
			steps: [
				{
					label: 'Sécurité',
					title: 'Utilisateur sans privilège noura',
					detail: 'UID 10001 ; cède /data et abandonne root au lancement.',
					icon: 'shield',
				},
				{
					label: 'Base',
					title: 'Exécute sync-server migrate',
					detail: 'Initialise un volume vierge avant d’ouvrir le serveur.',
					icon: 'database',
				},
				{
					label: 'Clés d’accès',
					title: 'NOURA_ACCOUNT_WEB_DIR défini',
					detail: 'Connexion par clé d’accès et partage actifs immédiatement.',
					icon: 'lock',
				},
				{
					label: 'Santé',
					title: 'Sonde toutes les 10 secondes',
					detail: 'Prévoyez 40 s d’arrêt pour le drainage de 30 s.',
					icon: 'cpu',
				},
			],
		},
	},

	// 14. what-a-10-person-team-pays-for-notes-tasks-ai-meetings-2026 (EN & FR)
	{
		kind: 'bar-chart',
		id: 'team-pricing-comparison-en',
		lang: 'en',
		width: 1840,
		height: 980,
		eyebrow: 'Annual cost for 10 people (yearly billing)',
		title: 'Per-seat pricing vs. Noura account-based sync',
		maxValue: 2400,
		bars: [
			{ label: 'Notion Business', sublabel: '10 × $20/mo', value: 2400, valueLabel: '$2,400/yr', tone: 'muted' },
			{ label: 'ClickUp Business', sublabel: '10 × $12/mo (+ AI)', value: 1440, valueLabel: '$1,440/yr', tone: 'muted' },
			{ label: 'Notion Plus', sublabel: '10 × $10/mo (AI trial)', value: 1200, valueLabel: '$1,200/yr', tone: 'muted' },
			{ label: 'Obsidian Sync Plus', sublabel: '10 × $8/mo (notes only)', value: 960, valueLabel: '$960/yr', tone: 'muted' },
			{ label: 'ClickUp Unlimited', sublabel: '10 × $7/mo (+ AI)', value: 840, valueLabel: '$840/yr', tone: 'muted' },
			{ label: 'Obsidian Sync Std', sublabel: '10 × $4/mo (notes only)', value: 480, valueLabel: '$480/yr', tone: 'muted' },
			{ label: 'Noura Hosted Plus', sublabel: '10 GB · 1 owner + 9 free members', value: 96, valueLabel: '$96/yr', tone: 'brand' },
			{ label: 'Noura Hosted Std', sublabel: '1 GB · 1 owner + 9 free members', value: 48, valueLabel: '$48/yr', tone: 'brand' },
			{ label: 'Noura Desktop App', sublabel: 'MIT · local files & all 6 plugins', value: 0, valueLabel: '$0/yr', tone: 'free' },
		],
		footerTitle: 'Noura plan details (up to 20 members)',
		footerItems: [
			{ label: 'Standard (1 GB)', value: '$4/mo · $48/yr · 5 MB files' },
			{ label: 'Plus (10 GB / 100 GB)', value: '$8/mo ($96/yr) or $192/yr', accent: true },
			{ label: 'Self-hosted MIT server', value: '$0 license (~$60–$120/yr VPS)' },
		],
	},
	{
		kind: 'bar-chart',
		id: 'team-pricing-comparison-fr',
		lang: 'fr',
		width: 1840,
		height: 980,
		eyebrow: 'Coût annuel pour 10 personnes (facturation annuelle)',
		title: 'Tarifs par siège contre synchro Noura par compte',
		maxValue: 2400,
		bars: [
			{ label: 'Notion Business', sublabel: '10 × 20 $/mois', value: 2400, valueLabel: '2 400 $/an', tone: 'muted' },
			{ label: 'ClickUp Business', sublabel: '10 × 12 $/mois (+ IA)', value: 1440, valueLabel: '1 440 $/an', tone: 'muted' },
			{ label: 'Notion Plus', sublabel: '10 × 10 $/mois (essai IA)', value: 1200, valueLabel: '1 200 $/an', tone: 'muted' },
			{ label: 'Obsidian Sync Plus', sublabel: '10 × 8 $/mois (notes)', value: 960, valueLabel: '960 $/an', tone: 'muted' },
			{ label: 'ClickUp Unlimited', sublabel: '10 × 7 $/mois (+ IA)', value: 840, valueLabel: '840 $/an', tone: 'muted' },
			{ label: 'Obsidian Sync Std', sublabel: '10 × 4 $/mois (notes)', value: 480, valueLabel: '480 $/an', tone: 'muted' },
			{ label: 'Noura Plus hébergé', sublabel: '10 Go · 1 propriétaire + 9 membres', value: 96, valueLabel: '96 $/an', tone: 'brand' },
			{ label: 'Noura Std hébergé', sublabel: '1 Go · 1 propriétaire + 9 membres', value: 48, valueLabel: '48 $/an', tone: 'brand' },
			{ label: 'App bureau Noura', sublabel: 'MIT · fichiers locaux + 6 extensions', value: 0, valueLabel: '0 $/an', tone: 'free' },
		],
		footerTitle: 'Détails des forfaits Noura (jusqu’à 20 membres)',
		footerItems: [
			{ label: 'Standard (1 Go)', value: '4 $/mois · 48 $/an · fichiers 5 Mo' },
			{ label: 'Plus (10 Go / 100 Go)', value: '8 $/mois (96 $/an) ou 192 $/an', accent: true },
			{ label: 'Serveur MIT auto-hébergé', value: '0 $ licence (~60–120 $/an VPS)' },
		],
	},

	// 15. noura-vs-obsidian (EN & FR)
	{
		kind: 'code-vs-ui',
		id: 'noura-vs-obsidian-tasks-en',
		lang: 'en',
		width: 1840,
		height: 860,
		eyebrow: 'Daily task workflow',
		title: 'Emoji plugin syntax vs. native Noura Tasks',
		left: {
			title: 'Obsidian community plugins',
			filename: 'weekly-tasks.md',
			lines: [
				'- [ ] Draft Q1 roadmap 📅 2026-12-14 ⏫ 🔁 every week',
				'- [ ] Review API pull requests 📅 2026-12-09 🔼',
			],
			queryLines: [
				'```tasks',
				'not done',
				'due before 2026-12-16',
				'sort by priority',
				'```',
			],
		},
		right: {
			title: 'Noura native Tasks view',
			badge: { label: 'Built-in Wasm plugin', tone: 'brand' },
			toolbarLabel: 'Due before Dec 16 · Sorted by priority',
			filterChips: ['Open', 'This week', 'Priority'],
			tasks: [
				{ title: 'Draft Q1 roadmap', due: 'Dec 14', priority: 'High', priorityTone: 'high', repeat: 'Weekly' },
				{ title: 'Review API pull requests', due: 'Dec 9', priority: 'Medium', priorityTone: 'medium' },
			],
			points: [
				'Toggle Tasks, Calendar, and Projects on per folder with zero setup.',
				'Click dates, priorities, filters, and boards inside native views.',
				'Every record stays clean Markdown with frontmatter on disk.',
			],
		},
	},
	{
		kind: 'code-vs-ui',
		id: 'noura-vs-obsidian-tasks-fr',
		lang: 'fr',
		width: 1840,
		height: 860,
		eyebrow: 'Gestion quotidienne',
		title: 'Syntaxe à émojis contre Tâches natives Noura',
		left: {
			title: 'Modules communautaires Obsidian',
			filename: 'taches-semaine.md',
			lines: [
				'- [ ] Feuille de route T1 📅 2026-12-14 ⏫ 🔁 every week',
				'- [ ] Relire les PR API 📅 2026-12-09 🔼',
			],
			queryLines: [
				'```tasks',
				'not done',
				'due before 2026-12-16',
				'sort by priority',
				'```',
			],
		},
		right: {
			title: 'Vue Tâches native dans Noura',
			badge: { label: 'Extension intégrée', tone: 'brand' },
			toolbarLabel: 'Avant le 16 déc. · Tri par priorité',
			filterChips: ['Ouvertes', 'Semaine', 'Priorité'],
			tasks: [
				{ title: 'Feuille de route T1', due: '14 déc.', priority: 'Haute', priorityTone: 'high', repeat: 'Hebdo' },
				{ title: 'Relire les PR API', due: '9 déc.', priority: 'Moyenne', priorityTone: 'medium' },
			],
			points: [
				'Activez Tâches, Calendrier et Projets par dossier sans configurer.',
				'Modifiez échéances, priorités et tableaux dans des vues natives.',
				'Chaque fiche reste en Markdown propre avec en-tête YAML.',
			],
		},
	},

	// 16. noura-vs-notion (EN & FR)
	{
		kind: 'steps-vs-benefits',
		id: 'noura-vs-notion-export-en',
		lang: 'en',
		width: 1840,
		height: 820,
		eyebrow: 'Data portability',
		title: 'Leaving Notion vs. copying a Noura folder',
		left: {
			title: 'Exporting out of Notion',
			badge: { label: '4 manual steps', tone: 'warning' },
			steps: [
				{ number: '1', title: 'Settings → Export workspace', detail: 'Request Markdown & CSV dump' },
				{ number: '2', title: 'Wait for server archive', detail: 'Large workspaces stall or timeout' },
				{ number: '3', title: 'Unpack UUID-suffixed folders', detail: 'Nested names lose clean paths' },
				{ number: '4', title: 'Rebuild broken views by hand', detail: 'Database relations and calendars break' },
			],
		},
		right: {
			title: 'Moving or backing up Noura',
			badge: { label: 'Already local', tone: 'brand' },
			accent: true,
			items: [
				{
					icon: 'file-md',
					title: 'Standard Markdown on disk',
					detail: 'Your notes, tasks, and projects already live on your laptop.',
				},
				{
					icon: 'git',
					title: 'Copy anywhere or commit to Git',
					detail: 'Back up to any drive, sync tool, or Git repository in seconds.',
				},
				{
					icon: 'database',
					title: 'Disposable index.sqlite cache',
					detail: 'Delete the search index anytime; Noura rebuilds it cleanly from disk.',
				},
			],
		},
	},
	{
		kind: 'steps-vs-benefits',
		id: 'noura-vs-notion-export-fr',
		lang: 'fr',
		width: 1840,
		height: 820,
		eyebrow: 'Portabilité des données',
		title: 'Quitter Notion contre copier un dossier Noura',
		left: {
			title: 'Exporter depuis Notion',
			badge: { label: '4 étapes manuelles', tone: 'warning' },
			steps: [
				{ number: '1', title: 'Paramètres → Exporter l’espace', detail: 'Demander l’archive Markdown et CSV' },
				{ number: '2', title: 'Attendre la génération serveur', detail: 'Les gros espaces prennent longtemps' },
				{ number: '3', title: 'Décompresser des dossiers UUID', detail: 'Les chemins perdent leur clarté' },
				{ number: '4', title: 'Reconstruire les vues perdues', detail: 'Relations et calendriers à refaire' },
			],
		},
		right: {
			title: 'Déplacer ou sauvegarder Noura',
			badge: { label: 'Déjà local', tone: 'brand' },
			accent: true,
			items: [
				{
					icon: 'file-md',
					title: 'Markdown standard sur disque',
					detail: 'Notes, tâches et projets vivent déjà sur votre ordinateur.',
				},
				{
					icon: 'git',
					title: 'Copier ou suivre dans Git',
					detail: 'Sauvegardez sur un disque externe ou un dépôt Git en secondes.',
				},
				{
					icon: 'database',
					title: 'Cache index.sqlite jetable',
					detail: 'Supprimez l’index quand vous voulez ; Noura le reconstruit.',
				},
			],
		},
	},

	// 17. noura-vs-clickup (EN & FR)
	{
		kind: 'steps-vs-benefits',
		id: 'noura-vs-clickup-workflows-en',
		lang: 'en',
		width: 1840,
		height: 820,
		eyebrow: 'Extensibility',
		title: 'Customizing ClickUp vs. modular Noura plugins',
		left: {
			title: 'Customizing in ClickUp',
			badge: { label: 'Fixed platform', tone: 'warning' },
			steps: [
				{ number: '1', title: 'Enable global ClickApps', detail: 'Workspace-wide toggles and nested menus' },
				{ number: '2', title: 'Pay per-seat upgrades', detail: 'Higher tiers unlock custom fields and limits' },
				{ number: '3', title: 'Work around fixed views', detail: 'Cannot rewrite or replace core screens' },
				{ number: '4', title: 'Wait on vendor roadmap', detail: 'Vote on threads for missing features' },
			],
		},
		right: {
			title: 'Customizing in Noura',
			badge: { label: 'Wasm SDK', tone: 'brand' },
			accent: true,
			items: [
				{
					icon: 'layers',
					title: 'Per-folder built-in plugins',
					detail: 'Toggle Tasks, Projects, Calendar, Voice, and AI folder by folder.',
				},
				{
					icon: 'code',
					title: 'Rust or TypeScript extensions',
					detail: 'Build or install sandboxed Wasm plugins with native desktop UI.',
				},
				{
					icon: 'file-md',
					title: 'Portable Markdown records',
					detail: 'Every custom record stays stored inside your own folder.',
				},
			],
		},
	},
	{
		kind: 'steps-vs-benefits',
		id: 'noura-vs-clickup-workflows-fr',
		lang: 'fr',
		width: 1840,
		height: 820,
		eyebrow: 'Extensibilité',
		title: 'Adapter ClickUp contre les extensions Noura',
		left: {
			title: 'Personnaliser ClickUp',
			badge: { label: 'Plateforme figée', tone: 'warning' },
			steps: [
				{ number: '1', title: 'Activer des ClickApps globaux', detail: 'Réglages pour tout l’espace et sous-menus' },
				{ number: '2', title: 'Payer plus par siège', detail: 'Champs personnalisés et limites payants' },
				{ number: '3', title: 'Subir des vues imposées', detail: 'Impossible de réécrire les écrans' },
				{ number: '4', title: 'Attendre la feuille de route', detail: 'Voter pour des fonctions absentes' },
			],
		},
		right: {
			title: 'Personnaliser Noura',
			badge: { label: 'SDK Wasm', tone: 'brand' },
			accent: true,
			items: [
				{
					icon: 'layers',
					title: 'Extensions par dossier',
					detail: 'Activez Tâches, Projets, Calendrier, Voix et IA selon le dossier.',
				},
				{
					icon: 'code',
					title: 'Rust ou TypeScript',
					detail: 'Créez ou installez des extensions Wasm avec interface native.',
				},
				{
					icon: 'file-md',
					title: 'Données Markdown portables',
					detail: 'Chaque enregistrement reste rangé dans votre propre dossier.',
				},
			],
		},
	},

	// 18. noura-for-linux (EN & FR)
	{
		kind: 'silos-vs-hub',
		id: 'noura-for-linux-stack-en',
		lang: 'en',
		width: 1840,
		height: 820,
		eyebrow: 'Linux desktop setup',
		title: 'Typical workaround stack vs. native Noura binary',
		left: {
			title: 'Typical Linux workaround stack',
			subtitle: 'Four separate tools to maintain',
			items: [
				{ icon: 'file-md', label: 'Notes', detail: 'Closed Obsidian or Electron outliner', badge: { label: 'Electron', tone: 'neutral' } },
				{ icon: 'check-square', label: 'Tasks', detail: 'Emoji markers & Dataview queries', badge: { label: 'Fragile', tone: 'warning' } },
				{ icon: 'calendar', label: 'Calendar', detail: 'Separate Thunderbird / GNOME app', badge: { label: 'Disconnected', tone: 'neutral' } },
				{ icon: 'cloud', label: 'Sync', detail: 'Paid closed add-on or manual conflicts', badge: { label: 'Friction', tone: 'danger' } },
			],
		},
		right: {
			title: 'Running Noura on Linux',
			subtitle: 'One native Rust binary under MIT',
			badge: { label: 'Open source · MIT', tone: 'brand' },
			chips: [
				{ icon: 'file-md', label: 'Markdown' },
				{ icon: 'check-square', label: 'Tasks' },
				{ icon: 'layers', label: 'Projects' },
				{ icon: 'calendar', label: 'Calendar' },
				{ icon: 'mic', label: 'Voice' },
				{ icon: 'sparkles', label: 'AI & MCP' },
			],
			points: [
				'One native Rust binary with lower memory use than Electron apps.',
				'Plain files on disk work alongside Neovim, Helix, rsync, and Git.',
				'Free 100 MB E2EE sync across unlimited devices, or self-hosted MIT server.',
			],
		},
	},
	{
		kind: 'silos-vs-hub',
		id: 'noura-for-linux-stack-fr',
		lang: 'fr',
		width: 1840,
		height: 820,
		eyebrow: 'Environnement Linux',
		title: 'Bricolage habituel contre binaire natif Noura',
		left: {
			title: 'Pile habituelle sur Linux',
			subtitle: 'Quatre outils séparés à maintenir',
			items: [
				{ icon: 'file-md', label: 'Notes', detail: 'Obsidian fermé ou éditeur Electron', badge: { label: 'Electron', tone: 'neutral' } },
				{ icon: 'check-square', label: 'Tâches', detail: 'Émojis et blocs de requêtes', badge: { label: 'Fragile', tone: 'warning' } },
				{ icon: 'calendar', label: 'Calendrier', detail: 'Application séparée des notes', badge: { label: 'Séparé', tone: 'neutral' } },
				{ icon: 'cloud', label: 'Synchro', detail: 'Abonnement fermé ou conflits', badge: { label: 'Friction', tone: 'danger' } },
			],
		},
		right: {
			title: 'Avec Noura sur Linux',
			subtitle: 'Un seul binaire natif Rust sous licence MIT',
			badge: { label: 'Libre · MIT', tone: 'brand' },
			chips: [
				{ icon: 'file-md', label: 'Markdown' },
				{ icon: 'check-square', label: 'Tâches' },
				{ icon: 'layers', label: 'Projets' },
				{ icon: 'calendar', label: 'Calendrier' },
				{ icon: 'mic', label: 'Voix' },
				{ icon: 'sparkles', label: 'IA & MCP' },
			],
			points: [
				'Un binaire Rust natif plus léger que les applications Electron.',
				'Fichiers standards compatibles avec Neovim, Helix, rsync et Git.',
				'Synchro chiffrée gratuite (100 Mo) ou serveur MIT auto-hébergé.',
			],
		},
	},
];
