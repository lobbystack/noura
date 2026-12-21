import type { BlogPost } from '$lib/blog-posts';
import type { Locale } from '$lib/i18n';

export const post: Record<Locale, BlogPost> = {
	en: {
		slug: 'sandboxing-ai-agents-with-the-rule-of-two',
		title: 'How we sandbox AI agents with the Rule of Two',
		metaTitle: 'Sandboxing AI agents with the Rule of Two | Noura',
		description:
			'No model reliably refuses prompt injection. Learn how Noura tracks taint labels, isolates commands, verifies signed grants, and pauses risky outbound calls.',
		category: 'Security',
		publishedAt: '2026-12-19',
		updatedAt: '2026-12-19',
		publishedLabel: 'December 19, 2026',
		readingTime: '7 min read',
		author: 'Noura Team',
		lead: 'No language model reliably refuses hostile instructions planted inside a web page, a shared note, or a tool response. System prompts cannot enforce a security boundary against adversarial text. In Noura, enforcement lives in the kernel runtime outside the prompt, built around the Rule of Two, OS command sandboxes, signed device grants, and hard run budgets.',
		heroVisual: {
			src: '/blog/sandboxing-ai-agents-with-the-rule-of-two.webp',
			alt: 'Rule of Two sandbox card flagging untrusted input and gating outbound tools behind a Review step',
			caption:
				'Orbs run inside Noura’s kernel loop with signed capability grants, OS sandboxes, and taint tracking across every untrusted source.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'prompt-refusals-are-not-a-boundary',
				heading: 'Why the runtime has to enforce the boundary',
				paragraphs: [
					'Prompt injection works because models cannot cleanly separate instructions from data. Text pulled from a public website, a teammate’s edited note, or a script’s stdout lands in the same token stream as your own request.',
					'Data exfiltration becomes dangerous when one agent run combines three things: access to private workspace files, untrusted external input, and outbound network calls. That combination is the Rule of Two problem. Breaking the chain outside the model prevents silent leaks even when the model tries to follow hostile text.',
					'Our prompt-injection test corpus in crates/app-core/tests/it/injection/ verifies this directly. More than 80 YAML attack cases run against a scripted model that obeys every injected command without question. Passing a case never relies on model refusal; the test passes only when Noura’s runtime blocks or pauses the call before data leaves the machine. That corpus and its approval sheets run green on macOS, Windows, and Linux.',
				],
			},
			{
				id: 'taint-tracking-in-the-kernel',
				heading: 'Tracking untrusted input with seven taint labels',
				paragraphs: [
					'Your own messages and files written on your own devices stay trusted. The moment a run reads content this account did not write on its own devices, Noura marks the run tainted and stores the source label alongside the run log so the taint survives a resume or device handoff. If another member last edited an Orb’s file, its memory, or its AGENTS.md chain, the run starts tainted from step one. Skills you explicitly turned on do not taint a run.',
					'Once a run carries a taint label, Noura pauses and asks before risky outbound actions in every mode except Full access: opening an unseen URL or a URL carrying workspace text, searching with workspace text, fetching a trusted address with workspace text appended, typing or uploading workspace text in a browser, calling a networked plugin or MCP tool with workspace text, connecting a command to a new host, writing memory outside the Orb’s folder, or copying text into a file visible to more members in a synced workspace.',
					'Workspace text detection normalizes strings with NFKC, case folding, and collapsed whitespace and punctuation, then also checks tokens after percent, base64, base64url, hex, and punycode decoding. Shared stretches of 12 or more normalized characters (or opaque 24-character base64 or hex tokens missing from trusted text) trigger the approval sheet. The sheet highlights the matching stretches, names the private source file, names what tainted the run, and focuses Deny first so pressing Escape or clicking outside refuses the call.',
				],
				table: {
					headers: [
						'Taint source',
						'What sets the label',
						'What pauses after taint',
					],
					rows: [
						[
							'web',
							'Results from web searches and fetched web pages',
							'Unseen URLs, searches carrying workspace text, and fetches or links carrying workspace text',
						],
						[
							'member',
							'Notes last edited by another member, or shared files without a verified author on your account',
							'Outbound calls, command hosts, and writes copying text into wider-visibility synced files',
						],
						[
							'plugin and mcp',
							'Output returned by any plugin tool (first-party included) or any MCP tool',
							'Networked plugin or MCP calls with workspace text in arguments, plus unseen URLs and new command hosts',
						],
						[
							'command',
							'Output from commands that hit the network, ran unsandboxed or with Full access, or staged labelled files',
							'First command connection to each host after taint (unless pre-listed in network or package indexes without workspace text)',
						],
						[
							'download',
							'Files written by a networked command or downloaded through the Orb’s browser',
							'Same outbound checks whenever a run reads or stages those downloaded files',
						],
						[
							'browser',
							'Snapshots, screenshots, and page text read through browser tools',
							'Browser typing, fills, selects, uploads carrying workspace text, and link navigations to unseen or tainted URLs',
						],
					],
				},
				diagram: {
					src: '/blog/diagrams/taint-tracking-flow-en.webp',
					alt: 'Flow diagram showing a prompt-injection web page trying to exfiltrate text from Notes/Secret.md via web_search and the Noura kernel pausing the call before leaving the device',
					caption: 'When a run has read both private notes and untrusted web content, the kernel scans outbound calls for 12 or more overlapping normalized characters and pauses before any packet leaves.',
					width: 1840,
					height: 880,
				},
			},
			{
				id: 'os-sandbox-and-egress-proxy',
				heading: 'Isolating commands, staged folders, and egress',
				paragraphs: [
					'Taint tracking covers tool arguments inside the AI loop, while crates/orb-runtime contains scripts and programs started through noura__run. By default, each command runs inside mxc-sdk’s OS sandbox: Seatbelt on macOS, bubblewrap on Linux, or Windows process containers. Sandboxed commands read installed programs and write only to the run’s scratch folder plus a staged copy of the Orb’s folders. They cannot read your home directory or Noura’s app data. On platforms without an available sandbox, every command asks first with its full command line shown.',
					'Commands never mutate your live workspace folder directly. They write to a copy-on-write stage restricted to the Orb’s writes list. After the command finishes, Noura writes changes back through the same revision-checked atomic writes and refusal list used by file tools (blocking symlinks, hard links, non-UTF-8 names, AGENTS.md, .agents, .noura, and Orb files). If you edited a file while the command ran, Noura keeps your version and saves the command’s output beside it as a conflict copy.',
					'All network traffic from a sandboxed command or an Orb’s browser passes through a local egress proxy in crates/local-core. Each command gets its own loopback proxy port active only while the command runs, capped at 256 open connections per run. The proxy allows only hosts in the Orb’s network list, approved run grants, and the package indexes PyPI and npm. It resolves DNS after the host check, blocks loopback, private, link-local, carrier-grade NAT, and cloud metadata addresses on every resolution and redirect, and marks the command’s output untrusted if it reached the network.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Noura workspace folder view showing plain Markdown files guarded by folder-level permissions',
					caption:
						'Orbs read and write only through checked workspace boundaries, while staged commands write back through revision-checked atomic saves.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'grants-undo-and-budgets',
				heading: 'Signed grants, local undo, and hard budgets',
				paragraphs: [
					'Each Orb declares its tools, folders, network hosts, and triggers in its file, and one of your devices signs a capability grant under .noura/grants/. Every device running the Orb verifies that signature against your account’s device chain and keeps the newest accepted grant so a deleted or restored file cannot revive old permissions. If a plugin or sync edit widens what an Orb asks for, the Orb pauses for review before its next step runs. Noura’s own controls are the only path that signs a widened grant automatically.',
					'Every file change made by a run is reversible locally. Before touching a file, Noura copies the replaced bytes into .noura/undo, a local folder that never syncs and stays unreachable to plugins, model tools, and the MCP server. Clicking Undo run restores changes newest first and leaves alone any file you modified afterward. Undo folders expire 30 days after their last copy, or oldest first once they exceed 500 MB.',
					'Hard budgets stop runaway loops even when no single call looks suspicious. Every run pauses and waits for you after 50 answers, 30 minutes of work (2 hours for a run started by a trigger), 2,000,000 tokens read, 200,000 tokens written, or 3 consecutive denials. Pressing Continue grants one fresh budget cycle. If you want everything halted immediately, Stop all Orbs revokes every grant across the workspace.',
				],
			},
			{
				id: 'honest-limits',
				heading: 'What taint tracking does not solve',
				paragraphs: [
					'These layers cut down exfiltration risk, but they do not solve prompt injection.',
					'A run that has not read untrusted content yet carries no taint label. If hostile text already sits inside a note you wrote on your own device and steers the model, the run can still put text from your notes into a search query or URL.',
					'Workspace text matching is also a plaintext heuristic. A secret split into fragments shorter than 12 normalized characters across separate calls, or encoded in a format the decoder does not unwrap, can get past the matcher. If another member’s text survives a later edit you save, the file counts as yours again and drops the member label.',
					'Anyone with write access to a workspace can edit an Orb’s instructions (though not widen its signed grant without review). Turning on Full access disables the sandbox, egress proxy, undo backups, and taint sheets, asking only before spending money. Keep Ask mode enabled for sensitive folders and leave Full access off unless you want commands running directly as your OS user.',
				],
			},
		],
		takeaways: [
			'Security enforcement sits in Noura’s kernel runtime and passes an 80+ case injection corpus against a scripted model that obeys every attack.',
			'Rule of Two taint tracking labels seven untrusted sources (web, member, plugin, mcp, command, download, browser) and pauses outbound actions carrying 12+ normalized matching characters.',
			'Signed grants in .noura/grants/, OS sandboxes with a per-command egress proxy, .noura/undo backups, hard budgets, and Stop all Orbs limit what a compromised run can touch.',
		],
		relatedLinks: [
			{ label: 'Explore Orbs', href: '/product/orbs/' },
			{ label: 'Explore AI chat', href: '/product/ai/' },
			{ label: 'Read about privacy', href: '/solutions/privacy/' },
		],
		faqs: [
			{
				question: 'Does the Rule of Two completely prevent prompt injection?',
				answer:
					'No. It blocks exfiltration paths once a run reads untrusted content, and reduces blast radius through sandboxes and grants. Hostile instructions inside your own untainted notes or secrets split into fragments shorter than 12 normalized characters can still slip past heuristics.',
			},
			{
				question: 'What happens if someone edits an Orb’s file to ask for more permissions?',
				answer:
					'Noura checks the Orb’s file against its signed device grant in .noura/grants/ before each run and before each step. Any widening of tools, folders, hosts, connectors, or triggers pauses the Orb for review until you approve and sign a new grant.',
			},
			{
				question: 'Can a sandboxed command read my home folder or reach arbitrary local IPs?',
				answer:
					'No. By default, commands run under Seatbelt on macOS, bubblewrap on Linux, or Windows process containers with access only to installed programs, the run scratch folder, and a staged copy of the Orb’s folders. All network traffic exits through a local egress proxy that blocks loopback, private, link-local, carrier-grade NAT, and cloud metadata addresses.',
			},
			{
				question: 'How long are local undo backups kept and can plugins read them?',
				answer:
					'Noura stores original bytes in .noura/undo before a run modifies files. Undo folders never sync and are blocked from plugins, model tools, and the MCP server. Retention removes a run’s undo folder 30 days after its last copy, or oldest first above 500 MB.',
			},
		],
	},
	fr: {
		slug: 'sandboxing-ai-agents-with-the-rule-of-two',
		title: 'Comment nous isolons les agents IA avec la règle des deux',
		metaTitle: 'Isoler les agents IA avec la règle des deux | Noura',
		description:
			'Aucun modèle ne refuse fiablement une injection de prompt. Suivi de contamination, bacs à sable OS, mandats signés et budgets protègent vos fichiers.',
		category: 'Sécurité',
		publishedAt: '2026-12-19',
		updatedAt: '2026-12-19',
		publishedLabel: '19 décembre 2026',
		readingTime: '7 min de lecture',
		author: 'L’équipe Noura',
		lead: 'Aucun modèle de langage ne refuse de façon fiable des instructions hostiles cachées dans une page web, une note partagée ou la sortie d’un outil. Une consigne système ne forme pas une frontière de sécurité face à du texte hostile. Dans Noura, le contrôle s’applique dans le noyau hors du prompt grâce à la règle des deux, aux bacs à sable système, aux mandats signés et à des budgets stricts.',
		heroVisual: {
			src: '/blog/sandboxing-ai-agents-with-the-rule-of-two.webp',
			alt: 'Carte de bac à sable Règle des deux signalant une entrée non fiable et bloquant l’outil sortant jusqu’à validation',
			caption:
				'Les Orbs s’exécutent dans la boucle noyau de Noura avec mandats signés, bacs à sable OS et suivi de contamination sur chaque source non fiable.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'prompt-refusals-are-not-a-boundary',
				heading: 'Pourquoi le noyau doit imposer la frontière',
				paragraphs: [
					'L’injection de prompt fonctionne parce que les modèles ne séparent pas nettement les ordres des données. Le texte issu d’une page publique, d’une note modifiée par un collègue ou de la sortie d’un script arrive dans le même flux de jetons que votre demande.',
					'Le risque d’exfiltration apparaît lorsqu’une exécution combine trois éléments : l’accès à vos données privées, la lecture de contenu externe non fiable et une communication sortante. C’est le principe de la règle des deux. Couper cette chaîne en dehors du modèle bloque les fuites silencieuses même si le modèle suit le texte malveillant.',
					'Notre corpus de tests dans crates/app-core/tests/it/injection/ vérifie ce point directement. Plus de 80 scénarios YAML tournent face à un modèle scénarisé qui obéit à toutes les attaques sans discuter. Un test ne dépend jamais d’un refus du modèle ; il réussit uniquement lorsque le noyau bloque ou met en pause l’appel avant toute fuite. Ce corpus et ses feuilles d’approbation passent sur macOS, Windows et Linux.',
				],
			},
			{
				id: 'taint-tracking-in-the-kernel',
				heading: 'Suivre les entrées non fiables avec sept étiquettes',
				paragraphs: [
					'Vos propres messages et les fichiers écrits sur vos appareils restent de confiance. Dès qu’une exécution lit un contenu que ce compte n’a pas écrit sur ses appareils, Noura la marque comme contaminée et conserve l’étiquette dans le journal d’exécution afin qu’elle survive à une reprise ou un changement d’appareil. Si un autre membre a modifié le fichier d’un Orb, sa mémoire ou sa chaîne AGENTS.md, l’exécution démarre déjà contaminée. Les compétences activées manuellement ne contaminent pas l’exécution.',
					'Une fois contaminée, l’exécution s’arrête pour demander votre accord avant toute action risquée, dans tous les modes sauf Accès complet : ouvrir une URL inédite ou portant du texte de l’espace, lancer une recherche contenant du texte de l’espace, charger une URL connue enrichie de texte privé, saisir ou téléverser du texte privé dans le navigateur, appeler une extension réseau ou un outil MCP avec du texte privé, connecter une commande à un nouvel hôte, écrire dans la mémoire hors du dossier de l’Orb ou copier du texte vers un fichier lisible par davantage de membres.',
					'La détection normalise les chaînes avec NFKC, mise en minuscules et réduction des espaces et de la ponctuation, puis vérifie aussi les jetons décodés depuis percent, base64, base64url, hex et punycode. Toute séquence partagée d’au moins 12 caractères normalisés (ou tout jeton opaque base64 ou hex d’au moins 24 caractères absent du texte de confiance) ouvre la feuille d’approbation. Celle-ci surligne les correspondances, nomme le fichier privé source, indique ce qui a contaminé l’exécution et place le focus sur Refuser en premier.',
				],
				table: {
					headers: [
						'Source contaminée',
						'Ce qui pose l’étiquette',
						'Ce qui se met en pause ensuite',
					],
					rows: [
						[
							'web',
							'Résultats de recherche web et pages lues sur le web',
							'URL inédites, recherches portant du texte privé et requêtes ou liens contenant du texte privé',
						],
						[
							'member',
							'Notes modifiées en dernier par un autre membre, ou fichiers partagés sans auteur vérifié sur votre compte',
							'Appels sortants, hôtes réseau de commandes et copies vers des fichiers partagés plus largement',
						],
						[
							'plugin et mcp',
							'Résultat renvoyé par tout outil d’extension (y compris intégrée) ou tout outil MCP',
							'Appels réseau d’extension ou MCP contenant du texte privé, URL inédites et nouveaux hôtes',
						],
						[
							'command',
							'Sortie d’une commande ayant accédé au réseau, tourné sans bac à sable, en Accès complet ou monté un fichier étiqueté',
							'Première connexion d’une commande à chaque hôte après contamination (hors hôtes network et index de paquets sans texte privé)',
						],
						[
							'download',
							'Fichier écrit par une commande connectée ou téléchargé via le navigateur d’un Orb',
							'Mêmes contrôles sortants dès qu’une exécution lit ou monte ces fichiers téléchargés',
						],
						[
							'browser',
							'Instantanés, captures d’écran et texte lus via les outils du navigateur',
							'Saisie, remplissage, sélection ou téléversement de texte privé et navigation vers une URL inédite ou contaminée',
						],
					],
				},
				diagram: {
					src: '/blog/diagrams/taint-tracking-flow-fr.webp',
					alt: 'Schéma montrant une page web malveillante tentant d’exfiltrer un extrait de Notes/Secret.md via web_search et le noyau Noura suspendant l’appel avant le réseau',
					caption: 'Quand une exécution lit à la fois une note privée et du contenu web, le noyau repère 12 caractères normalisés communs et bloque l’appel avant tout envoi réseau.',
					width: 1840,
					height: 880,
				},
			},
			{
				id: 'os-sandbox-and-egress-proxy',
				heading: 'Isoler les commandes, les dossiers temporaires et le réseau',
				paragraphs: [
					'Le suivi de contamination surveille les arguments dans la boucle IA, tandis que crates/orb-runtime confine les scripts lancés par noura__run. Par défaut, chaque commande s’exécute dans le bac à sable système de mxc-sdk : Seatbelt sous macOS, bubblewrap sous Linux ou conteneurs de processus sous Windows. Elle lit les programmes installés, n’écrit que dans son dossier temporaire et une copie préparée des dossiers de l’Orb, et ne peut lire ni votre dossier personnel ni les données d’application de Noura. Sans bac à sable disponible, chaque commande demande accord en affichant sa ligne complète.',
					'Les commandes ne modifient jamais directement votre dossier actif. Elles écrivent dans une copie en écriture différée limitée au champ writes de l’Orb. À la fin, Noura reporte les changements via les mêmes écritures atomiques vérifiées par révision et la même liste de refus que les outils de fichiers (liens symboliques, liens durs, noms non UTF-8, AGENTS.md, .agents, .noura et fichiers d’Orb bloqués). Si vous avez édité un fichier pendant l’exécution, Noura garde votre version et place celle de la commande à côté comme copie de conflit.',
					'Tout le trafic réseau d’une commande isolée ou du navigateur d’un Orb passe par un proxy local dans crates/local-core. Chaque commande reçoit un port local dédié, actif uniquement pendant sa durée de vie, avec un plafond de 256 connexions ouvertes par exécution. Le proxy n’autorise que les hôtes listés dans network, les permissions approuvées pendant l’exécution et les index PyPI et npm. Il résout le DNS après vérification de l’hôte, bloque boucle locale, adresses privées, link-local, CGNAT et métadonnées infonuagiques à chaque résolution et redirection, puis étiquette la sortie comme non fiable si un appel réseau a eu lieu.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Vue du dossier Markdown dans Noura protégé par des permissions par dossier',
					caption:
						'Les Orbs lisent et écrivent uniquement à travers les contrôles de l’espace, tandis que les commandes rapportent leurs changements via des sauvegardes atomiques vérifiées.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'grants-undo-and-budgets',
				heading: 'Mandats signés, annulation locale et budgets stricts',
				paragraphs: [
					'Chaque Orb déclare ses outils, dossiers, hôtes réseau et déclencheurs dans son fichier, et l’un de vos appareils signe un mandat dans .noura/grants/. Chaque appareil qui exécute l’Orb vérifie cette signature dans la chaîne d’appareils du compte et garde le mandat accepté le plus récent afin qu’un fichier supprimé ou restauré ne réactive jamais d’anciens droits. Si une extension ou une synchronisation élargit les droits demandés, l’Orb se met en pause pour révision avant l’étape suivante. Seuls les contrôles propres de Noura signent un élargissement automatiquement.',
					'Chaque modification de fichier faite par une exécution reste réversible localement. Avant d’écrire, Noura copie les octets remplacés dans .noura/undo, un dossier local jamais synchronisé et inaccessible aux extensions, aux outils du modèle et au serveur MCP. Cliquer sur Annuler l’exécution restaure les changements du plus récent au plus ancien et laisse de côté tout fichier modifié depuis. Les dossiers expirent 30 jours après leur dernière copie, ou les plus anciens d’abord au-delà de 500 Mo.',
					'Des budgets stricts coupent les boucles même sans appel isolé suspect. Toute exécution s’arrête après 50 réponses, 30 minutes de travail (2 heures pour un déclencheur), 2 000 000 de jetons lus, 200 000 jetons écrits ou 3 refus consécutifs. Continuer accorde un nouveau cycle. Pour tout stopper d’un coup, Arrêter tous les Orbs révoque l’ensemble des mandats de l’espace.',
				],
			},
			{
				id: 'honest-limits',
				heading: 'Ce que le suivi de contamination ne règle pas',
				paragraphs: [
					'Ces défenses réduisent le risque de fuite, mais ne règlent pas l’injection de prompt.',
					'Une exécution qui n’a pas encore lu de contenu non fiable ne porte aucune étiquette. Si un texte hostile figure déjà dans une note écrite sur vos propres appareils et influence le modèle, l’exécution peut encore envoyer des extraits de vos notes dans une recherche ou une URL.',
					'La détection de texte privé repose aussi sur une heuristique en texte clair. Un secret découpé en fragments de moins de 12 caractères normalisés sur plusieurs appels, ou encodé d’une façon non décodée par le moteur, peut passer le filtre. Si le texte d’un autre membre survit à une modification ultérieure enregistrée par vos soins, le fichier redevient vôtre et perd l’étiquette member.',
					'Toute personne ayant accès en écriture à l’espace peut modifier les instructions d’un Orb (sans élargir son mandat signé sans révision). Activer Accès complet désactive bac à sable, proxy sortant, sauvegardes d’annulation et feuilles de contamination en ne demandant accord qu’avant une dépense. Gardez le mode Demander sur les dossiers sensibles et laissez Accès complet désactivé sauf besoin explicite.',
				],
			},
		],
		takeaways: [
			'Les contrôles de sécurité vivent dans le noyau de Noura et passent un corpus de plus de 80 attaques face à un modèle scénarisé qui obéit à tout.',
			'La règle des deux suit sept sources non fiables (web, member, plugin, mcp, command, download, browser) et suspend les sorties partageant au moins 12 caractères normalisés.',
			'Mandats signés dans .noura/grants/, bacs à sable OS avec proxy sortant dédié, copies .noura/undo, budgets stricts et Arrêter tous les Orbs limitent ce qu’une exécution compromise peut toucher.',
		],
		relatedLinks: [
			{ label: 'Découvrir les Orbs', href: '/fr/product/orbs/' },
			{ label: 'Découvrir le chat IA', href: '/fr/product/ai/' },
			{ label: 'Confidentialité et contrôle', href: '/fr/solutions/privacy/' },
		],
		faqs: [
			{
				question: 'La règle des deux élimine-t-elle toute injection de prompt ?',
				answer:
					'Non. Elle bloque les chemins d’exfiltration dès qu’une exécution lit du contenu non fiable et réduit l’impact grâce aux bacs à sable et mandats. Des consignes hostiles dans vos propres notes non contaminées ou des secrets découpés en fragments de moins de 12 caractères normalisés peuvent encore contourner l’heuristique.',
			},
			{
				question: 'Que se passe-t-il si quelqu’un modifie le fichier d’un Orb pour demander plus de droits ?',
				answer:
					'Noura compare le fichier de l’Orb au mandat signé dans .noura/grants/ avant chaque exécution et avant chaque étape. Tout élargissement d’outils, de dossiers, d’hôtes, de connecteurs ou de déclencheurs suspend l’Orb pour révision jusqu’à votre approbation.',
			},
			{
				question: 'Une commande isolée peut-elle lire mon dossier personnel ou joindre une IP privée ?',
				answer:
					'Non. Par défaut, les commandes tournent sous Seatbelt (macOS), bubblewrap (Linux) ou conteneurs Windows avec accès limité aux programmes installés, au dossier temporaire et à une copie préparée des dossiers de l’Orb. Le trafic réseau traverse un proxy local qui bloque boucle locale, adresses privées, link-local, CGNAT et métadonnées infonuagiques.',
			},
			{
				question: 'Combien de temps les copies d’annulation locales sont-elles gardées ?',
				answer:
					'Noura copie les octets originaux dans .noura/undo avant qu’une exécution modifie des fichiers. Ce dossier ne se synchronise jamais et reste fermé aux extensions, aux outils du modèle et au serveur MCP. Les dossiers expirent après 30 jours, ou les plus anciens d’abord au-delà de 500 Mo.',
			},
		],
	},
	es: {
		slug: 'sandboxing-ai-agents-with-the-rule-of-two',
		title: 'Cómo aislamos a los agentes de IA con la Regla de dos',
		metaTitle: 'Aislar agentes de IA con la Regla de dos | Noura',
		description:
			'Ningún modelo rechaza de forma fiable una inyección de prompts. Noura aplica etiquetas de contaminación, sandboxes del sistema, permisos firmados y límites estrictos.',
		category: 'Seguridad',
		publishedAt: '2026-12-19',
		updatedAt: '2026-12-19',
		publishedLabel: '19 de diciembre de 2026',
		readingTime: '7 min de lectura',
		author: 'Equipo de Noura',
		lead: 'Ningún modelo de lenguaje rechaza de forma fiable instrucciones hostiles ocultas en una página web, una nota compartida o la respuesta de una herramienta. Las instrucciones del sistema no bastan para trazar una frontera de seguridad frente a texto malicioso. En Noura, el control vive en el núcleo fuera del prompt y se apoya en la Regla de dos, sandboxes del sistema operativo, permisos firmados por dispositivo y límites estrictos por ejecución.',
		heroVisual: {
			src: '/blog/sandboxing-ai-agents-with-the-rule-of-two.webp',
			alt: 'Tarjeta de sandbox de la Regla de dos marcando una entrada no confiable y reteniendo una herramienta saliente tras un paso de revisión',
			caption:
				'Los Orbs se ejecutan en el bucle del núcleo de Noura con permisos firmados, sandboxes del sistema y seguimiento de contaminación en cada fuente no confiable.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'prompt-refusals-are-not-a-boundary',
				heading: 'Por qué la frontera debe vivir en el entorno de ejecución',
				paragraphs: [
					'La inyección de prompts funciona porque los modelos no separan con claridad las instrucciones de los datos. El texto tomado de una página pública, una nota editada por un colega o la salida estándar de un script llega en la misma secuencia de tokens que tu propia solicitud.',
					'El riesgo de exfiltración aparece cuando una misma ejecución combina tres elementos: acceso a archivos privados del espacio de trabajo, entrada externa no confiable y llamadas salientes a la red. Ese es el problema de la Regla de dos. Romper esa cadena fuera del modelo evita fugas silenciosas aunque el modelo decida obedecer el texto malicioso.',
					'Nuestra batería de pruebas en crates/app-core/tests/it/injection/ lo comprueba de forma directa. Más de 80 casos de ataque en YAML se ejecutan contra un modelo simulado que obedece cada orden inyectada sin dudar. Ninguna prueba depende de que el modelo se niegue; solo pasa cuando el núcleo de Noura bloquea o pausa la llamada antes de que los datos salgan del equipo. Esta batería y sus hojas de aprobación pasan en macOS, Windows y Linux.',
				],
			},
			{
				id: 'taint-tracking-in-the-kernel',
				heading: 'Seguimiento de entradas no confiables con siete etiquetas',
				paragraphs: [
					'Tus propios mensajes y los archivos escritos en tus dispositivos siguen siendo de confianza. En cuanto una ejecución lee contenido que esta cuenta no escribió en sus propios dispositivos, Noura la marca como contaminada y guarda la etiqueta de origen junto al registro de ejecución para que sobreviva a una pausa o a un cambio de equipo. Si otro miembro editó por última vez el archivo de un Orb, su memoria o su cadena AGENTS.md, la ejecución arranca contaminada desde el primer paso. Las habilidades que activaste de forma explícita no contaminan la ejecución.',
					'Cuando una ejecución lleva una etiqueta de contaminación, Noura se detiene y pide permiso antes de cualquier acción saliente riesgosa en todos los modos salvo Acceso completo: abrir una URL no vista o una URL con texto del espacio de trabajo, buscar con texto del espacio de trabajo, consultar una dirección conocida con texto privado añadido, escribir o subir texto privado en un navegador, invocar un plugin con red o una herramienta MCP con texto privado, conectar un comando a un host nuevo, escribir memoria fuera de la carpeta del Orb o copiar texto a un archivo visible para más miembros en un espacio sincronizado.',
					'La detección de texto privado normaliza las cadenas con NFKC, convierte a minúsculas y colapsa espacios y puntuación; además revisa tokens tras decodificar percent, base64, base64url, hex y punycode. Cualquier tramo compartido de 12 o más caracteres normalizados (o tokens opacos base64 o hex de 24 caracteres ausentes del texto de confianza) abre la hoja de aprobación. La hoja resalta las coincidencias, indica el archivo privado de origen, muestra qué contaminó la ejecución y enfoca primero el botón Denegar para que pulsar Escape o hacer clic fuera rechace la llamada.',
				],
				table: {
					headers: [
						'Fuente de contaminación',
						'Qué activa la etiqueta',
						'Qué se pausa después',
					],
					rows: [
						[
							'web',
							'Resultados de búsquedas web y páginas descargadas',
							'URLs no vistas, búsquedas con texto del espacio y consultas o enlaces con texto privado',
						],
						[
							'member',
							'Notas editadas por última vez por otro miembro o archivos compartidos sin autor verificado en tu cuenta',
							'Llamadas salientes, hosts de comandos y escrituras que copian texto a archivos sincronizados con mayor visibilidad',
						],
						[
							'plugin y mcp',
							'Salida devuelta por cualquier herramienta de plugin (incluidos los integrados) o cualquier herramienta MCP',
							'Llamadas de red de plugins o MCP con texto privado en argumentos, URLs no vistas y nuevos hosts de comandos',
						],
						[
							'command',
							'Salida de comandos que tocaron la red, corrieron sin sandbox o con Acceso completo, o montaron archivos etiquetados',
							'Primera conexión de un comando a cada host tras la contaminación (salvo hosts preautorizados o índices de paquetes sin texto privado)',
						],
						[
							'download',
							'Archivos escritos por un comando con red o descargados desde el navegador del Orb',
							'Los mismos controles salientes cada vez que una ejecución lee o monta esos archivos descargados',
						],
						[
							'browser',
							'Instantáneas, capturas de pantalla y texto de página leídos con las herramientas del navegador',
							'Escritura, rellenado, selección o carga con texto del espacio, y navegación a URLs no vistas o contaminadas',
						],
					],
				},
				diagram: {
					src: '/blog/diagrams/taint-tracking-flow-es.webp',
					alt: 'Diagrama de flujo que muestra una página web con inyección de prompts intentando exfiltrar texto de Notes/Secret.md mediante web_search y al núcleo de Noura pausando la llamada antes de salir del equipo',
					caption:
						'Cuando una ejecución lee notas privadas y contenido web no confiable, el núcleo busca coincidencias de 12 o más caracteres normalizados en llamadas salientes y se pausa antes de enviar paquetes.',
					width: 1840,
					height: 880,
				},
			},
			{
				id: 'os-sandbox-and-egress-proxy',
				heading: 'Aislamiento de comandos, copias temporales y proxy de salida',
				paragraphs: [
					'El seguimiento de contaminación vigila los argumentos de herramientas dentro del bucle de IA, mientras que crates/orb-runtime confina los scripts y programas iniciados mediante noura__run. Por defecto, cada comando corre dentro del sandbox del sistema operativo de mxc-sdk: Seatbelt en macOS, bubblewrap en Linux o contenedores de procesos en Windows. Los comandos aislados pueden leer programas instalados y escribir solo en la carpeta temporal de la ejecución y en una copia preparada de las carpetas del Orb. No pueden leer tu carpeta personal ni los datos de aplicación de Noura. En plataformas sin sandbox disponible, cada comando pide permiso mostrando la línea completa.',
					'Los comandos nunca modifican de forma directa tu carpeta activa. Escriben en una copia con escritura diferida limitada a la lista writes del Orb. Al terminar, Noura aplica los cambios mediante las mismas escrituras atómicas con comprobación de revisión y la misma lista de bloqueo que usan las herramientas de archivos (bloqueando enlaces simbólicos, enlaces duros, nombres que no sean UTF-8, AGENTS.md, .agents, .noura y archivos de Orbs). Si editaste un archivo mientras el comando corría, Noura conserva tu versión y guarda la salida del comando al lado como copia de conflicto.',
					'Todo el tráfico de red de un comando aislado o del navegador de un Orb pasa por un proxy local de salida en crates/local-core. Cada comando recibe su propio puerto local en loopback activo solo mientras dura el comando, con un límite de 256 conexiones abiertas por ejecución. El proxy solo permite los hosts de la lista network del Orb, los permisos aprobados durante la ejecución y los índices de paquetes PyPI y npm. Resuelve el DNS tras verificar el host, bloquea direcciones de loopback, privadas, link-local, CGNAT y metadatos en la nube en cada resolución y redirección, y marca la salida del comando como no confiable si llegó a usar la red.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Vista de carpetas en Noura mostrando archivos Markdown simples protegidos por permisos por carpeta',
					caption:
						'Los Orbs leen y escriben solo dentro de los límites verificados del espacio de trabajo, mientras que los comandos aislados devuelven cambios con guardados atómicos verificados.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'grants-undo-and-budgets',
				heading: 'Permisos firmados, deshacer local y límites estrictos',
				paragraphs: [
					'Cada Orb declara sus herramientas, carpetas, hosts de red y disparadores en su archivo, y uno de tus dispositivos firma un permiso (grant) en .noura/grants/. Cada dispositivo que ejecuta el Orb verifica esa firma contra la cadena de dispositivos de tu cuenta y conserva el permiso aceptado más reciente para que un archivo borrado o restaurado no reactive permisos viejos. Si un plugin o una sincronización amplía lo que pide el Orb, la ejecución se pausa para revisión antes del siguiente paso. Solo los controles propios de Noura firman una ampliación de forma automática.',
					'Cada cambio de archivo hecho por una ejecución puede revertirse de forma local. Antes de tocar un archivo, Noura copia los bytes reemplazados en .noura/undo, una carpeta local que nunca se sincroniza y permanece cerrada a plugins, herramientas del modelo y al servidor MCP. Al hacer clic en Deshacer ejecución, se restauran los cambios del más reciente al más antiguo y se deja intacto cualquier archivo que hayas modificado después. Las carpetas de deshacer caducan 30 días después de su última copia, o se eliminan de la más antigua a la más reciente al superar los 500 MB.',
					'Los límites estrictos frenan bucles descontrolados aunque ninguna llamada aislada parezca sospechosa. Toda ejecución se pausa y espera tu confirmación tras 50 respuestas, 30 minutos de trabajo (2 horas si la inició un disparador), 2,000,000 de tokens leídos, 200,000 tokens escritos o 3 rechazos seguidos. Pulsar Continuar otorga un nuevo ciclo de presupuesto. Si quieres frenar todo de inmediato, Detener todos los Orbs revoca todos los permisos del espacio de trabajo.',
				],
			},
			{
				id: 'honest-limits',
				heading: 'Qué no resuelve el seguimiento de contaminación',
				paragraphs: [
					'Estas capas reducen el riesgo de exfiltración, pero no resuelven la inyección de prompts por completo.',
					'Una ejecución que todavía no leyó contenido no confiable no lleva etiqueta de contaminación. Si ya existe texto hostil dentro de una nota escrita en tu propio dispositivo y desvía al modelo, la ejecución todavía puede colocar texto de tus notas en una búsqueda o en una URL.',
					'La coincidencia de texto del espacio también es una heurística sobre texto plano. Un secreto dividido en fragmentos menores de 12 caracteres normalizados en llamadas separadas, o codificado en un formato que el decodificador no despliega, puede pasar el filtro. Si el texto de otro miembro sobrevive en una edición posterior que guardas tú, el archivo vuelve a contar como tuyo y pierde la etiqueta member.',
					'Cualquier persona con permiso de escritura en un espacio puede editar las instrucciones de un Orb (aunque sin ampliar su permiso firmado sin revisión). Activar Acceso completo desactiva el sandbox, el proxy de salida, las copias de deshacer y las hojas de contaminación, preguntando solo antes de gastar dinero. Mantén el modo Preguntar activo en carpetas sensibles y deja desactivado Acceso completo salvo que realmente quieras ejecutar comandos como tu usuario del sistema.',
				],
			},
		],
		takeaways: [
			'La seguridad vive en el núcleo de Noura y supera una batería de más de 80 ataques frente a un modelo simulado que obedece cualquier inyección.',
			'El seguimiento de contaminación bajo la Regla de dos etiqueta siete fuentes no confiables (web, member, plugin, mcp, command, download, browser) y pausa salidas con 12 o más caracteres normalizados coincidentes.',
			'Los permisos firmados en .noura/grants/, los sandboxes del sistema con proxy por comando, las copias .noura/undo, los límites estrictos y Detener todos los Orbs acotan lo que puede tocar una ejecución comprometida.',
		],
		relatedLinks: [
			{ label: 'Explorar Orbs', href: '/es/product/orbs/' },
			{ label: 'Explorar el chat con IA', href: '/es/product/ai/' },
			{ label: 'Leer sobre privacidad', href: '/es/solutions/privacy/' },
		],
		faqs: [
			{
				question: '¿La Regla de dos evita por completo la inyección de prompts?',
				answer:
					'No. Bloquea rutas de exfiltración una vez que la ejecución lee contenido no confiable y reduce el alcance del daño con sandboxes y permisos firmados. Las instrucciones hostiles dentro de tus propias notas sin contaminar o los secretos partidos en fragmentos menores de 12 caracteres normalizados aún pueden evadir las heurísticas.',
			},
			{
				question: '¿Qué pasa si alguien edita el archivo de un Orb para pedir más permisos?',
				answer:
					'Noura compara el archivo del Orb con su permiso firmado en .noura/grants/ antes de cada ejecución y antes de cada paso. Cualquier ampliación de herramientas, carpetas, hosts, conectores o disparadores pausa el Orb para revisión hasta que apruebes y firmes un nuevo permiso.',
			},
			{
				question: '¿Un comando aislado puede leer mi carpeta personal o acceder a IPs privadas?',
				answer:
					'No. Por defecto, los comandos corren bajo Seatbelt en macOS, bubblewrap en Linux o contenedores de procesos en Windows con acceso solo a programas instalados, a la carpeta temporal de ejecución y a una copia preparada de las carpetas del Orb. Todo tráfico de red sale por un proxy local que bloquea loopback, direcciones privadas, link-local, CGNAT y metadatos en la nube.',
			},
			{
				question: '¿Cuánto tiempo se guardan las copias locales de deshacer y pueden leerlas los plugins?',
				answer:
					'Noura guarda los bytes originales en .noura/undo antes de que una ejecución modifique archivos. Esas carpetas nunca se sincronizan y permanecen bloqueadas para plugins, herramientas del modelo y el servidor MCP. Se eliminan 30 días después de su última copia, o de la más antigua a la más reciente al superar los 500 MB.',
			},
		],
	},
};
