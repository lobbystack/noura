import type { BlogPost } from '$lib/blog-posts';
import type { Locale } from '$lib/i18n';

export const post: Record<Locale, BlogPost> = {
	en: {
		slug: 'sqlite-is-a-disposable-cache-not-our-database',
		title: 'Treating SQLite as a disposable cache for Markdown files',
		metaTitle: 'SQLite as a disposable cache for Markdown files | Noura',
		description:
			'Ordinary files on disk hold all durable state in Noura. See how atomic writes, BLAKE3 revision checks, and backup-API rebuilds keep index.sqlite disposable.',
		category: 'Architecture',
		publishedAt: '2026-12-19',
		updatedAt: '2026-12-19',
		publishedLabel: 'December 19, 2026',
		readingTime: '6 min read',
		author: 'Noura Team',
		lead: 'Noura stores every note, task, project, calendar item, transcript, and AI chat as an ordinary file inside one folder on your disk. A local SQLite file called index.sqlite sits beside the app to power search and queries, and Noura treats it as disposable cache state. Delete every index.sqlite file on disk and Noura rebuilds the exact same workspace state from your Markdown folder.',
		heroVisual: {
			src: '/screens/files.webp',
			alt: 'Noura desktop app showing a folder of plain Markdown files next to an open note',
			caption:
				'Files on disk hold every byte of canonical workspace state. Search and query views run from index.sqlite, which rebuilds from those files whenever needed.',
			width: 2400,
			height: 1560,
		},
		sections: [
			{
				id: 'files-win-when-indexes-disagree',
				heading: 'Files on disk stay the only source of truth',
				paragraphs: [
					'Local apps run into trouble when a SQLite database quietly becomes a second copy of the truth. A Git branch switch, an external editor save, or a crash leaves a row pointing at text that no longer matches the file on disk. Once users have to guess whether the database or the folder is right, they lose trust in both.',
					'Noura enforces a strict rule across crates/local-core: workspace files win whenever a file and a derived index disagree. SQLite never syncs between devices, never stores durable data on its own, and never replaces reading canonical bytes from disk.',
					'Plugins follow the same boundary. Tasks, Projects, Calendar, Dictation, Meeting Transcription, and AI write durable state as Markdown and ordinary files inside the workspace folder instead of keeping private database tables.',
				],
				table: {
					headers: [
						'Property',
						'Canonical files on disk',
						'Derived index.sqlite cache',
					],
					rows: [
						[
							'Role',
							'Authoritative durable state for notes, tasks, projects, calendar, transcripts, and AI chats',
							'Local full-text search index and query projection built from workspace files',
						],
						[
							'Synced across devices',
							'Yes, when encrypted sync is turned on for the workspace',
							'Never. Each device builds its own local index from disk',
						],
						[
							'If deleted',
							'Removes user data (deletes go to OS trash or .noura/trash/ fallback)',
							'Rebuilds the same workspace state on the next scan or launch',
						],
						[
							'Write order',
							'Written and fsynced to disk first, before caches or events move',
							'Updated only after the canonical file commit succeeds',
						],
						[
							'Concurrent processes',
							'Guarded by workspace write locks and BLAKE3 revision checks',
							'Replaced via SQLite backup API inside one write transaction',
						],
						[
							'External editor changes',
							'Adopted on disk and reconciled by path and stable object ID',
							'Refreshed from disk when watcher reports or reads detect a change',
						],
					],
				},
			},
			{
				id: 'durability-before-index-updates',
				heading: 'Writing bytes durably before SQLite updates',
				paragraphs: [
					'Every mutation in crates/local-core follows one commit sequence inside engine/durable.rs. Noura opens a sibling temporary file through atomic_write_file, writes the new bytes, syncs the temporary file to storage, and renames it over the destination path. On Unix, sync_parent then calls sync_all on the parent folder so the directory entry reaches disk before the call returns. Because Rust does not expose directory fsync on Windows, Windows relies on the file commit step.',
					'SQLite updates, cache invalidations, and UI events happen strictly after the canonical file write finishes. If a disk error aborts the write, SQLite stays untouched and the caller receives a real error. If the file succeeds and the SQLite update fails afterward, the file remains intact and Noura returns repair-pending so the next reconciliation pass rebuilds the missing row.',
					'Operations that touch two files at once, such as chat writes, stage both target byte sequences and their expected base revisions under .noura/chat-mutations/ before replacing either file. On startup, reconciliation replays pending intents only when files still match the staged base or target revision, leaving divergent external edits untouched.',
					'Deleting a managed note, task, or project moves it to the operating system trash: Trash through NSFileManager on macOS, Recycle Bin on Windows, or freedesktop.org trash on Linux. When a system lacks a trash or a volume rejects the move, Noura moves the file into a timestamped folder under .noura/trash/ instead of unlinking user data.',
				],
			},
			{
				id: 'atomic-rebuilds-with-backup-api',
				heading: 'Rebuilding index.sqlite safely alongside live readers',
				paragraphs: [
					'Rebuilding a derived SQLite database looks straightforward until two processes hold it open at the same time, such as the desktop app and noura mcp. Our earlier rebuild path wrote a fresh database file and renamed it over index.sqlite. Another process with the old file open kept its write-ahead log (WAL) and shared memory beside the new inode. SQLite then replayed old WAL pages over the new file, resurrecting rows the rebuild had dropped.',
					'The current rebuild path in crates/local-core/src/index.rs avoids file replacement altogether. Noura scans the workspace and populates a staging database at index.sqlite.next. Once scanning finishes, Noura opens index.sqlite and copies pages from index.sqlite.next into index.sqlite through SQLite’s backup API (rusqlite::backup::Backup) inside one write transaction.',
					'To SQLite, that copy behaves like an ordinary write to the live file. Concurrent processes see the entire previous index until commit and the entire rebuilt index right after commit, with no mismatched WAL or torn reads. If the process stops before the copy commits, index.sqlite.next stays on disk to mark the rebuild unfinished, and the next open runs the rebuild again.',
					'Full-text search sits in an object_fts virtual table using SQLite FTS5 with unicode61 diacritic folding. User search strings pass through escaping before hitting MATCH so punctuation, quotes, or stray keywords never trigger raw SQLite syntax errors.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Noura Tasks view listing Markdown-backed tasks queried from the disposable local index',
					caption:
						'Filtered task lists query index.sqlite for speed, while every task remains an ordinary Markdown file on disk.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'byte-preservation-and-revision-checks',
				heading: 'Preserving unchanged notes and external edits',
				paragraphs: [
					'Treating the folder as primary means Noura has to share it politely with VS Code, Neovim, Git, and command-line scripts. Opening, displaying, and closing an unchanged Markdown note leaves the file byte-for-byte identical, keeping line endings, frontmatter spacing, and any byte-order mark intact.',
					'Stable object IDs live inside the file rather than being derived from the file path. Moving or renaming a note across folders in Noura or with git mv preserves its identity instead of creating a new item and stranding old references.',
					'Writes, moves, and deletes accept an expected_revision argument containing the file’s streaming BLAKE3 hash from when it was read. Right before committing a temporary file, atomic_write_checked_with hashes the destination file on disk again. If an external editor saved new bytes in the meantime, Noura aborts the rename and returns a revision_conflict error carrying currentRevision.',
				],
				example: {
					beforeTitle: 'External edit race checked with expected_revision',
					beforeCode: [
						'1. Noura loads Notes/Plan.md',
						'   expected_revision: 8f3a91c0... (BLAKE3 hash on load)',
						'',
						'2. Neovim writes a new line to Notes/Plan.md and saves',
						'   disk revision becomes: 2b7e44d9...',
						'',
						'3. Noura stages temp bytes and re-hashes Notes/Plan.md',
						'   expected: 8f3a91c0...',
						'   actual:   2b7e44d9...',
						'',
						'4. Result: revision_conflict (currentRevision: 2b7e44d9...)',
						'   Temp file discarded; rename skipped.',
					].join('\n'),
					afterTitle: 'How Noura protects external edits',
					afterPoints: [
						'The save from Neovim stays intact on disk with zero silent overwrite.',
						'SQLite stays aligned with disk after the watcher or next read re-indexes the changed file.',
						'Unchanged files keep identical bytes, line endings, and frontmatter through open and close.',
					],
				},
			},
			{
				id: 'tradeoffs-and-recovery',
				heading: 'What this architecture costs and how edge cases behave',
				paragraphs: [
					'Keeping files canonical carries real costs. Rebuilding a large folder into index.sqlite.next takes more work than querying an internal database that never leaves SQLite, and directory fsync calls add disk latency on Unix filesystems. On saves, re-hashing the destination before renaming trades extra I/O for catching last-millisecond edits from other tools.',
					'Edge cases on real user folders also need explicit rules instead of silent guesses. Cloud-synced placeholder files such as iCloud dataless files cannot be read or hashed without blocking on a download, so Noura keeps their row and marks them as not downloaded. If two files end up carrying the same stable ID, Noura omits both from the object index rather than picking one arbitrarily.',
					'When a folder cannot be read or Linux hits an inotify watch limit, Noura logs the diagnostic and continues scanning readable paths on a periodic rescan. And whenever a local index looks out of date, deleting index.sqlite resets the cache without putting any note, task, or chat at risk.',
				],
			},
		],
		takeaways: [
			'Ordinary Markdown and workspace files hold all canonical durable state; index.sqlite is strictly a local, disposable, never-synced cache.',
			'Every write commits to a sibling temporary file, fsyncs before rename, and updates SQLite only after canonical bytes reach disk.',
			'Rebuilds populate index.sqlite.next and copy pages via SQLite’s backup API in one transaction so concurrent readers like noura mcp never see mismatched WAL state.',
		],
		relatedLinks: [
			{ label: 'Explore Files and notes', href: '/product/files/' },
			{ label: 'Explore Search', href: '/product/search/' },
			{ label: 'Read about privacy', href: '/solutions/privacy/' },
		],
		faqs: [
			{
				question: 'What happens if I delete index.sqlite manually?',
				answer:
					'Noura rebuilds index.sqlite from the ordinary files in your workspace folder the next time it opens or scans. Your notes, tasks, projects, calendar items, transcripts, and AI chats live in the folder itself and remain unaffected.',
			},
			{
				question: 'Does Noura sync index.sqlite across my devices?',
				answer:
					'No. Only workspace files and allowed metadata folders sync when encrypted sync is enabled. Each device builds and maintains its own local index.sqlite cache from disk.',
			},
			{
				question: 'What happens when I edit a file in VS Code or Neovim while Noura is open?',
				answer:
					'Noura checks a streaming BLAKE3 hash (expected_revision) right before renaming a staged write over an existing file. If another tool changed the file after Noura loaded it, Noura aborts the overwrite and returns revision_conflict with currentRevision so the external edit wins.',
			},
			{
				question: 'Why does Noura use SQLite’s backup API instead of renaming index.sqlite.next?',
				answer:
					'Renaming a new file over index.sqlite leaves concurrent processes such as noura mcp attached to the old file’s WAL and shared memory, which causes SQLite to replay old pages onto the new file. Copying pages inside one transaction via the backup API gives live readers an atomic switch.',
			},
		],
	},
	fr: {
		slug: 'sqlite-is-a-disposable-cache-not-our-database',
		title: 'Traiter SQLite comme un cache jetable pour vos fichiers Markdown',
		metaTitle: 'SQLite comme cache jetable pour vos fichiers | Noura',
		description:
			'Les fichiers sur disque portent tout l’état durable de Noura. Écritures atomiques, hachages BLAKE3 et API de sauvegarde gardent index.sqlite jetable.',
		category: 'Architecture',
		publishedAt: '2026-12-19',
		updatedAt: '2026-12-19',
		publishedLabel: '19 décembre 2026',
		readingTime: '6 min de lecture',
		author: 'L’équipe Noura',
		lead: 'Noura stocke chaque note, tâche, projet, entrée de calendrier, transcription et conversation IA sous forme de fichier ordinaire dans un seul dossier sur votre disque. Un fichier SQLite local nommé index.sqlite accélère la recherche et les requêtes, mais reste un cache jetable. Supprimez tous les fichiers index.sqlite du disque : Noura reconstruit exactement le même espace à partir de votre dossier Markdown.',
		heroVisual: {
			src: '/screens/files.webp',
			alt: 'Application de bureau Noura affichant un dossier de fichiers Markdown à côté d’une note ouverte',
			caption:
				'Les fichiers sur disque contiennent l’intégralité de l’état durable. La recherche et les vues s’appuient sur index.sqlite, qui se reconstruit depuis ces fichiers au besoin.',
			width: 2400,
			height: 1560,
		},
		sections: [
			{
				id: 'files-win-when-indexes-disagree',
				heading: 'Les fichiers sur disque restent la seule source de vérité',
				paragraphs: [
					'Les applications locales deviennent fragiles quand une base SQLite se transforme en deuxième copie de la vérité. Un changement de branche Git, une sauvegarde dans un éditeur externe ou un plantage laisse une ligne pointer vers un texte qui ne correspond plus au disque. Dès qu’il faut deviner qui a raison entre la base et le dossier, la confiance disparaît.',
					'Noura impose une règle stricte dans crates/local-core : les fichiers l’emportent toujours lorsqu’un fichier et l’index dérivé divergent. SQLite ne se synchronise jamais entre appareils, ne conserve aucune donnée durable exclusive et ne remplace jamais la lecture des octets canoniques sur disque.',
					'Les extensions respectent la même frontière. Tâches, Projets, Calendrier, Dictée, Transcription de réunions et IA écrivent leur état durable en Markdown et en fichiers ordinaires dans le dossier de l’espace, sans tables privées cachées.',
				],
				table: {
					headers: [
						'Propriété',
						'Fichiers canoniques sur disque',
						'Cache dérivé index.sqlite',
					],
					rows: [
						[
							'Rôle',
							'État durable de référence pour notes, tâches, projets, calendrier, transcriptions et chats IA',
							'Index de recherche plein texte et projection locale construits depuis les fichiers',
						],
						[
							'Synchronisé entre appareils',
							'Oui, lorsque la synchronisation chiffrée est activée pour l’espace',
							'Jamais. Chaque appareil bâtit son propre index local depuis le disque',
						],
						[
							'En cas de suppression',
							'Supprime la donnée utilisateur (vers la corbeille système ou .noura/trash/)',
							'Reconstruit le même état d’espace au prochain balayage ou démarrage',
						],
						[
							'Ordre d’écriture',
							'Écrit et synchronisé sur disque en premier, avant caches et événements',
							'Mis à jour uniquement après la validation durable du fichier',
						],
						[
							'Processus concurrents',
							'Protégés par verrous d’écriture et vérifications de révision BLAKE3',
							'Remplacé via l’API de sauvegarde SQLite dans une seule transaction',
						],
						[
							'Éditions externes',
							'Prises en compte sur disque et rapprochées par chemin et identifiant stable',
							'Actualisé depuis le disque dès qu’un changement est détecté',
						],
					],
				},
			},
			{
				id: 'durability-before-index-updates',
				heading: 'Écrire durablement sur disque avant de prévenir SQLite',
				paragraphs: [
					'Chaque écriture dans crates/local-core suit la même séquence dans engine/durable.rs. Noura ouvre un fichier temporaire voisin via atomic_write_file, écrit les octets, appelle fsync sur le fichier temporaire puis le renomme vers le chemin cible. Sous Unix, sync_parent exécute ensuite sync_all sur le dossier parent pour ancrer l’entrée de répertoire avant le retour de l’appel. Comme la bibliothèque standard Rust n’expose pas le fsync de dossier sous Windows, Windows s’appuie sur la validation du fichier.',
					'La mise à jour SQLite, l’invalidation des caches et les événements d’interface attendent la fin de l’écriture canonique. Si une erreur disque interrompt l’opération, SQLite reste inchangé et l’appelant reçoit une vraie erreur. Si le fichier réussit mais que SQLite échoue ensuite, le fichier reste valide et Noura renvoie repair-pending afin que le prochain passage de réconciliation reconstruise l’index.',
					'Les opérations sur deux fichiers à la fois, notamment pour les chats, préparent les deux contenus et leurs révisions de base attendues dans .noura/chat-mutations/ avant de remplacer le moindre fichier. Au démarrage, la réconciliation ne rejoue les intentions en attente que si les fichiers correspondent encore à la révision de base ou cible, sans écraser une modification externe divergente.',
					'Supprimer une note, une tâche ou un projet envoie le fichier vers la corbeille du système : corbeille macOS via NSFileManager, Corbeille Windows ou corbeille freedesktop.org sous Linux. Si le système n’a pas de corbeille ou si le volume refuse le déplacement, Noura place le fichier dans un sous-dossier horodaté de .noura/trash/ au lieu de le détruire.',
				],
			},
			{
				id: 'atomic-rebuilds-with-backup-api',
				heading: 'Reconstruire index.sqlite sans gêner les lecteurs actifs',
				paragraphs: [
					'Reconstruire une base SQLite dérivée semble banal jusqu’au moment où deux processus la gardent ouverte ensemble, par exemple l’application de bureau et noura mcp. Notre ancienne méthode créait un nouveau fichier puis le renommait par-dessus index.sqlite. L’autre processus conservait le journal WAL et la mémoire partagée de l’ancien inode, si bien que SQLite réappliquait d’anciennes pages sur le nouveau fichier et faisait ressurgir des lignes supprimées.',
					'La reconstruction actuelle dans crates/local-core/src/index.rs évite tout remplacement de fichier. Noura parcourt l’espace et remplit une base temporaire index.sqlite.next. Une fois l’indexation terminée, Noura ouvre index.sqlite et y copie les pages de index.sqlite.next via l’API de sauvegarde de SQLite (rusqlite::backup::Backup) dans une seule transaction d’écriture.',
					'Pour SQLite, cette copie se comporte comme une écriture normale sur la base active. Les processus concurrents lisent l’ancien index complet jusqu’à la validation, puis le nouvel index complet aussitôt après, sans WAL désynchronisé ni lecture incohérente. Si un arrêt survient avant la validation, index.sqlite.next reste sur disque pour signaler une reconstruction inachevée et le démarrage suivant la relance.',
					'La recherche plein texte repose sur une table virtuelle object_fts sous SQLite FTS5 avec normalisation unicode61 des accents. Les requêtes de l’utilisateur sont échappées avant MATCH afin que la ponctuation, les guillemets ou des mots-clés isolés ne déclenchent jamais d’erreur de syntaxe SQLite.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Vue Tâches de Noura listant des tâches Markdown interrogées via l’index local jetable',
					caption:
						'Les vues filtrées interrogent index.sqlite pour répondre vite, mais chaque tâche reste un fichier Markdown ordinaire sur disque.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'byte-preservation-and-revision-checks',
				heading: 'Préserver les notes intactes et les éditions externes',
				paragraphs: [
					'Quand le dossier fait autorité, l’application doit cohabiter proprement avec VS Code, Neovim, Git et les scripts en ligne de commande. Ouvrir, afficher et fermer une note Markdown inchangée la laisse strictement identique octet par octet, fins de ligne, espacement d’en-tête et marqueur UTF-8 compris.',
					'Les identifiants stables résident dans le fichier plutôt que dans son chemin. Déplacer ou renommer une note entre dossiers dans Noura ou avec git mv conserve son identité au lieu de créer un nouvel objet et de casser les liens.',
					'Les écritures, déplacements et suppressions acceptent un paramètre expected_revision contenant le hachage BLAKE3 calculé lors de la lecture. Immédiatement avant de valider un fichier temporaire, atomic_write_checked_with recalcule le hachage du fichier cible sur disque. Si un éditeur externe l’a modifié entre-temps, Noura annule le renommage et renvoie une erreur revision_conflict accompagnée de currentRevision.',
				],
				example: {
					beforeTitle: 'Conflit d’édition externe vérifié par expected_revision',
					beforeCode: [
						'1. Noura charge Notes/Plan.md',
						'   expected_revision : 8f3a91c0... (hachage BLAKE3 à la lecture)',
						'',
						'2. Neovim ajoute une ligne à Notes/Plan.md et sauvegarde',
						'   révision sur disque : 2b7e44d9...',
						'',
						'3. Noura prépare le fichier temporaire et recalcule le hachage',
						'   attendu : 8f3a91c0...',
						'   actuel  : 2b7e44d9...',
						'',
						'4. Résultat : revision_conflict (currentRevision : 2b7e44d9...)',
						'   Fichier temporaire écarté ; renommage annulé.',
					].join('\n'),
					afterTitle: 'Comment Noura protège les éditions externes',
					afterPoints: [
						'La sauvegarde faite dans Neovim reste intacte sur disque sans écrasement silencieux.',
						'SQLite se réaligne dès que le surveillant de fichiers ou la lecture suivante réindexe le fichier.',
						'Les fichiers non modifiés conservent exactement les mêmes octets, fins de ligne et en-têtes.',
					],
				},
			},
			{
				id: 'tradeoffs-and-recovery',
				heading: 'Coût de cette architecture et gestion des cas limites',
				paragraphs: [
					'Garder les fichiers comme vérité première a un prix réel. Reconstruire un grand dossier dans index.sqlite.next demande plus de travail qu’interroger une base interne fermée, et les appels fsync sur les dossiers ajoutent de la latence sous Unix. Recalculer le hachage avant le renommage ajoute aussi des lectures disque pour repérer une édition externe de dernière seconde.',
					'Les dossiers réels exigent des règles claires plutôt que des suppositions. Les fichiers en attente de téléchargement, comme les fichiers iCloud sans contenu local, ne peuvent pas être lus ni hachés sans bloquer l’application : Noura conserve leur ligne et les signale comme non téléchargés. Si deux fichiers partagent le même identifiant stable, Noura écarte les deux de l’index au lieu de trancher au hasard.',
					'Si un dossier est illisible ou si Linux atteint la limite inotify, Noura consigne le diagnostic et poursuit le balayage périodique sur les chemins accessibles. Et si un index local paraît incohérent, supprimer index.sqlite remet le cache à zéro sans mettre en danger vos notes, tâches ou conversations.',
				],
			},
		],
		takeaways: [
			'Les fichiers Markdown ordinaires détiennent tout l’état durable ; index.sqlite reste un cache local jetable jamais synchronisé.',
			'Chaque écriture passe par un fichier temporaire voisin, un fsync avant renommage, et SQLite ne se met à jour qu’après la validation sur disque.',
			'Les reconstructions remplissent index.sqlite.next puis copient les pages via l’API de sauvegarde SQLite dans une seule transaction pour protéger noura mcp des journaux WAL périmés.',
		],
		relatedLinks: [
			{ label: 'Découvrir Fichiers et notes', href: '/fr/product/files/' },
			{ label: 'Découvrir la Recherche', href: '/fr/product/search/' },
			{ label: 'Confidentialité et contrôle', href: '/fr/solutions/privacy/' },
		],
		faqs: [
			{
				question: 'Que se passe-t-il si je supprime index.sqlite manuellement ?',
				answer:
					'Noura reconstruit index.sqlite à partir des fichiers ordinaires du dossier dès l’ouverture ou le balayage suivant. Vos notes, tâches, projets, entrées de calendrier, transcriptions et discussions IA restent intacts dans le dossier.',
			},
			{
				question: 'Noura synchronise-t-il index.sqlite entre mes appareils ?',
				answer:
					'Non. Seuls les fichiers de l’espace et les dossiers de métadonnées prévus se synchronisent lorsque la synchronisation chiffrée est active. Chaque appareil maintient son propre index.sqlite local.',
			},
			{
				question: 'Que se passe-t-il si je modifie un fichier dans VS Code ou Neovim pendant que Noura est ouvert ?',
				answer:
					'Noura vérifie un hachage BLAKE3 en flux (expected_revision) immédiatement avant de renommer son écriture temporaire. Si un autre outil a modifié le fichier depuis son chargement, Noura annule le remplacement et renvoie revision_conflict avec currentRevision pour préserver la version externe.',
			},
			{
				question: 'Pourquoi utiliser l’API de sauvegarde SQLite au lieu de renommer index.sqlite.next ?',
				answer:
					'Renommer un nouveau fichier par-dessus index.sqlite laisse les processus actifs comme noura mcp reliés au journal WAL et à la mémoire partagée de l’ancien fichier, ce qui réapplique d’anciennes pages sur le nouveau. Copier les pages dans une seule transaction via l’API de sauvegarde offre un basculement atomique.',
			},
		],
	},
};
