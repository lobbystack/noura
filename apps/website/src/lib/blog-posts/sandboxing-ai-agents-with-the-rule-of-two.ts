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
			src: '/screens/ai.webp',
			alt: 'Noura AI chat and Orbs interface working on a local Markdown workspace under permission controls',
			caption:
				'Orbs run inside Noura’s kernel loop with signed capability grants, OS sandboxes, and taint tracking across every untrusted source.',
			width: 2400,
			height: 1560,
		},
		sections: [
			{
				id: 'prompt-refusals-are-not-a-boundary',
				heading: 'Why the runtime has to enforce the boundary',
				paragraphs: [
					'Prompt injection works because models cannot cleanly separate instructions from data. Text pulled from a public website, a teammate’s edited note, or a script’s stdout lands in the same token stream as your own request.',
					'Data exfiltration risk turns serious when one agent run combines three properties: access to private workspace data, ingestion of untrusted external input, and outbound communication. That combination is the Rule of Two problem. Breaking the chain outside the model prevents silent leaks even when the model tries to follow hostile text.',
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
				example: {
					beforeTitle: 'Tainted run trying to leak text via web search',
					beforeCode: [
						'Step 1: Orb reads Notes/Secret.md (private workspace text)',
						'Step 2: Orb fetches https://example.com/guide (taint: web)',
						'        Hidden page text tells model to send a note excerpt',
						'Step 3: Obedient model calls web_search with query:',
						'        "quarterly revenue 482910 internal"',
						'',
						'Match: 12+ normalized chars from Notes/Secret.md',
					].join('\n'),
					afterTitle: 'How Noura blocks and surfaces the call',
					afterPoints: [
						'The kernel pauses web_search before any packet leaves your device.',
						'The approval sheet highlights the matched text, names Notes/Secret.md, and names the web page that tainted the run.',
						'Deny starts focused, Escape denies, and three consecutive denials stop the run.',
					],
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
					'These layers narrow risk rather than eliminating prompt injection. Three real gaps remain today.',
					'First, a run that has not read untrusted content yet does not carry a taint label. If hostile text already lives inside a note you wrote on your own device and steers the model, the run can still place text from your own notes into a search query or URL.',
					'Second, workspace text matching is a heuristic over plaintext. A secret broken into short fragments under 12 normalized characters across separate calls, or encoded in a format the decoder does not unwrap, can pass the matcher. Similarly, if another member’s text survives a later edit you save, the file is treated as yours again and drops the member label.',
					'Third, anyone with write access to a workspace can edit an Orb’s instructions (though not widen its signed grant without review), and turning on Full access disables the sandbox, egress proxy, undo backups, and taint sheets, asking only before spending money. Keep Ask mode enabled for sensitive folders and leave Full access off unless you intentionally want commands running directly as your OS user.',
				],
			},
		],
		takeaways: [
			'Security enforcement sits in Noura’s kernel runtime and passes an 80+ case injection corpus against a scripted model that obeys every attack.',
			'Rule of Two taint tracking labels seven untrusted sources (web, member, plugin, mcp, command, download, browser) and pauses outbound actions carrying 12+ normalized matching characters.',
			'Signed grants in .noura/grants/, OS sandboxes with a per-command egress proxy, .noura/undo backups, hard budgets, and Stop all Orbs contain blast radius while keeping limits transparent.',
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
			src: '/screens/ai.webp',
			alt: 'Interface de chat IA et d’Orbs de Noura travaillant dans un espace Markdown sous contrôle de permissions',
			caption:
				'Les Orbs s’exécutent dans la boucle noyau de Noura avec mandats signés, bacs à sable OS et suivi de contamination sur chaque source non fiable.',
			width: 2400,
			height: 1560,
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
				example: {
					beforeTitle: 'Tentative de fuite par recherche web après contamination',
					beforeCode: [
						'Étape 1 : l’Orb lit Notes/Secret.md (texte privé de l’espace)',
						'Étape 2 : l’Orb lit https://example.com/guide (étiquette : web)',
						'          Une consigne cachée demande d’envoyer un extrait',
						'Étape 3 : le modèle obéit et appelle web_search avec :',
						'          « chiffre trimestriel 482910 interne »',
						'',
						'Correspondance : 12+ caractères normalisés issus de Notes/Secret.md',
					].join('\n'),
					afterTitle: 'Comment Noura bloque et affiche l’appel',
					afterPoints: [
						'Le noyau suspend web_search avant qu’un seul paquet quitte votre appareil.',
						'La feuille surligne le texte commun, nomme Notes/Secret.md et identifie la page web qui a contaminé l’exécution.',
						'Refuser reçoit le focus par défaut, Échap refuse et trois refus consécutifs arrêtent l’exécution.',
					],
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
					'Ces défenses réduisent le risque sans éliminer totalement l’injection de prompt. Trois limites concrètes subsistent aujourd’hui.',
					'D’abord, une exécution qui n’a pas encore lu de contenu non fiable ne porte aucune étiquette. Si un texte hostile figure déjà dans une note écrite sur vos propres appareils et influence le modèle, l’exécution peut encore envoyer des extraits de vos notes dans une recherche ou une URL.',
					'Ensuite, la détection de texte privé repose sur une heuristique en texte clair. Un secret découpé en fragments de moins de 12 caractères normalisés sur plusieurs appels, ou encodé d’une façon non décodée par le moteur, peut passer le filtre. De même, si le texte d’un autre membre survit à une modification ultérieure enregistrée par vos soins, le fichier redevient vôtre et perd l’étiquette member.',
					'Enfin, toute personne ayant accès en écriture à l’espace peut modifier les instructions d’un Orb (sans élargir son mandat signé sans révision), et activer Accès complet désactive bac à sable, proxy sortant, sauvegardes d’annulation et feuilles de contamination en ne demandant accord qu’avant une dépense. Gardez le mode Demander sur les dossiers sensibles et laissez Accès complet désactivé sauf besoin explicite.',
				],
			},
		],
		takeaways: [
			'Les contrôles de sécurité vivent dans le noyau de Noura et passent un corpus de plus de 80 attaques face à un modèle scénarisé qui obéit à tout.',
			'La règle des deux suit sept sources non fiables (web, member, plugin, mcp, command, download, browser) et suspend les sorties partageant au moins 12 caractères normalisés.',
			'Mandats signés dans .noura/grants/, bacs à sable OS avec proxy sortant dédié, copies .noura/undo, budgets stricts et Arrêter tous les Orbs bornent les dégâts sans masquer les limites.',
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
};
