import type { BlogPost } from '$lib/blog-posts';
import type { Locale } from '$lib/i18n';

export const post: Record<Locale, BlogPost> = {
	en: {
		slug: 'free-offline-meeting-transcription-macos-windows-linux',
		title: 'Free offline meeting transcription on macOS, Windows, and Linux',
		metaTitle: 'Free offline meeting transcription on desktop | Noura',
		description:
			'Capture microphone and system audio offline on macOS, Windows, and Linux with Noura. $0 under MIT, no meeting bot, and Markdown transcripts saved locally.',
		category: 'Guide',
		publishedAt: '2026-12-19',
		updatedAt: '2026-12-19',
		publishedLabel: 'December 19, 2026',
		readingTime: '6 min read',
		author: 'Noura Team',
		lead: 'Most meeting transcribers join your call as an extra participant, upload the audio to a vendor server, and lock transcripts behind a monthly seat fee. Noura includes a free, MIT-licensed Transcription plugin on macOS, Windows, and Linux that captures your microphone and system audio on your computer, works offline after a model download, and writes Markdown transcripts into your workspace folder.',
		heroVisual: {
			src: '/screens/files.webp',
			alt: 'Noura desktop app showing workspace folders and plain Markdown notes beside the file tree',
			caption:
				'Meeting notes and transcripts land as ordinary Markdown files in your workspace folder, ready to read, search, or edit in any text editor.',
			width: 2400,
			height: 1560,
		},
		sections: [
			{
				id: 'capture-calls-without-a-bot',
				heading: 'Capture both sides of a call without a bot',
				paragraphs: [
					'Noura’s built-in Transcription plugin runs through the native Rust speech engine in crates/speech on macOS, Windows, and Linux. It costs $0 under the MIT license and needs no account. Once a speech model is on your disk, the plugin captures and transcribes with Wi-Fi turned off.',
					'Because capture happens at the operating system level, Noura listens to both your microphone and your system audio directly. No bot enters the participant list, and nobody has to approve an outside recorder in the waiting room. Raw audio stays on your computer and never passes through Noura servers.',
					'When the session ends, you get plain Markdown files in your workspace folder instead of another hosted dashboard. You can search a call alongside your notes, commit transcripts to Git, or open them years later without a subscription.',
				],
			},
			{
				id: 'pick-a-local-speech-model',
				heading: 'Pick a model from the shared 64-model catalog',
				paragraphs: [
					'Open Settings > Plugins > Transcription to browse the bundled catalog of 64 commercially licensed speech recognition models under mit, apache-2.0, cc-by-4.0, and cc-by-sa-4.0, plus silero-vad-v6.2 for voice activity detection on non-streaming models.',
					'Transcription shares this catalog and its downloads with the Dictation plugin. Download a model once and both plugins use it. Model files live in your device’s local app data folder rather than inside the workspace, so large weights never sync between computers or inflate backups.',
					'In the top right dropdown under Models, select your language to see A through F accuracy grades for that language. You can filter rows with Search models, Live preview, or Translates, and each row shows a four-bar CPU speed meter and disk size. To free space later, click the trash icon beside a downloaded model and confirm Delete.',
				],
				table: {
					headers: ['Model', 'Size and CPU wait (30s)', 'Best for'],
					rows: [
						[
							'Parakeet Ultra',
							'740 MB, 2.3s (cc-by-4.0)',
							'25 languages, Grade A English default',
						],
						[
							'Parakeet TDT-CTC 110M',
							'135 MB, 0.6s (cc-by-4.0)',
							'Lightweight English on laptops',
						],
						[
							'Canary 1B v2',
							'1.1 GB, 3.6s (cc-by-4.0)',
							'25 languages with translation',
						],
						[
							'Whisper Small',
							'270 MB, 5.1s (apache-2.0)',
							'99 languages with translation',
						],
						[
							'Whisper Large v3 Turbo',
							'886 MB, 21.0s (apache-2.0)',
							'100 languages broad coverage',
						],
					],
				},
			},
			{
				id: 'set-up-and-record-a-session',
				heading: 'Set up Transcription and capture a meeting',
				paragraphs: [
					'New workspaces enable Transcription by default. Open Settings > Plugins > Transcription, confirm the toggle is on, download your preferred model, and select it once it moves under On this computer.',
					'When another application turns on your microphone, Noura can show a notification offering to start recording. It never starts recording on its own, so you stay in control of every session. Start and stop from the menu bar using Start Transcription and Stop Transcription, from the command palette using New Transcription, or with the global shortcut Ctrl+Alt+T.',
					'After you stop, Noura writes a Markdown meeting note and transcript under Meetings/<title>/ by default, or inside the linked project’s folder if you select the project folder rule. Workspace options save to .noura/settings/transcription.yaml and sync across your devices:',
				],
				bullets: [
					'Folder rule: save every meeting under Meetings/ or inside the linked project’s folder.',
					'Audio retention: drop the recording after transcription by default, keep a WAV locally in app data for 30 days (adjustable), or keep the WAV inside the meeting folder so it syncs with the workspace.',
					'Custom summaries: pick a summary provider, override the summary language, and supply a summary prompt if you turn on AI summaries.',
				],
			},
			{
				id: 'optional-summaries-and-orbs',
				heading: 'Add optional AI summaries and post-meeting Orbs',
				paragraphs: [
					'You can keep Transcription completely offline with no AI provider configured. If you want generated summaries and extracted action items after a call, enable the AI plugin under Settings > Plugins and connect either your own provider API key or a local Ollama server.',
					'For automated follow-ups, the Transcription plugin emits the transcription.finished event when a transcript completes. Any Orb in your workspace that declares event transcription.finished under triggers runs right after the call to extract commitments, create tasks, or draft a brief.',
					'Each Orb carries a capability grant signed by your device under .noura/grants/. If an edit expands what an Orb asks to do, Noura pauses it until you approve the change. Local backups of edited files stay in .noura/undo for 30 days (up to 500 MB) so you can revert a run with Undo run.',
				],
				example: {
					beforeTitle: 'Orb trigger file (Orbs/<title>/<title>.md)',
					beforeCode: [
						'---',
						'id: orb_01jd8x3k9q2m7v4c6b1n0p5r8t',
						'type: orb',
						'tools:',
						'  - tasks__list',
						'  - tasks__create',
						'approval: auto',
						'triggers:',
						'  - event transcription.finished',
						'---',
						'Turn meetings into follow-ups. When a transcription ends, create a task for each commitment.',
					].join('\n'),
					afterTitle: 'What happens when a call ends',
					afterPoints: [
						'Transcription writes the Markdown note and transcript, then emits transcription.finished.',
						'The Orb wakes up with its declared tasks tools and reads the new transcript.',
						'Auto mode runs reads and reversible task creation automatically, pausing on deletes or external calls.',
						'Undo run restores files that have not changed since, if you want to roll back the follow-up pass.',
					],
				},
				figure: {
					src: '/screens/ai.webp',
					alt: 'Noura AI workspace showing chat and Orbs alongside local Markdown files',
					caption:
						'When you connect a provider key or local Ollama, AI summaries and Orbs run against the same meeting transcripts inside your folder.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'os-permissions-and-linux',
				heading: 'Operating system permissions and Linux Wayland notes',
				paragraphs: [
					'Capturing microphone and system audio needs OS permission on desktop. On macOS, grant Microphone access when Noura prompts on your first capture. If you also use Dictation to paste text into other apps, macOS prompts for Accessibility access separately.',
					'On Linux, system audio capture reads from your sound server’s default monitor source. Make sure the monitor source matches the output device carrying your call audio if you switch between headphones and speakers.',
					'Under Wayland, apps cannot monitor global keys directly. Noura registers Ctrl+Alt+T through the desktop’s GlobalShortcuts portal and asks once to confirm. On desktops without that portal, bind noura --shortcut transcription/transcription inside your desktop shortcut settings.',
				],
			},
		],
		takeaways: [
			'Noura captures microphone and system audio locally on macOS, Windows, and Linux at $0 under the MIT license, with no bot in the call.',
			'The 64-model catalog is shared with Dictation, stored in local app data, and runs offline once downloaded.',
			'Transcripts save as plain Markdown files under Meetings/<title>/ or a linked project folder, and emit transcription.finished for optional Orbs.',
		],
		relatedLinks: [
			{ label: 'Explore Transcription', href: '/product/transcription/' },
			{ label: 'Explore Dictation', href: '/product/dictation/' },
			{ label: 'Voice setups guide', href: '/solutions/voice-workflows/' },
		],
		faqs: [
			{
				question: 'Does meeting transcription work completely offline?',
				answer:
					'Yes. Once you download a model from the 64-model catalog, both microphone and system audio capture and transcription run locally through crates/speech with no internet connection or account required. Only optional cloud AI summaries contact an external provider.',
			},
			{
				question: 'Does Noura keep the raw audio recording after a meeting?',
				answer:
					'By default, Noura drops the audio after transcription completes. In Settings > Plugins > Transcription, you can switch Audio retention to keep a WAV file in local app data for a chosen number of days (30 days by default), or store the WAV inside the meeting folder so it syncs with your workspace.',
			},
			{
				question: 'Do I have to download models twice for Dictation and Transcription?',
				answer:
					'No. Both plugins share the same downloaded files inside your device’s local app data folder. Models never sync into workspace folders.',
			},
			{
				question: 'How do global shortcuts and system audio work on Linux Wayland?',
				answer:
					'System audio reads from your sound server’s default monitor source. Global shortcuts use the desktop GlobalShortcuts portal on Wayland; if your desktop lacks that portal, bind noura --shortcut transcription/transcription in your system keyboard settings.',
			},
		],
	},
	fr: {
		slug: 'free-offline-meeting-transcription-macos-windows-linux',
		title:
			'Transcription de réunions hors ligne et gratuite sur macOS, Windows et Linux',
		metaTitle: 'Transcription de réunions hors ligne | Noura',
		description:
			'Transcrivez microphone et audio système hors ligne sur macOS, Windows et Linux avec Noura. Gratuit sous MIT, sans bot et sauvegardé en Markdown local.',
		category: 'Guide',
		publishedAt: '2026-12-19',
		updatedAt: '2026-12-19',
		publishedLabel: '19 décembre 2026',
		readingTime: '6 min de lecture',
		author: 'L’équipe Noura',
		lead: 'La plupart des outils de transcription rejoignent votre appel comme un participant de plus, envoient le son vers un serveur tiers et bloquent vos notes derrière un abonnement mensuel. Noura intègre une extension Transcription gratuite sous licence MIT sur macOS, Windows et Linux qui capte le microphone et l’audio système en local, fonctionne hors ligne après téléchargement d’un modèle et range vos transcriptions en Markdown dans votre dossier.',
		heroVisual: {
			src: '/screens/files.webp',
			alt: 'Application de bureau Noura affichant des dossiers et des notes Markdown ordinaires',
			caption:
				'Les notes et transcriptions de réunion sont écrites en fichiers Markdown ordinaires dans votre espace, lisibles et modifiables dans n’importe quel éditeur.',
			width: 2400,
			height: 1560,
		},
		sections: [
			{
				id: 'capture-calls-without-a-bot',
				heading: 'Capter les deux voix d’un appel sans bot',
				paragraphs: [
					'L’extension intégrée Transcription passe par le moteur vocal natif en Rust crates/speech sur macOS, Windows et Linux. Elle coûte 0 $ sous licence MIT et ne demande aucun compte. Une fois le modèle présent sur votre disque, l’enregistrement audio et la transcription fonctionnent même hors connexion.',
					'Comme la capture s’effectue au niveau du système d’exploitation, Noura capte directement votre microphone et l’audio système. Aucun bot n’apparaît dans la liste des participants et personne n’a besoin d’accepter un invité externe. L’audio brut reste sur votre ordinateur et ne transite jamais par les serveurs de Noura.',
					'À la fin de la séance, vous obtenez de vrais fichiers Markdown dans votre dossier plutôt qu’un tableau de bord hébergé. Vous pouvez les retrouver dans la recherche, les suivre dans Git ou les relire des années plus tard sans payer d’abonnement.',
				],
			},
			{
				id: 'pick-a-local-speech-model',
				heading: 'Choisir un modèle dans le catalogue partagé de 64 modèles',
				paragraphs: [
					'Ouvrez Réglages > Extensions > Transcription pour parcourir le catalogue intégré de 64 modèles de reconnaissance vocale sous licences commerciales (mit, apache-2.0, cc-by-4.0 et cc-by-sa-4.0), accompagné de silero-vad-v6.2 pour la détection d’activité vocale sur les modèles sans diffusion en continu.',
					'Transcription partage ce catalogue et ses téléchargements avec l’extension Dictée. Téléchargez un modèle une seule fois pour l’utiliser dans les deux extensions. Les fichiers de modèles restent dans le dossier local de données de l’application sur votre appareil et ne sont jamais synchronisés avec vos espaces de travail.',
					'Dans la liste déroulante en haut à droite sous Modèles, choisissez votre langue pour afficher des notes de précision de A à F. Filtrez la liste avec Rechercher des modèles, Aperçu en direct ou Traduit. Chaque ligne indique une jauge de vitesse CPU sur quatre barres ainsi que la taille disque. Pour libérer de l’espace, cliquez sur la corbeille à côté d’un modèle et confirmez Supprimer.',
				],
				table: {
					headers: ['Modèle', 'Taille et attente CPU (30 s)', 'Idéal pour'],
					rows: [
						[
							'Parakeet Ultra',
							'740 Mo, 2,3 s (cc-by-4.0)',
							'25 langues, note A en anglais par défaut',
						],
						[
							'Parakeet TDT-CTC 110M',
							'135 Mo, 0,6 s (cc-by-4.0)',
							'Anglais léger sur ordinateur portable',
						],
						[
							'Canary 1B v2',
							'1,1 Go, 3,6 s (cc-by-4.0)',
							'25 langues avec traduction',
						],
						[
							'Whisper Small',
							'270 Mo, 5,1 s (apache-2.0)',
							'99 langues avec traduction',
						],
						[
							'Whisper Large v3 Turbo',
							'886 Mo, 21,0 s (apache-2.0)',
							'100 langues, large couverture',
						],
					],
				},
			},
			{
				id: 'set-up-and-record-a-session',
				heading: 'Configurer Transcription et enregistrer une réunion',
				paragraphs: [
					'Les nouveaux espaces activent Transcription par défaut. Ouvrez Réglages > Extensions > Transcription, vérifiez que l’interrupteur est activé, téléchargez un modèle puis sélectionnez-le dès qu’il apparaît sous Sur cet ordinateur.',
					'Lorsqu’une autre application active votre microphone, Noura peut afficher une notification proposant de démarrer une capture. Il ne lance jamais la capture tout seul. Démarrez et arrêtez une session depuis la barre de menus (Start Transcription / Stop Transcription), depuis la palette de commandes (New Transcription) ou avec le raccourci global Ctrl+Alt+T.',
					'À l’arrêt, Noura crée la note de réunion et sa transcription en Markdown dans Meetings/<title>/ par défaut, ou dans le dossier du projet lié si vous activez la règle de projet. Les réglages d’espace sont enregistrés dans .noura/settings/transcription.yaml et synchronisés entre vos appareils :',
				],
				bullets: [
					'Règle de dossier : ranger chaque réunion sous Meetings/ ou dans le dossier du projet lié.',
					'Conservation de l’audio : supprimer le fichier audio après transcription par défaut, garder un fichier WAV en local pendant 30 jours (modifiable), ou placer le WAV dans le dossier de réunion pour le synchroniser avec l’espace.',
					'Résumés personnalisés : choisir un fournisseur de résumé, imposer la langue de sortie et définir une consigne dédiée si vous activez les résumés IA.',
				],
			},
			{
				id: 'optional-summaries-and-orbs',
				heading: 'Ajouter des résumés en option et des Orbs après réunion',
				paragraphs: [
					'Vous pouvez garder Transcription entièrement hors ligne, sans aucun fournisseur IA configuré. Pour obtenir des résumés et des actions à suivre après un appel, activez l’extension IA dans Réglages > Extensions et branchez votre propre clé API ou un serveur Ollama local.',
					'Pour automatiser la suite d’une réunion, Transcription émet l’événement transcription.finished dès que le texte est prêt. Tout Orb qui déclare event transcription.finished dans sa liste triggers s’exécute aussitôt après l’appel pour relever les engagements, créer des tâches ou préparer un compte rendu.',
					'Chaque Orb possède une autorisation signée par votre appareil sous .noura/grants/. Si une modification élargit ce qu’il demande, Noura le met en pause jusqu’à votre accord. Les sauvegardes locales des fichiers modifiés restent dans .noura/undo pendant 30 jours (jusqu’à 500 Mo) pour annuler un passage avec Annuler l’exécution.',
				],
				example: {
					beforeTitle: 'Déclencheur d’un Orb (Orbs/<title>/<title>.md)',
					beforeCode: [
						'---',
						'id: orb_01jd8x3k9q2m7v4c6b1n0p5r8t',
						'type: orb',
						'tools:',
						'  - tasks__list',
						'  - tasks__create',
						'approval: auto',
						'triggers:',
						'  - event transcription.finished',
						'---',
						'Transforme les réunions en suivis. Quand une transcription se termine, crée une tâche pour chaque engagement.',
					].join('\n'),
					afterTitle: 'Ce qui se passe à la fin de l’appel',
					afterPoints: [
						'Transcription écrit la note Markdown et le texte complet, puis émet transcription.finished.',
						'L’Orb se déclenche avec ses outils tasks déclarés et lit la nouvelle transcription.',
						'Le mode Auto exécute lectures et créations réversibles, et demande validation avant une suppression ou un appel externe.',
						'Le bouton Annuler l’exécution restaure les fichiers qui n’ont pas changé depuis si vous souhaitez revenir en arrière.',
					],
				},
				figure: {
					src: '/screens/ai.webp',
					alt: 'Espace IA de Noura montrant le chat et les Orbs à côté des fichiers Markdown locaux',
					caption:
						'Avec votre clé API ou un modèle Ollama local, résumés et Orbs travaillent directement sur les transcriptions rangées dans votre dossier.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'os-permissions-and-linux',
				heading: 'Permissions système et notes Linux Wayland',
				paragraphs: [
					'La capture du microphone et de l’audio système exige quelques autorisations système. Sur macOS, accordez l’accès au microphone lorsque Noura le demande lors de la première session. Si vous utilisez aussi Dictée pour coller du texte dans d’autres applications, macOS demande l’autorisation Accessibilité séparément.',
					'Sur Linux, la capture de l’audio système lit la source de contrôle (monitor) par défaut de votre serveur de son. Si vous passez d’un casque à des haut-parleurs, vérifiez que cette source suit bien le périphérique de sortie actif.',
					'Sous Wayland, les applications ne peuvent pas écouter les touches globales directement. Noura enregistre Ctrl+Alt+T via le portail GlobalShortcuts du bureau et vous demande confirmation une seule fois. Si votre bureau ne propose pas ce portail, associez la commande noura --shortcut transcription/transcription dans vos réglages de raccourcis clavier.',
				],
			},
		],
		takeaways: [
			'Noura capte le microphone et l’audio système en local sur macOS, Windows et Linux pour 0 $ sous licence MIT, sans bot dans l’appel.',
			'Le catalogue de 64 modèles est partagé avec Dictée, stocké dans les données locales de l’application et fonctionne hors ligne une fois téléchargé.',
			'Les transcriptions sont écrites en Markdown ordinaire dans Meetings/<title>/ ou dans un projet lié, et émettent transcription.finished pour vos Orbs.',
		],
		relatedLinks: [
			{
				label: 'Découvrir Transcription',
				href: '/fr/product/transcription/',
			},
			{ label: 'Découvrir Dictée', href: '/fr/product/dictation/' },
			{ label: 'Guide des usages vocaux', href: '/fr/solutions/voice-workflows/' },
		],
		faqs: [
			{
				question:
					'La transcription de réunions fonctionne-t-elle totalement hors ligne ?',
				answer:
					'Oui. Une fois un modèle téléchargé depuis le catalogue de 64 modèles, la capture du microphone et de l’audio système ainsi que la transcription tournent en local via crates/speech, sans compte ni accès Internet. Seuls les résumés IA infonuagiques optionnels contactent un fournisseur externe.',
			},
			{
				question: 'Noura garde-t-il le fichier audio brut après la réunion ?',
				answer:
					'Par défaut, Noura supprime le fichier audio une fois la transcription terminée. Dans Réglages > Extensions > Transcription, vous pouvez régler la conservation pour garder un fichier WAV en local pendant une durée choisie (30 jours par défaut), ou dans le dossier de la réunion pour le synchroniser.',
			},
			{
				question:
					'Faut-il télécharger les modèles deux fois pour Dictée et Transcription ?',
				answer:
					'Non. Les deux extensions partagent les mêmes fichiers dans le dossier local de données de votre appareil. Les modèles ne sont jamais synchronisés dans vos dossiers de travail.',
			},
			{
				question:
					'Comment fonctionnent les raccourcis globaux et l’audio système sous Linux Wayland ?',
				answer:
					'L’audio système passe par la source monitor par défaut de votre serveur de son. Les raccourcis globaux utilisent le portail GlobalShortcuts sous Wayland ; en son absence, liez noura --shortcut transcription/transcription dans les paramètres de votre bureau.',
			},
		],
	},
};
