import type { BlogPost } from '$lib/blog-posts';
import type { Locale } from '$lib/i18n';

export const post: Record<Locale, BlogPost> = {
	en: {
		slug: 'self-host-end-to-end-encrypted-markdown-sync',
		title: 'Self-hosting end-to-end encrypted Markdown sync on a $5 VPS',
		metaTitle: 'Self-host encrypted Markdown sync on a $5 VPS | Noura',
		description:
			'Run Noura’s MIT Rust sync server on a $5 VPS with SQLite, or scale to PostgreSQL and S3. Keys stay on your devices, with online backups and health checks.',
		category: 'Self-Hosting',
		publishedAt: '2026-12-19',
		updatedAt: '2026-12-19',
		publishedLabel: 'December 19, 2026',
		readingTime: '6 min read',
		author: 'Noura Team',
		lead: 'End-to-end encrypted sync works on small hardware because the server never parses your files, builds search indexes, or runs AI models. Noura’s official sync-server binary is MIT open source, written in Rust, and stores ciphertext and routing metadata only. A single $5 VPS running SQLite handles solo setups and small teams, and the same binary moves to PostgreSQL and S3-compatible object storage when you need multiple nodes.',
		heroVisual: {
			src: '/blog/self-host-end-to-end-encrypted-markdown-sync.webp',
			alt: 'Local Markdown files encrypted on device and relayed over E2EE to a self-hosted MIT sync-server using SQLite or Postgres',
			caption:
				'Your Markdown folder stays readable on disk, while sync-server relays encrypted updates between devices that hold the keys.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'what-the-server-stores',
				heading: 'What sync-server stores and never sees',
				paragraphs: [
					'Before bytes leave your computer, the desktop app wraps keys with X-Wing (ML-KEM-768 combined with X25519) HPKE and encrypts workspace content and attachments with XChaCha20-Poly1305. Your devices keep the decryption keys in the operating system credential store. The server never decrypts a note, task, calendar entry, transcript, or attachment.',
					'On disk, sync-server stores encrypted content, encrypted blob segments, and the routing metadata required to deliver updates: sizes, workspace membership, and device cards. Even someone with root access on your VPS or a copy of the database cannot read your files.',
					'Three defaults keep a private instance locked down from the first boot:',
				],
				bullets: [
					'HTTPS is mandatory on every non-loopback address through NOURA_PUBLIC_ORIGIN so devices never transmit sign-in traffic over plain HTTP.',
					'Sign-up uses NOURA_ALLOWED_EMAILS as a strict allowlist. An empty value admits nobody; a lone asterisk opens sign-up to anyone, while an asterisk mixed into a list counts for nothing.',
					'Sign-in links require mail delivery via NOURA_SMTP_URL or NOURA_RESEND_API_KEY alongside NOURA_MAIL_FROM, and each process defaults to 1,024 concurrent connections under NOURA_MAX_CONNECTIONS.',
				],
			},
			{
				id: 'sqlite-or-postgres',
				heading: 'Single-node SQLite or multi-node PostgreSQL and S3',
				paragraphs: [
					'Run sync-server with no database URL and it stores everything in SQLite inside NOURA_DATA_DIR alongside a local blobs directory. That fits a $5 VPS or homelab box with no extra database daemon to patch.',
					'When you need horizontal instances or separate object storage, point NOURA_DATABASE_URL at PostgreSQL and set NOURA_S3_BUCKET for any S3-compatible bucket such as Cloudflare R2 or OVH Object Storage. Existing local segments move with sync-server blobs migrate-to-s3, which checks every segment hash before removing the local copy.',
				],
				table: {
					headers: [
						'Aspect',
						'Single-node SQLite',
						'Multi-node PostgreSQL and S3',
					],
					rows: [
						[
							'Database setup',
							'Embedded SQLite file inside NOURA_DATA_DIR; no separate database process',
							'External PostgreSQL via NOURA_DATABASE_URL with sslmode=require for hosted databases',
						],
						[
							'Blob storage',
							'Local blobs directory under NOURA_DATA_DIR',
							'S3-compatible bucket via NOURA_S3_BUCKET, NOURA_S3_ENDPOINT, and AWS credentials',
						],
						[
							'Server secret',
							'Generated automatically as server-secret on first migrate',
							'Generated once with openssl rand -hex 32 and passed via NOURA_SERVER_SECRET or file',
						],
						[
							'Scaling model',
							'One server instance per data directory; suited for solo users and small teams',
							'Multiple serve instances sharing one PostgreSQL database and one S3 bucket',
						],
						[
							'Backup method',
							'Online copy with sync-server backup, writing matching .secret file beside it',
							'pg_dump or pg_basebackup plus separate backup of NOURA_SERVER_SECRET and bucket',
						],
						[
							'Privacy and failover',
							'Local disk only; no replication timestamps to configure',
							'Keep track_commit_timestamp off, avoid WAL archiving, use synchronous replication',
						],
					],
				},
			},
			{
				id: 'deploy-with-docker',
				heading: 'Deploying with Docker, Dokploy, or a static musl binary',
				paragraphs: [
					'The Docker image builds both the static Rust binary and the WebAssembly account-web module used for passkeys and the encrypted share viewer. Start it with a persistent volume mounted at /data and place a TLS reverse proxy in front.',
					'If you deploy with Dokploy, the repository ships .dokploy/docker-compose.sync-v2.yml with no hardcoded secrets or hostnames. It leaves port 8080 unexposed so Traefik connects over the internal network, sets NOURA_TRUSTED_PROXY_HEADER to x-real-ip for per-IP sign-in limits, raises ulimits nofile to 4096 above the 1,024 connection cap, and waits 40 seconds on shutdown. Set your environment variables in Dokploy and enable HTTPS on your domain.',
					'If you prefer bare metal, compile sync-server directly with cargo build -p sync-server --release or use the x86_64-unknown-linux-musl static binary CI builds, paired with scripts/build-account-web.sh and NOURA_ACCOUNT_WEB_DIR. Unlike the container entrypoint, bare-metal runs require calling sync-server migrate before sync-server serve.',
				],
				diagram: {
					src: '/blog/diagrams/docker-self-host-en.webp',
					alt: 'Docker build and run commands for noura-sync-server alongside the four automatic startup steps: unprivileged UID 10001 user, migrations, account-web, and healthchecks',
					caption: 'The container image drops root privileges after setting volume ownership, runs database migrations before serve, and exposes a built-in healthcheck every 10 seconds.',
					width: 1840,
					height: 860,
				},
			},
			{
				id: 'server-secret-and-backups',
				heading: 'The 32-byte server secret, backups, and safe restores',
				paragraphs: [
					'Account IDs derive from a 32-byte server secret. Losing that secret strands every account, forcing everyone to turn their local folders back on as new workspaces under new accounts. Always back up the database, the secret (server-secret on SQLite or NOURA_SERVER_SECRET on PostgreSQL), and the blob store together. Every server command checks a digest inside the database and refuses to start with a missing or mismatched secret.',
					'On SQLite, run sync-server backup --to /backups/noura-2026-12-19.sqlite3 --data /var/lib/noura while serve keeps running. The command writes a stamped database copy (so serve cannot boot the backup file by mistake) and places the matching secret beside it with a .secret suffix.',
					'To restore a SQLite backup, stop serve and run sync-server restore --from /backups/noura-2026-12-19.sqlite3 --data /var/lib/noura. If you restore PostgreSQL with pg_dump, promote an asynchronous standby, or copy a SQLite file back manually, stop serve and run sync-server mark-restored before starting again. Both commands advance the restore generation so clients detect missing commits instead of writing blindly on stale state. Any blob object absent from the restored database moves under the quarantine prefix and waits 7 days before deletion, giving returning references time to recover it.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Noura desktop Calendar plugin view linked to local Markdown files',
					caption:
						'Local files remain canonical on every member’s computer. After a restore that drops commits, devices compare state and push lost content again.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'health-checks-and-logs',
				heading: 'Health checks, minimal logs, and daily upkeep',
				paragraphs: [
					'Run sync-server healthcheck or point an HTTP probe at GET /v2/ready. That endpoint takes no session and no rate limit, and it performs a real write through the store (throttled to at most one write every 2 seconds). If the disk fills up or the writer stalls, readiness fails right away. By contrast, GET /v2/limits answers from memory and only shows the process is alive.',
					'Always run sync-server under a supervisor with automatic restart, such as Docker restart policies or systemd. The server exits intentionally in two cases that only a fresh start resolves: its database moved to a new restore generation, or its SQLite writer stopped.',
					'Daily log files live inside logs under the data directory with 14-day retention. Each line writes route templates, request IDs, and status codes only, never email addresses, note paths, or payload bytes. A daily file stops appending request lines at 64 MiB and keeps writing warnings and errors up to 128 MiB. Set NOURA_RETAINED_BYTES (default 1 GiB) if you want to cap how much catch-up history each domain retains behind a checkpoint.',
				],
			},
		],
		takeaways: [
			'One MIT Rust binary runs on SQLite inside a $5 VPS or scales across multiple nodes with PostgreSQL and S3-compatible object storage.',
			'Back up the database, the 32-byte server-secret, and the blob store as a set; losing server-secret strands every account ID.',
			'Advance the restore generation with restore or mark-restored after rollbacks, and probe GET /v2/ready to verify real write health.',
		],
		relatedLinks: [
			{ label: 'Explore encrypted sync', href: '/product/sync/' },
			{ label: 'Privacy architecture', href: '/solutions/privacy/' },
			{ label: 'Compare hosted sync plans', href: '/pricing/' },
		],
		faqs: [
			{
				question: 'Can I migrate local blobs to S3 after starting on disk?',
				answer:
					'Yes. Stop serve, configure NOURA_S3_BUCKET along with your endpoint and AWS credentials, and run sync-server blobs migrate-to-s3 --data /var/lib/noura. The command verifies each segment hash before removing the local copy and resumes safely if interrupted.',
			},
			{
				question: 'What happens if I lose the server-secret file?',
				answer:
					'Account IDs derive from that 32-byte secret, and serve, migrate, restore, and mark-restored all refuse a missing or different value. Losing it forces a fresh migrate under a new secret, and users must re-enable their folders as new workspaces under new accounts.',
			},
			{
				question: 'What do the server log files store?',
				answer:
					'Daily logs under logs in the data directory hold route templates, request IDs, and HTTP status codes for 14 days. Request logging stops at 64 MiB per file while warnings and errors continue up to 128 MiB. No plaintext content, keys, or email addresses are logged.',
			},
			{
				question: 'Do I need HTTPS and email delivery for a private instance?',
				answer:
					'Yes on both counts outside loopback. Devices require an HTTPS NOURA_PUBLIC_ORIGIN, and account sign-in sends links through NOURA_SMTP_URL or NOURA_RESEND_API_KEY. Set NOURA_ALLOWED_EMAILS to your own address list so no strangers can register.',
			},
		],
	},
	fr: {
		slug: 'self-host-end-to-end-encrypted-markdown-sync',
		title:
			'Auto-héberger la synchronisation Markdown chiffrée sur un VPS à 5 $',
		metaTitle: 'Auto-héberger la synchro Markdown chiffrée | Noura',
		description:
			'Déployez le serveur Rust MIT de Noura sur un VPS à 5 $ avec SQLite, ou passez à PostgreSQL et S3. Clés locales, sauvegardes et contrôles de santé inclus.',
		category: 'Auto-hébergement',
		publishedAt: '2026-12-19',
		updatedAt: '2026-12-19',
		publishedLabel: '19 décembre 2026',
		readingTime: '6 min de lecture',
		author: 'L’équipe Noura',
		lead: 'La synchronisation chiffrée de bout en bout tient sur un petit serveur parce qu’il ne lit jamais vos fichiers, ne construit aucun index et n’exécute aucun modèle d’IA. Le binaire officiel sync-server de Noura est libre sous licence MIT, écrit en Rust, et ne stocke que du texte chiffré et des métadonnées de routage. Un VPS à 5 $ avec SQLite suffit pour un usage solo ou une petite équipe, et le même binaire passe à PostgreSQL et au stockage S3 lorsque vous ajoutez des nœuds.',
		heroVisual: {
			src: '/blog/self-host-end-to-end-encrypted-markdown-sync.webp',
			alt: 'Fichiers Markdown chiffrés localement puis relayés de bout en bout vers un sync-server MIT auto-hébergé sur SQLite ou Postgres',
			caption:
				'Votre dossier Markdown reste lisible sur le disque, tandis que sync-server relaie des mises à jour chiffrées entre les appareils qui détiennent les clés.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'what-the-server-stores',
				heading: 'Ce que sync-server stocke et ne voit jamais',
				paragraphs: [
					'Avant qu’un octet quitte votre ordinateur, l’application emballe les clés avec X-Wing (ML-KEM-768 combiné à X25519) via HPKE et chiffre le contenu ainsi que les pièces jointes avec XChaCha20-Poly1305. Vos appareils conservent les clés dans le trousseau du système d’exploitation. Le serveur ne déchiffre jamais une note, une tâche, un événement, une transcription ou un fichier joint.',
					'Sur disque, sync-server garde des données chiffrées, des segments blob chiffrés et les métadonnées nécessaires à la livraison : tailles, appartenance aux espaces et cartes d’appareils. Même un accès root sur le VPS ou une copie de la base ne permet pas de lire vos fichiers.',
					'Trois réglages par défaut verrouillent une instance privée dès le premier démarrage :',
				],
				bullets: [
					'HTTPS est obligatoire hors boucle locale via NOURA_PUBLIC_ORIGIN afin d’éviter tout trafic de connexion en HTTP clair.',
					'L’inscription passe par la liste d’autorisation NOURA_ALLOWED_EMAILS. Une valeur vide refuse tout le monde ; un astérisque seul ouvre le serveur, tandis qu’un astérisque mêlé à une liste ne compte pas.',
					'Les liens de connexion exigent NOURA_SMTP_URL ou NOURA_RESEND_API_KEY avec NOURA_MAIL_FROM, et chaque processus accepte par défaut 1 024 connexions simultanées (NOURA_MAX_CONNECTIONS).',
				],
			},
			{
				id: 'sqlite-or-postgres',
				heading: 'SQLite sur un nœud ou PostgreSQL et S3 en multi-nœuds',
				paragraphs: [
					'Sans URL de base de données, sync-server écrit tout dans SQLite à l’intérieur de NOURA_DATA_DIR avec un dossier blobs local. Ce mode convient à un VPS à 5 $ ou à un serveur domestique sans base externe à maintenir.',
					'Lorsque vous avez besoin de plusieurs instances ou d’un stockage objet séparé, pointez NOURA_DATABASE_URL vers PostgreSQL et définissez NOURA_S3_BUCKET pour tout compartiment compatible S3, comme Cloudflare R2 ou OVH Object Storage. La commande sync-server blobs migrate-to-s3 transfère les segments locaux en vérifiant chaque empreinte avant de supprimer la copie locale.',
				],
				table: {
					headers: [
						'Critère',
						'SQLite sur un nœud',
						'PostgreSQL et S3 multi-nœuds',
					],
					rows: [
						[
							'Base de données',
							'Fichier SQLite intégré dans NOURA_DATA_DIR sans service externe',
							'PostgreSQL externe via NOURA_DATABASE_URL (sslmode=require conseillé en hébergé)',
						],
						[
							'Stockage des blobs',
							'Dossier local blobs sous NOURA_DATA_DIR',
							'Compartiment S3 via NOURA_S3_BUCKET, NOURA_S3_ENDPOINT et identifiants AWS',
						],
						[
							'Secret serveur',
							'Créé automatiquement dans server-secret au premier migrate',
							'Généré avec openssl rand -hex 32 et fourni via NOURA_SERVER_SECRET ou un fichier',
						],
						[
							'Montée en charge',
							'Une instance par répertoire de données ; idéal en solo ou en petite équipe',
							'Plusieurs instances serve partageant une base PostgreSQL et un compartiment S3',
						],
						[
							'Sauvegarde',
							'Copie à chaud avec sync-server backup, qui crée aussi le fichier .secret',
							'pg_dump ou pg_basebackup avec sauvegarde séparée de NOURA_SERVER_SECRET et du compartiment',
						],
						[
							'Confidentialité et bascule',
							'Disque local uniquement, sans horodatage de réplication à régler',
							'Garder track_commit_timestamp désactivé, limiter le WAL et activer la réplication synchrone',
						],
					],
				},
			},
			{
				id: 'deploy-with-docker',
				heading: 'Déployer avec Docker, Dokploy ou un binaire musl statique',
				paragraphs: [
					'L’image Docker compile le binaire Rust statique ainsi que le module WebAssembly account-web utilisé pour les clés d’accès et la visionneuse de partage chiffré. Montez un volume persistant sur /data et placez un mandataire inverse TLS devant le port 8080.',
					'Sur Dokploy, le dépôt inclut .dokploy/docker-compose.sync-v2.yml sans secret ni nom d’hôte codé en dur. Le port 8080 reste interne pour que Traefik s’y connecte, NOURA_TRUSTED_PROXY_HEADER vaut x-real-ip pour les limites de connexion par IP, ulimits nofile monte à 4096 au-delà du plafond de 1 024 connexions et le délai d’arrêt atteint 40 secondes. Renseignez vos variables dans Dokploy puis activez HTTPS sur votre domaine.',
					'Sur serveur nu, compilez avec cargo build -p sync-server --release ou utilisez le binaire statique x86_64-unknown-linux-musl produit en CI, accompagné de scripts/build-account-web.sh et de NOURA_ACCOUNT_WEB_DIR. Hors conteneur, lancez sync-server migrate avant sync-server serve.',
				],
				diagram: {
					src: '/blog/diagrams/docker-self-host-fr.webp',
					alt: 'Commandes Docker build et run pour noura-sync-server accompagnées des quatre étapes automatiques au démarrage : utilisateur noura, migrations, account-web et sonde de santé',
					caption: 'L’image cède la propriété du volume puis quitte root, lance les migrations avant serve et intègre une sonde de santé toutes les 10 secondes.',
					width: 1840,
					height: 860,
				},
			},
			{
				id: 'server-secret-and-backups',
				heading:
					'Le secret serveur de 32 octets, sauvegardes et restaurations sûres',
				paragraphs: [
					'Les identifiants de compte dérivent d’un secret serveur de 32 octets. Le perdre rend tous les comptes orphelins et oblige chaque personne à réactiver ses dossiers comme de nouveaux espaces sous un nouveau compte. Sauvegardez toujours ensemble la base, le secret (server-secret en SQLite ou NOURA_SERVER_SECRET en PostgreSQL) et le stockage des blobs. Chaque commande vérifie une empreinte stockée dans la base et refuse de démarrer si le secret manque ou ne correspond pas.',
					'En mode SQLite, exécutez sync-server backup --to /backups/noura-2026-12-19.sqlite3 --data /var/lib/noura pendant que serve tourne. La commande produit une copie marquée (que serve refuse de lancer par erreur) et écrit le secret correspondant à côté avec le suffixe .secret.',
					'Pour restaurer une sauvegarde SQLite, arrêtez serve puis lancez sync-server restore --from /backups/noura-2026-12-19.sqlite3 --data /var/lib/noura. Après une restauration PostgreSQL, la promotion d’un serveur secondaire asynchrone ou la copie manuelle d’un fichier SQLite, arrêtez serve et exécutez sync-server mark-restored avant de redémarrer. Les deux commandes font avancer la génération de restauration afin que les clients vérifient les écarts au lieu d’écrire sur un état périmé. Les objets absents de la base restaurée sont déplacés sous le préfixe quarantine pendant 7 jours avant suppression.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Vue Calendrier de Noura reliée à des fichiers Markdown locaux',
					caption:
						'Les fichiers locaux restent la source de vérité sur chaque poste. Après une restauration qui perd des commits, les appareils comparent l’état et renvoient le contenu manquant.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'health-checks-and-logs',
				heading: 'Contrôles de santé, journaux minimaux et suivi quotidien',
				paragraphs: [
					'Utilisez sync-server healthcheck ou pointez une sonde HTTP vers GET /v2/ready. Ce point de terminaison ne demande aucune session, n’applique aucune limite de débit et réalise une vraie écriture en base (au plus une toutes les 2 secondes). Si le disque est plein ou si le processus d’écriture bloque, la sonde échoue aussitôt. À l’inverse, GET /v2/limits répond depuis la mémoire et confirme seulement que le processus tourne.',
					'Exécutez toujours sync-server sous un superviseur à redémarrage automatique, comme Docker ou systemd. Le serveur s’arrête volontairement dans deux cas qui demandent un redémarrage : la base est passée à une autre génération de restauration ou le fil d’écriture SQLite s’est interrompu.',
					'Les journaux quotidiens sont rangés dans logs sous le répertoire de données et conservés 14 jours. Ils contiennent uniquement des modèles de route, des identifiants de requête et des codes de statut, jamais de courriels, de chemins de notes ni de contenu. Un fichier cesse d’ajouter les lignes de requête à 64 Mio et poursuit avec les avertissements et erreurs jusqu’à 128 Mio. Le réglage NOURA_RETAINED_BYTES (1 Gio par défaut) borne l’historique conservé derrière un point de contrôle.',
				],
			},
		],
		takeaways: [
			'Un seul binaire Rust MIT fonctionne avec SQLite sur un VPS à 5 $ ou passe à plusieurs nœuds avec PostgreSQL et un stockage compatible S3.',
			'Sauvegardez ensemble la base, le secret server-secret de 32 octets et les blobs : perdre le secret rend chaque identifiant de compte inutilisable.',
			'Lancez restore ou mark-restored après un retour en arrière et surveillez GET /v2/ready pour confirmer que les écritures passent.',
		],
		relatedLinks: [
			{ label: 'Découvrir la synchronisation chiffrée', href: '/fr/product/sync/' },
			{ label: 'Architecture de confidentialité', href: '/fr/solutions/privacy/' },
			{ label: 'Comparer les forfaits hébergés', href: '/fr/pricing/' },
		],
		faqs: [
			{
				question:
					'Puis-je migrer mes blobs locaux vers S3 après un démarrage sur disque ?',
				answer:
					'Oui. Arrêtez serve, configurez NOURA_S3_BUCKET ainsi que le point de terminaison et les identifiants AWS, puis exécutez sync-server blobs migrate-to-s3 --data /var/lib/noura. La commande vérifie l’empreinte de chaque segment avant de supprimer la copie locale et reprend sans risque après interruption.',
			},
			{
				question: 'Que se passe-t-il si je perds le fichier server-secret ?',
				answer:
					'Les identifiants de compte dérivent de ce secret de 32 octets ; serve, migrate, restore et mark-restored refusent une valeur absente ou différente. En cas de perte, il faut repartir d’un nouveau migrate avec un nouveau secret et réactiver chaque dossier comme un nouvel espace.',
			},
			{
				question: 'Que contiennent les fichiers journaux du serveur ?',
				answer:
					'Les journaux quotidiens du dossier logs gardent les modèles de route, les identifiants de requête et les codes HTTP pendant 14 jours. Les lignes de requête s’arrêtent à 64 Mio par fichier et les avertissements ou erreurs continuent jusqu’à 128 Mio. Aucun contenu en clair, aucune clé et aucun courriel n’y figure.',
			},
			{
				question:
					'Faut-il HTTPS et un envoi de courriel pour une instance privée ?',
				answer:
					'Oui hors boucle locale. Les appareils exigent un NOURA_PUBLIC_ORIGIN en HTTPS et les connexions passent par NOURA_SMTP_URL ou NOURA_RESEND_API_KEY. Renseignez NOURA_ALLOWED_EMAILS avec vos propres adresses pour bloquer toute inscription extérieure.',
			},
		],
	},
	es: {
		slug: 'self-host-end-to-end-encrypted-markdown-sync',
		title: 'Autoalojar sincronización Markdown cifrada de extremo a extremo en un VPS de $5',
		metaTitle: 'Autoalojar sincronización Markdown cifrada en VPS | Noura',
		description:
			'Ejecuta el servidor Rust MIT de Noura en un VPS de $5 con SQLite o escala a PostgreSQL y S3. Claves locales, copias de seguridad en línea y controles de salud.',
		category: 'Autoalojamiento',
		publishedAt: '2026-12-19',
		updatedAt: '2026-12-19',
		publishedLabel: '19 de diciembre de 2026',
		readingTime: '6 min de lectura',
		author: 'Equipo de Noura',
		lead: 'La sincronización cifrada de extremo a extremo funciona en hardware modesto porque el servidor nunca analiza tus archivos, construye índices de búsqueda ni ejecuta modelos de IA. El binario oficial sync-server de Noura es código abierto bajo licencia MIT, está escrito en Rust y solo guarda texto cifrado y metadatos de enrutamiento. Un VPS de $5 con SQLite basta para uso individual y equipos pequeños, y el mismo binario pasa a PostgreSQL y almacenamiento de objetos compatible con S3 cuando necesitas varios nodos.',
		heroVisual: {
			src: '/blog/self-host-end-to-end-encrypted-markdown-sync.webp',
			alt: 'Archivos Markdown locales cifrados en el dispositivo y reenviados mediante E2EE a un sync-server MIT autoalojado con SQLite o Postgres',
			caption:
				'Tu carpeta Markdown permanece legible en disco, mientras sync-server reenvía actualizaciones cifradas entre los dispositivos que guardan las claves.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'what-the-server-stores',
				heading: 'Qué guarda sync-server y qué nunca ve',
				paragraphs: [
					'Antes de que los bytes salgan de tu computadora, la aplicación de escritorio envuelve las claves con X-Wing (ML-KEM-768 combinado con X25519) mediante HPKE y cifra el contenido del espacio de trabajo y los adjuntos con XChaCha20-Poly1305. Tus dispositivos guardan las claves de descifrado en el almacén de credenciales del sistema operativo. El servidor nunca descifra una nota, tarea, evento de calendario, transcripción ni adjunto.',
					'En disco, sync-server almacena contenido cifrado, segmentos de blobs cifrados y los metadatos de enrutamiento necesarios para entregar actualizaciones: tamaños, pertenencia a espacios y tarjetas de dispositivos. Ni siquiera alguien con acceso root en tu VPS o una copia de la base de datos puede leer tus archivos.',
					'Tres valores predeterminados mantienen cerrada una instancia privada desde el primer arranque:',
				],
				bullets: [
					'HTTPS es obligatorio en cualquier dirección fuera de loopback mediante NOURA_PUBLIC_ORIGIN para que los dispositivos nunca envíen tráfico de inicio de sesión por HTTP sin cifrar.',
					'El registro usa NOURA_ALLOWED_EMAILS como lista estricta de permitidos. Un valor vacío no admite a nadie; un asterisco solo abre el registro a cualquiera, mientras que un asterisco mezclado dentro de una lista no tiene efecto.',
					'Los enlaces de inicio de sesión requieren envío de correo mediante NOURA_SMTP_URL o NOURA_RESEND_API_KEY junto con NOURA_MAIL_FROM, y cada proceso acepta por defecto 1,024 conexiones simultáneas con NOURA_MAX_CONNECTIONS.',
				],
			},
			{
				id: 'sqlite-or-postgres',
				heading: 'SQLite en un nodo o PostgreSQL y S3 en varios nodos',
				paragraphs: [
					'Si ejecutas sync-server sin una URL de base de datos, guarda todo en SQLite dentro de NOURA_DATA_DIR junto a una carpeta local blobs. Eso encaja en un VPS de $5 o un servidor casero sin un demonio de base de datos adicional que mantener.',
					'Cuando necesitas instancias horizontales o almacenamiento de objetos separado, apunta NOURA_DATABASE_URL a PostgreSQL y configura NOURA_S3_BUCKET con cualquier bucket compatible con S3, como Cloudflare R2 u OVH Object Storage. Los segmentos locales existentes se mueven con sync-server blobs migrate-to-s3, que verifica el hash de cada segmento antes de borrar la copia local.',
				],
				table: {
					headers: [
						'Aspecto',
						'SQLite en un solo nodo',
						'PostgreSQL y S3 en varios nodos',
					],
					rows: [
						[
							'Base de datos',
							'Archivo SQLite integrado dentro de NOURA_DATA_DIR; sin proceso de base de datos aparte',
							'PostgreSQL externo mediante NOURA_DATABASE_URL con sslmode=require en bases administradas',
						],
						[
							'Almacenamiento de blobs',
							'Carpeta local blobs dentro de NOURA_DATA_DIR',
							'Bucket compatible con S3 mediante NOURA_S3_BUCKET, NOURA_S3_ENDPOINT y credenciales AWS',
						],
						[
							'Secreto del servidor',
							'Se genera automáticamente como server-secret en el primer migrate',
							'Se genera una vez con openssl rand -hex 32 y se pasa por NOURA_SERVER_SECRET o archivo',
						],
						[
							'Modelo de escalado',
							'Una instancia por directorio de datos; adecuada para uso individual y equipos pequeños',
							'Varias instancias de serve compartiendo una base PostgreSQL y un bucket S3',
						],
						[
							'Método de respaldo',
							'Copia en línea con sync-server backup, que escribe el archivo .secret correspondiente al lado',
							'pg_dump o pg_basebackup más respaldo separado de NOURA_SERVER_SECRET y del bucket',
						],
						[
							'Privacidad y conmutación',
							'Solo disco local; sin marcas de tiempo de replicación que configurar',
							'Mantener track_commit_timestamp desactivado, evitar archivado WAL y usar replicación síncrona',
						],
					],
				},
			},
			{
				id: 'deploy-with-docker',
				heading: 'Despliegue con Docker, Dokploy o binario estático musl',
				paragraphs: [
					'La imagen de Docker compila tanto el binario estático en Rust como el módulo WebAssembly account-web que se usa para passkeys y el visor de enlaces compartidos cifrados. Iníciala con un volumen persistente montado en /data y coloca delante un proxy inverso con TLS.',
					'Si despliegas con Dokploy, el repositorio incluye .dokploy/docker-compose.sync-v2.yml sin secretos ni nombres de host fijos. Deja el puerto 8080 sin exponer para que Traefik se conecte por la red interna, define NOURA_TRUSTED_PROXY_HEADER como x-real-ip para los límites de inicio de sesión por IP, sube ulimits nofile a 4096 por encima del tope de 1,024 conexiones y espera 40 segundos al apagar. Define tus variables de entorno en Dokploy y activa HTTPS en tu dominio.',
					'Si prefieres un servidor sin contenedores, compila sync-server con cargo build -p sync-server --release o usa el binario estático x86_64-unknown-linux-musl que genera CI, acompañado de scripts/build-account-web.sh y NOURA_ACCOUNT_WEB_DIR. A diferencia del punto de entrada del contenedor, en ejecución directa debes correr sync-server migrate antes de sync-server serve.',
				],
				diagram: {
					src: '/blog/diagrams/docker-self-host-es.webp',
					alt: 'Comandos Docker build y run para noura-sync-server junto a los cuatro pasos automáticos de arranque: usuario sin privilegios UID 10001, migraciones, account-web y controles de salud',
					caption:
						'La imagen suelta privilegios root tras ajustar permisos del volumen, ejecuta las migraciones antes de serve y expone un control de salud integrado cada 10 segundos.',
					width: 1840,
					height: 860,
				},
			},
			{
				id: 'server-secret-and-backups',
				heading: 'El secreto de 32 bytes, respaldos y restauraciones seguras',
				paragraphs: [
					'Los identificadores de cuenta se derivan de un secreto del servidor de 32 bytes. Perder ese secreto deja huérfanas todas las cuentas y obliga a todos a reactivar sus carpetas locales como espacios nuevos bajo cuentas nuevas. Respalda siempre en conjunto la base de datos, el secreto (server-secret en SQLite o NOURA_SERVER_SECRET en PostgreSQL) y el almacén de blobs. Cada comando del servidor comprueba un resumen dentro de la base de datos y se niega a arrancar si el secreto falta o no coincide.',
					'En SQLite, ejecuta sync-server backup --to /backups/noura-2026-12-19.sqlite3 --data /var/lib/noura mientras serve sigue activo. El comando escribe una copia marcada de la base de datos (para que serve no pueda arrancar el archivo de respaldo por error) y coloca al lado el secreto correspondiente con sufijo .secret.',
					'Para restaurar un respaldo de SQLite, detén serve y ejecuta sync-server restore --from /backups/noura-2026-12-19.sqlite3 --data /var/lib/noura. Si restauras PostgreSQL con pg_dump, promueves una réplica asíncrona o copias manualmente un archivo SQLite, detén serve y ejecuta sync-server mark-restored antes de volver a arrancar. Ambos comandos avanzan la generación de restauración para que los clientes detecten confirmaciones faltantes en lugar de escribir a ciegas sobre estado viejo. Todo objeto blob ausente de la base restaurada pasa al prefijo quarantine y espera 7 días antes de borrarse, dando margen a las referencias que regresan para recuperarlo.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Vista del plugin Calendario de Noura en escritorio vinculada a archivos Markdown locales',
					caption:
						'Los archivos locales siguen siendo la copia autorizada en la computadora de cada miembro. Tras una restauración que pierde commits, los dispositivos comparan el estado y reenvían el contenido faltante.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'health-checks-and-logs',
				heading: 'Controles de salud, registros mínimos y mantenimiento diario',
				paragraphs: [
					'Ejecuta sync-server healthcheck o apunta una sonda HTTP a GET /v2/ready. Ese endpoint no pide sesión ni aplica límite de tasa, y hace una escritura real en el almacén (limitada a una escritura cada 2 segundos como máximo). Si el disco se llena o el escritor se bloquea, la sonda falla de inmediato. En cambio, GET /v2/limits responde desde memoria y solo indica que el proceso sigue vivo.',
					'Ejecuta siempre sync-server bajo un supervisor con reinicio automático, como políticas de reinicio de Docker o systemd. El servidor se detiene de forma deliberada en dos casos que solo se resuelven con un arranque limpio: cuando su base de datos cambia a una nueva generación de restauración o cuando se detiene su escritor SQLite.',
					'Los archivos de registro diarios viven en logs dentro del directorio de datos con una retención de 14 días. Cada línea guarda solo plantillas de ruta, IDs de solicitud y códigos de estado, nunca direcciones de correo, rutas de notas ni bytes de contenido. Un archivo diario deja de registrar líneas de solicitudes al llegar a 64 MiB y sigue guardando advertencias y errores hasta 128 MiB. Ajusta NOURA_RETAINED_BYTES (1 GiB por defecto) si quieres limitar cuánto historial de sincronización conserva cada dominio detrás de un punto de control.',
				],
			},
		],
		takeaways: [
			'Un único binario Rust bajo licencia MIT corre con SQLite en un VPS de $5 o escala a varios nodos con PostgreSQL y almacenamiento de objetos compatible con S3.',
			'Respalda en conjunto la base de datos, el secreto server-secret de 32 bytes y el almacén de blobs; perder server-secret invalida todos los IDs de cuenta.',
			'Avanza la generación de restauración con restore o mark-restored tras un retroceso y vigila GET /v2/ready para verificar la salud real de escritura.',
		],
		relatedLinks: [
			{ label: 'Explorar la sincronización cifrada', href: '/es/product/sync/' },
			{ label: 'Arquitectura de privacidad', href: '/es/solutions/privacy/' },
			{ label: 'Comparar planes alojados', href: '/es/pricing/' },
		],
		faqs: [
			{
				question: '¿Puedo migrar blobs locales a S3 después de empezar en disco?',
				answer:
					'Sí. Detén serve, configura NOURA_S3_BUCKET junto con tu endpoint y credenciales de AWS, y ejecuta sync-server blobs migrate-to-s3 --data /var/lib/noura. El comando verifica el hash de cada segmento antes de eliminar la copia local y se reanuda sin problemas si se interrumpe.',
			},
			{
				question: '¿Qué ocurre si pierdo el archivo server-secret?',
				answer:
					'Los IDs de cuenta se derivan de ese secreto de 32 bytes, y serve, migrate, restore y mark-restored rechazan un valor faltante o distinto. Perderlo obliga a correr un migrate nuevo con otro secreto y a que los usuarios vuelvan a activar sus carpetas como espacios nuevos bajo cuentas nuevas.',
			},
			{
				question: '¿Qué guardan los archivos de registro del servidor?',
				answer:
					'Los registros diarios en la carpeta logs dentro del directorio de datos guardan plantillas de ruta, IDs de solicitud y códigos de estado HTTP durante 14 días. El registro de solicitudes se detiene en 64 MiB por archivo, mientras advertencias y errores siguen hasta 128 MiB. No se registra contenido en texto plano, claves ni direcciones de correo.',
			},
			{
				question: '¿Necesito HTTPS y envío de correo para una instancia privada?',
				answer:
					'Sí en ambos casos fuera de loopback. Los dispositivos exigen un NOURA_PUBLIC_ORIGIN en HTTPS y el inicio de sesión envía enlaces mediante NOURA_SMTP_URL o NOURA_RESEND_API_KEY. Configura NOURA_ALLOWED_EMAILS con tu lista de direcciones para impedir registros externos.',
			},
		],
	},
};
