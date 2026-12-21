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
			src: '/blog/sqlite-is-a-disposable-cache-not-our-database.webp',
			alt: 'Canonical workspace Markdown files notes.md and projects.md beside a dashed index.sqlite rebuildable cache card',
			caption:
				'Files on disk hold every byte of canonical workspace state. Search and query views run from index.sqlite, which rebuilds from those files whenever needed.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'files-win-when-indexes-disagree',
				heading: 'Files on disk stay the only source of truth',
				paragraphs: [
					'Local apps run into trouble when a SQLite database becomes a second copy of the truth. A Git branch switch, an external editor save, or a crash leaves a row pointing at text that no longer matches the file on disk. Once users have to guess whether the database or the folder is right, they lose trust in both.',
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
					'Because the folder comes first, Noura has to share it cleanly with VS Code, Neovim, Git, and command-line scripts. Opening, displaying, and closing an unchanged Markdown note leaves the file byte-for-byte identical, keeping line endings, frontmatter spacing, and any byte-order mark intact.',
					'Stable object IDs live inside the file rather than being derived from the file path. Moving or renaming a note across folders in Noura or with git mv preserves its identity instead of creating a new item and stranding old references.',
					'Writes, moves, and deletes accept an expected_revision argument containing the file’s streaming BLAKE3 hash from when it was read. Right before committing a temporary file, atomic_write_checked_with hashes the destination file on disk again. If an external editor saved new bytes in the meantime, Noura aborts the rename and returns a revision_conflict error carrying currentRevision.',
				],
				diagram: {
					src: '/blog/diagrams/revision-check-race-en.webp',
					alt: 'Four-step sequence diagram showing how expected_revision BLAKE3 hash checks catch a concurrent Neovim edit and return revision_conflict without overwriting the file',
					caption: 'Before renaming staged bytes into place, Noura re-hashes the file on disk. If another editor changed it, Noura aborts the save and returns revision_conflict.',
					width: 1840,
					height: 860,
				},
			},
			{
				id: 'tradeoffs-and-recovery',
				heading: 'What this architecture costs and how edge cases behave',
				paragraphs: [
					'Rebuilding a large folder into index.sqlite.next takes more work than querying an internal database that never leaves SQLite, and directory fsync calls add disk latency on Unix filesystems. On saves, re-hashing the destination before renaming trades extra I/O for catching last-millisecond edits from other tools.',
					'Real folders also hit filesystem edge cases that need explicit rules. Cloud-synced placeholder files such as iCloud dataless files cannot be read or hashed without blocking on a download, so Noura keeps their row and marks them as not downloaded. If two files end up carrying the same stable ID, Noura omits both from the object index rather than picking one arbitrarily.',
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
			src: '/blog/sqlite-is-a-disposable-cache-not-our-database.webp',
			alt: 'Fichiers canoniques notes.md et projects.md dans workspace/ à côté d’un cache index.sqlite reconstructible en pointillés',
			caption:
				'Les fichiers sur disque contiennent l’intégralité de l’état durable. La recherche et les vues s’appuient sur index.sqlite, qui se reconstruit depuis ces fichiers au besoin.',
			width: 1200,
			height: 630,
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
				diagram: {
					src: '/blog/diagrams/revision-check-race-fr.webp',
					alt: 'Séquence en quatre étapes montrant comment expected_revision et le hachage BLAKE3 bloquent un écrasement lors d’une édition concurrente dans Neovim',
					caption: 'Avant de renommer le fichier temporaire, Noura recalcule le hachage sur disque. Si un autre éditeur a écrit entre-temps, la sauvegarde est annulée avec revision_conflict.',
					width: 1840,
					height: 860,
				},
			},
			{
				id: 'tradeoffs-and-recovery',
				heading: 'Coût de cette architecture et gestion des cas limites',
				paragraphs: [
					'Reconstruire un grand dossier dans index.sqlite.next demande plus de travail qu’interroger une base interne fermée, et les appels fsync sur les dossiers ajoutent de la latence sous Unix. Recalculer le hachage avant le renommage ajoute aussi des lectures disque pour repérer une édition externe de dernière seconde.',
					'Les dossiers réels posent aussi des cas particuliers. Les fichiers en attente de téléchargement, comme les fichiers iCloud sans contenu local, ne peuvent pas être lus ni hachés sans bloquer l’application : Noura conserve leur ligne et les signale comme non téléchargés. Si deux fichiers partagent le même identifiant stable, Noura écarte les deux de l’index au lieu de trancher au hasard.',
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
	es: {
		slug: 'sqlite-is-a-disposable-cache-not-our-database',
		title: 'Por qué tratamos a SQLite como una caché desechable para archivos Markdown',
		metaTitle: 'SQLite como caché desechable para archivos Markdown | Noura',
		description:
			'Los archivos comunes en disco guardan todo el estado duradero en Noura. Escrituras atómicas, hashes BLAKE3 y la API de respaldo mantienen desechable a index.sqlite.',
		category: 'Arquitectura',
		publishedAt: '2026-12-19',
		updatedAt: '2026-12-19',
		publishedLabel: '19 de diciembre de 2026',
		readingTime: '6 min de lectura',
		author: 'Equipo de Noura',
		lead: 'Noura guarda cada nota, tarea, proyecto, evento de calendario, transcripción y conversación de IA como un archivo común dentro de una carpeta en tu disco. Un archivo SQLite local llamado index.sqlite acompaña a la aplicación para acelerar búsquedas y consultas, pero Noura lo trata como caché desechable. Borra todos los archivos index.sqlite del disco y Noura reconstruye exactamente el mismo estado del espacio de trabajo desde tu carpeta Markdown.',
		heroVisual: {
			src: '/blog/sqlite-is-a-disposable-cache-not-our-database.webp',
			alt: 'Archivos Markdown canónicos notes.md y projects.md junto a una tarjeta punteada de caché reconstruible index.sqlite',
			caption:
				'Los archivos en disco guardan cada byte del estado canónico del espacio. La búsqueda y las consultas corren sobre index.sqlite, que se reconstruye desde esos archivos cuando hace falta.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'files-win-when-indexes-disagree',
				heading: 'Los archivos en disco son la única fuente de verdad',
				paragraphs: [
					'Las aplicaciones locales se vuelven frágiles cuando una base de datos SQLite pasa a ser una segunda fuente de verdad. Un cambio de rama en Git, un guardado desde otro editor o un cierre inesperado deja una fila apuntando a texto que ya no coincide con el archivo en disco. En cuanto el usuario tiene que adivinar si confiar en la base o en la carpeta, pierde la confianza en ambas.',
					'Noura aplica una regla estricta en crates/local-core: los archivos del espacio ganan siempre que un archivo y el índice derivado discrepan. SQLite nunca se sincroniza entre dispositivos, nunca guarda datos duraderos por su cuenta y nunca sustituye la lectura de los bytes canónicos en disco.',
					'Los plugins siguen el mismo límite. Tareas, Proyectos, Calendario, Dictado, Transcripción de reuniones e IA escriben su estado duradero como Markdown y archivos comunes dentro de la carpeta del espacio en lugar de mantener tablas privadas en una base de datos.',
				],
				table: {
					headers: [
						'Propiedad',
						'Archivos canónicos en disco',
						'Caché derivada index.sqlite',
					],
					rows: [
						[
							'Función',
							'Estado duradero autorizado para notas, tareas, proyectos, calendario, transcripciones y chats de IA',
							'Índice local de búsqueda de texto completo y proyección de consultas construida desde los archivos',
						],
						[
							'Sincronizado entre dispositivos',
							'Sí, cuando la sincronización cifrada está activada en el espacio de trabajo',
							'Nunca. Cada dispositivo construye su propio índice local desde disco',
						],
						[
							'Si se elimina',
							'Elimina datos del usuario (los borrados van a la papelera del sistema o a .noura/trash/)',
							'Reconstruye el mismo estado del espacio en el siguiente escaneo o inicio',
						],
						[
							'Orden de escritura',
							'Se escribe y se fuerza a disco con fsync primero, antes de mover cachés o eventos',
							'Se actualiza solo después de que la escritura canónica del archivo tenga éxito',
						],
						[
							'Procesos concurrentes',
							'Protegidos con bloqueos de escritura del espacio y comprobaciones de revisión BLAKE3',
							'Se reemplaza mediante la API de respaldo de SQLite dentro de una sola transacción de escritura',
						],
						[
							'Cambios de editores externos',
							'Se adoptan en disco y se reconcilian por ruta e ID estable de objeto',
							'Se refresca desde disco cuando el observador o una lectura detectan un cambio',
						],
					],
				},
			},
			{
				id: 'durability-before-index-updates',
				heading: 'Escribir bytes de forma duradera antes de tocar SQLite',
				paragraphs: [
					'Cada escritura en crates/local-core sigue una sola secuencia en engine/durable.rs. Noura abre un archivo temporal hermano mediante atomic_write_file, escribe los bytes nuevos, sincroniza ese archivo temporal en disco y lo renombra sobre la ruta de destino. En Unix, sync_parent llama después a sync_all en la carpeta padre para que la entrada de directorio llegue al disco antes de devolver el control. Como Rust no expone fsync de directorios en Windows, Windows se apoya en el paso de confirmación del archivo.',
					'Las actualizaciones de SQLite, la invalidación de cachés y los eventos de interfaz ocurren estrictamente después de terminar la escritura del archivo canónico. Si un error de disco interrumpe la escritura, SQLite queda intacto y el llamador recibe un error real. Si el archivo se guarda bien pero SQLite falla después, el archivo sigue intacto y Noura devuelve repair-pending para que la siguiente pasada de reconciliación reconstruya la fila faltante.',
					'Las operaciones que tocan dos archivos a la vez, como las escrituras del chat, preparan ambas secuencias de bytes y sus revisiones base esperadas en .noura/chat-mutations/ antes de reemplazar ningún archivo. Al iniciar, la reconciliación repite las intenciones pendientes solo si los archivos todavía coinciden con la revisión base o objetivo, dejando intactas las ediciones externas divergentes.',
					'Al borrar una nota, tarea o proyecto gestionado, Noura lo mueve a la papelera del sistema: Trash mediante NSFileManager en macOS, la Papelera de reciclaje en Windows o la papelera freedesktop.org en Linux. Cuando un sistema no tiene papelera o el volumen rechaza el movimiento, Noura mueve el archivo a una subcarpeta con fecha y hora dentro de .noura/trash/ en lugar de desvincular los datos del usuario.',
				],
			},
			{
				id: 'atomic-rebuilds-with-backup-api',
				heading: 'Reconstruir index.sqlite de forma segura junto a lectores activos',
				paragraphs: [
					'Reconstruir una base SQLite derivada parece sencillo hasta que dos procesos la mantienen abierta al mismo tiempo, como la aplicación de escritorio y noura mcp. Nuestro método anterior escribía un archivo de base nuevo y lo renombraba encima de index.sqlite. El otro proceso que tenía abierto el archivo anterior conservaba su registro WAL y su memoria compartida junto al inodo nuevo. Luego SQLite volvía a aplicar páginas viejas del WAL sobre el archivo nuevo, resucitando filas que la reconstrucción había descartado.',
					'La ruta de reconstrucción actual en crates/local-core/src/index.rs evita reemplazar archivos. Noura recorre el espacio de trabajo y llena una base temporal en index.sqlite.next. Al terminar el escaneo, abre index.sqlite y copia las páginas desde index.sqlite.next hacia index.sqlite usando la API de respaldo de SQLite (rusqlite::backup::Backup) dentro de una única transacción de escritura.',
					'Para SQLite, esa copia se comporta como una escritura normal sobre el archivo activo. Los procesos concurrentes ven el índice anterior completo hasta el commit y el índice reconstruido completo justo después, sin WAL desfasado ni lecturas partidas. Si el proceso se detiene antes del commit, index.sqlite.next queda en disco para señalar que la reconstrucción quedó inconclusa y la siguiente apertura la vuelve a correr.',
					'La búsqueda de texto completo vive en una tabla virtual object_fts con SQLite FTS5 y normalización de acentos unicode61. Las búsquedas del usuario pasan por un escape antes de llegar a MATCH para que la puntuación, las comillas o palabras reservadas nunca disparen errores de sintaxis en SQLite.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Vista Tareas de Noura listando tareas en Markdown consultadas desde el índice local desechable',
					caption:
						'Las listas filtradas de tareas consultan index.sqlite para responder rápido, mientras cada tarea sigue siendo un archivo Markdown común en disco.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'byte-preservation-and-revision-checks',
				heading: 'Conservar notas sin cambios y respetar ediciones externas',
				paragraphs: [
					'Como la carpeta va primero, Noura debe convivir sin fricciones con VS Code, Neovim, Git y scripts de línea de comandos. Abrir, mostrar y cerrar una nota Markdown que no cambiaste deja el archivo idéntico byte por byte, conservando saltos de línea, espacios del frontmatter y cualquier marca BOM.',
					'Los IDs estables de objeto viven dentro del archivo en lugar de derivarse de su ruta. Mover o renombrar una nota entre carpetas en Noura o con git mv conserva su identidad en vez de crear un elemento nuevo y romper referencias antiguas.',
					'Las escrituras, movimientos y borrados aceptan un argumento expected_revision con el hash BLAKE3 en flujo calculado cuando se leyó el archivo. Justo antes de confirmar un archivo temporal, atomic_write_checked_with vuelve a calcular el hash del destino en disco. Si un editor externo guardó bytes nuevos mientras tanto, Noura cancela el renombrado y devuelve un error revision_conflict con currentRevision.',
				],
				diagram: {
					src: '/blog/diagrams/revision-check-race-es.webp',
					alt: 'Diagrama de secuencia en cuatro pasos que muestra cómo las comprobaciones BLAKE3 de expected_revision detectan una edición simultánea en Neovim y devuelven revision_conflict sin sobrescribir el archivo',
					caption:
						'Antes de renombrar los bytes preparados en su sitio, Noura recalcula el hash del archivo en disco. Si otro editor lo cambió, cancela el guardado y devuelve revision_conflict.',
					width: 1840,
					height: 860,
				},
			},
			{
				id: 'tradeoffs-and-recovery',
				heading: 'Qué cuesta esta arquitectura y cómo maneja los casos límite',
				paragraphs: [
					'Reconstruir una carpeta grande dentro de index.sqlite.next exige más trabajo que consultar una base interna cerrada, y las llamadas fsync en directorios añaden latencia en sistemas de archivos Unix. Al guardar, recalcular el hash del destino antes de renombrar cambia un poco más de E/S por detectar ediciones de último milisegundo de otras herramientas.',
					'Las carpetas reales también presentan casos límite que requieren reglas explícitas. Los archivos marcador de posición sincronizados en la nube, como los archivos sin descarga local de iCloud, no pueden leerse ni hashearse sin bloquear esperando una descarga, así que Noura conserva su fila y los marca como no descargados. Si dos archivos acaban teniendo el mismo ID estable, Noura omite ambos del índice de objetos en lugar de elegir uno al azar.',
					'Cuando una carpeta no puede leerse o Linux alcanza su límite de observadores inotify, Noura registra el diagnóstico y sigue escaneando las rutas legibles en un reescaneo periódico. Y cuando un índice local parece desactualizado, borrar index.sqlite reinicia la caché sin poner en riesgo ninguna nota, tarea o conversación.',
				],
			},
		],
		takeaways: [
			'Los archivos Markdown y comunes del espacio guardan todo el estado duradero canónico; index.sqlite es estrictamente una caché local, desechable y nunca sincronizada.',
			'Cada escritura pasa por un archivo temporal hermano, ejecuta fsync antes del renombrado y actualiza SQLite solo cuando los bytes canónicos ya están en disco.',
			'Las reconstrucciones llenan index.sqlite.next y copian páginas mediante la API de respaldo de SQLite en una sola transacción para que lectores concurrentes como noura mcp nunca vean un WAL inconsistente.',
		],
		relatedLinks: [
			{ label: 'Explorar Archivos y notas', href: '/es/product/files/' },
			{ label: 'Explorar Búsqueda', href: '/es/product/search/' },
			{ label: 'Leer sobre privacidad', href: '/es/solutions/privacy/' },
		],
		faqs: [
			{
				question: '¿Qué pasa si borro index.sqlite de forma manual?',
				answer:
					'Noura reconstruye index.sqlite a partir de los archivos comunes de tu carpeta la próxima vez que abre o escanea el espacio. Tus notas, tareas, proyectos, eventos de calendario, transcripciones y chats de IA viven en la carpeta y quedan intactos.',
			},
			{
				question: '¿Noura sincroniza index.sqlite entre mis dispositivos?',
				answer:
					'No. Cuando activas la sincronización cifrada, solo se sincronizan los archivos del espacio y las carpetas de metadatos permitidas. Cada dispositivo construye y mantiene su propia caché local index.sqlite desde disco.',
			},
			{
				question: '¿Qué ocurre si edito un archivo en VS Code o Neovim mientras Noura está abierto?',
				answer:
					'Noura verifica un hash BLAKE3 en flujo (expected_revision) justo antes de renombrar una escritura preparada sobre un archivo existente. Si otra herramienta modificó el archivo después de que Noura lo cargara, Noura cancela la sobrescritura y devuelve revision_conflict con currentRevision para que gane la edición externa.',
			},
			{
				question: '¿Por qué Noura usa la API de respaldo de SQLite en lugar de renombrar index.sqlite.next?',
				answer:
					'Renombrar un archivo nuevo sobre index.sqlite deja a procesos concurrentes como noura mcp conectados al WAL y a la memoria compartida del archivo anterior, lo que hace que SQLite vuelva a aplicar páginas viejas sobre el archivo nuevo. Copiar páginas dentro de una transacción con la API de respaldo ofrece un cambio atómico a los lectores activos.',
			},
		],
	},
};
