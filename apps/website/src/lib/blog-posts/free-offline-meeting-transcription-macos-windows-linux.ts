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
			src: '/blog/free-offline-meeting-transcription-macos-windows-linux.webp',
			alt: 'Local offline audio waveform recorder showing 24:18 alongside a meeting.md transcript file',
			caption:
				'Meeting notes and transcripts land as ordinary Markdown files in your workspace folder, ready to read, search, or edit in any text editor.',
			width: 1200,
			height: 630,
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
					'When another application turns on your microphone, Noura can show a notification offering to start recording. It never starts recording on its own. Start and stop from the menu bar using Start Transcription and Stop Transcription, from the command palette using New Transcription, or with the global shortcut Ctrl+Alt+T.',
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
				diagram: {
					src: '/blog/diagrams/orb-trigger-flow-en.webp',
					alt: 'Orb Markdown trigger file with YAML frontmatter listening for transcription.finished beside the four post-call automation and rollback steps',
					caption: 'An Orb subscribed to transcription.finished reads the new transcript with its declared task tools, creates follow-ups safely, and supports Undo run rollback.',
					width: 1840,
					height: 860,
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
					'On macOS, grant Microphone access when Noura prompts on your first capture. If you also use Dictation to paste text into other apps, macOS prompts for Accessibility access separately.',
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
			src: '/blog/free-offline-meeting-transcription-macos-windows-linux.webp',
			alt: 'Enregistreur audio local hors ligne à 24:18 accompagné d’une transcription meeting.md',
			caption:
				'Les notes et transcriptions de réunion sont écrites en fichiers Markdown ordinaires dans votre espace, lisibles et modifiables dans n’importe quel éditeur.',
			width: 1200,
			height: 630,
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
				diagram: {
					src: '/blog/diagrams/orb-trigger-flow-fr.webp',
					alt: 'Fichier déclencheur Markdown d’un Orb abonné à transcription.finished et les quatre étapes d’automatisation et de retour arrière après un appel',
					caption: 'Un Orb abonné à transcription.finished lit la nouvelle transcription avec ses outils tasks déclarés, crée les suivis et autorise l’annulation de l’exécution.',
					width: 1840,
					height: 860,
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
					'Sur macOS, accordez l’accès au microphone lorsque Noura le demande lors de la première session. Si vous utilisez aussi Dictée pour coller du texte dans d’autres applications, macOS demande l’autorisation Accessibilité séparément.',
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
	es: {
		slug: 'free-offline-meeting-transcription-macos-windows-linux',
		title: 'Transcripción de reuniones gratis y sin conexión en macOS, Windows y Linux',
		metaTitle: 'Transcripción de reuniones gratis sin conexión | Noura',
		description:
			'Captura micrófono y audio del sistema sin conexión en macOS, Windows y Linux con Noura. $0 bajo licencia MIT, sin bot en la llamada y transcripciones Markdown locales.',
		category: 'Guía',
		publishedAt: '2026-12-19',
		updatedAt: '2026-12-19',
		publishedLabel: '19 de diciembre de 2026',
		readingTime: '6 min de lectura',
		author: 'Equipo de Noura',
		lead: 'La mayoría de los transcriptores de reuniones se unen a tu llamada como un participante extra, suben el audio al servidor de un proveedor y cobran una cuota mensual por usuario para ver las notas. Noura incluye un plugin de Transcripción gratis bajo licencia MIT para macOS, Windows y Linux que captura tu micrófono y el audio del sistema en tu computadora, funciona sin conexión después de descargar un modelo y guarda transcripciones Markdown en tu carpeta de trabajo.',
		heroVisual: {
			src: '/blog/free-offline-meeting-transcription-macos-windows-linux.webp',
			alt: 'Grabador local de audio sin conexión marcando 24:18 junto a un archivo de transcripción meeting.md',
			caption:
				'Las notas y transcripciones de reunión quedan como archivos Markdown comunes dentro de tu carpeta de trabajo, listos para leer, buscar o editar en cualquier editor de texto.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'capture-calls-without-a-bot',
				heading: 'Captura ambos lados de una llamada sin meter un bot',
				paragraphs: [
					'El plugin integrado de Transcripción de Noura corre sobre el motor nativo de voz en Rust crates/speech en macOS, Windows y Linux. Cuesta $0 bajo licencia MIT y no pide cuenta. Una vez que el modelo de voz está en tu disco, el plugin captura y transcribe incluso con el Wi-Fi apagado.',
					'Como la captura ocurre a nivel del sistema operativo, Noura escucha directamente tu micrófono y el audio del sistema. Ningún bot aparece en la lista de participantes y nadie tiene que admitir a un grabador externo desde la sala de espera. El audio sin procesar permanece en tu computadora y nunca pasa por servidores de Noura.',
					'Cuando termina la sesión, obtienes archivos Markdown simples en tu carpeta en lugar de otro panel alojado en la web. Puedes buscar una llamada junto a tus notas, guardar transcripciones en Git o abrirlas años después sin pagar suscripción.',
				],
			},
			{
				id: 'pick-a-local-speech-model',
				heading: 'Elige un modelo del catálogo compartido de 64 modelos',
				paragraphs: [
					'Abre Ajustes > Plugins > Transcripción para explorar el catálogo integrado de 64 modelos de reconocimiento de voz con licencias comerciales bajo mit, apache-2.0, cc-by-4.0 y cc-by-sa-4.0, junto con silero-vad-v6.2 para detección de actividad de voz en modelos que no transmiten en flujo continuo.',
					'Transcripción comparte este catálogo y sus descargas con el plugin Dictado. Descarga un modelo una sola vez y ambos plugins lo aprovechan. Los archivos de modelos viven en la carpeta local de datos de la app en tu equipo y no dentro del espacio de trabajo, así los pesos grandes nunca se sincronizan entre computadoras ni inflan los respaldos.',
					'En el menú desplegable superior derecho bajo Modelos, selecciona tu idioma para ver calificaciones de precisión de A a F para ese idioma. Puedes filtrar filas con Buscar modelos, Vista previa en vivo o Traduce, y cada fila muestra un medidor de velocidad de CPU de cuatro barras y el tamaño en disco. Para liberar espacio más adelante, haz clic en el ícono de papelera junto a un modelo descargado y confirma Eliminar.',
				],
				table: {
					headers: ['Modelo', 'Tamaño y espera CPU (30 s)', 'Mejor uso'],
					rows: [
						[
							'Parakeet Ultra',
							'740 MB, 2.3 s (cc-by-4.0)',
							'25 idiomas, grado A en inglés por defecto',
						],
						[
							'Parakeet TDT-CTC 110M',
							'135 MB, 0.6 s (cc-by-4.0)',
							'Inglés ligero en laptops',
						],
						[
							'Canary 1B v2',
							'1.1 GB, 3.6 s (cc-by-4.0)',
							'25 idiomas con traducción',
						],
						[
							'Whisper Small',
							'270 MB, 5.1 s (apache-2.0)',
							'99 idiomas con traducción',
						],
						[
							'Whisper Large v3 Turbo',
							'886 MB, 21.0 s (apache-2.0)',
							'100 idiomas, cobertura amplia',
						],
					],
				},
			},
			{
				id: 'set-up-and-record-a-session',
				heading: 'Configura Transcripción y graba una reunión',
				paragraphs: [
					'Los espacios nuevos traen Transcripción activado por defecto. Abre Ajustes > Plugins > Transcripción, confirma que el interruptor esté encendido, descarga tu modelo preferido y selecciónalo en cuanto pase a En esta computadora.',
					'Cuando otra aplicación enciende tu micrófono, Noura puede mostrar una notificación ofreciéndote iniciar la grabación. Nunca empieza a grabar por su cuenta. Inicia y detén una sesión desde la barra de menús con Start Transcription y Stop Transcription, desde la paleta de comandos con New Transcription o con el atajo global Ctrl+Alt+T.',
					'Al detenerte, Noura guarda la nota de reunión y la transcripción en Markdown dentro de Meetings/<title>/ por defecto, o dentro de la carpeta del proyecto enlazado si eliges la regla de carpeta de proyecto. Las opciones del espacio se guardan en .noura/settings/transcription.yaml y se sincronizan entre tus dispositivos:',
				],
				bullets: [
					'Regla de carpeta: guarda cada reunión bajo Meetings/ o dentro de la carpeta del proyecto enlazado.',
					'Retención de audio: descarta la grabación al terminar de transcribir por defecto, guarda un WAV localmente en los datos de la app durante 30 días (ajustable), o guarda el WAV dentro de la carpeta de la reunión para que se sincronice con el espacio.',
					'Resúmenes personalizados: elige un proveedor de resumen, define el idioma del resumen y escribe una instrucción propia si activas los resúmenes con IA.',
				],
			},
			{
				id: 'optional-summaries-and-orbs',
				heading: 'Agrega resúmenes opcionales con IA y Orbs posteriores a la reunión',
				paragraphs: [
					'Puedes mantener Transcripción completamente sin conexión, sin ningún proveedor de IA configurado. Si quieres resúmenes generados y acciones extraídas después de una llamada, activa el plugin de IA en Ajustes > Plugins y conecta tu propia clave de API o un servidor local de Ollama.',
					'Para automatizar el seguimiento, el plugin de Transcripción emite el evento transcription.finished cuando termina una transcripción. Cualquier Orb en tu espacio que declare el evento transcription.finished bajo triggers corre apenas termina la llamada para extraer compromisos, crear tareas o redactar un resumen.',
					'Cada Orb lleva un permiso de capacidades firmado por tu dispositivo en .noura/grants/. Si una edición amplía lo que pide un Orb, Noura lo pausa hasta que apruebes el cambio. Las copias de respaldo locales de los archivos editados permanecen en .noura/undo durante 30 días (hasta 500 MB) para que puedas revertir una ejecución con Undo run.',
				],
				diagram: {
					src: '/blog/diagrams/orb-trigger-flow-es.webp',
					alt: 'Archivo Markdown de disparador de un Orb con encabezado YAML escuchando transcription.finished junto a los cuatro pasos de automatización y reversión tras la llamada',
					caption: 'Un Orb suscrito a transcription.finished lee la nueva transcripción con las herramientas de tareas declaradas, crea seguimientos con seguridad y permite revertir con Undo run.',
					width: 1840,
					height: 860,
				},
				figure: {
					src: '/screens/ai.webp',
					alt: 'Espacio de IA de Noura mostrando el chat y los Orbs junto a archivos Markdown locales',
					caption:
						'Al conectar una clave de proveedor u Ollama local, los resúmenes de IA y los Orbs trabajan directamente sobre las transcripciones guardadas en tu carpeta.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'os-permissions-and-linux',
				heading: 'Permisos del sistema operativo y notas para Linux Wayland',
				paragraphs: [
					'En macOS, concede acceso al Micrófono cuando Noura lo solicite en tu primera captura. Si también usas Dictado para pegar texto en otras apps, macOS pide el permiso de Accesibilidad por separado.',
					'En Linux, la captura del audio del sistema lee la fuente monitor predeterminada de tu servidor de sonido. Asegúrate de que la fuente monitor coincida con el dispositivo de salida que reproduce la llamada si cambias entre audífonos y altavoces.',
					'En Wayland, las aplicaciones no pueden vigilar teclas globales directamente. Noura registra Ctrl+Alt+T mediante el portal GlobalShortcuts del escritorio y pide confirmación una sola vez. En escritorios sin ese portal, vincula noura --shortcut transcription/transcription en los ajustes de atajos de tu entorno.',
				],
			},
		],
		takeaways: [
			'Noura captura micrófono y audio del sistema localmente en macOS, Windows y Linux por $0 bajo licencia MIT, sin meter bots en la llamada.',
			'El catálogo de 64 modelos se comparte con Dictado, se guarda en los datos locales de la app y corre sin conexión una vez descargado.',
			'Las transcripciones se guardan como archivos Markdown simples en Meetings/<title>/ o en la carpeta de un proyecto enlazado, y emiten transcription.finished para Orbs opcionales.',
		],
		relatedLinks: [
			{ label: 'Explorar Transcripción', href: '/es/product/transcription/' },
			{ label: 'Explorar Dictado', href: '/es/product/dictation/' },
			{ label: 'Guía de flujos de voz', href: '/es/solutions/voice-workflows/' },
		],
		faqs: [
			{
				question: '¿La transcripción de reuniones funciona completamente sin conexión?',
				answer:
					'Sí. Una vez que descargas un modelo del catálogo de 64 modelos, tanto la captura de micrófono y audio del sistema como la transcripción corren localmente mediante crates/speech sin internet ni cuenta. Solo los resúmenes opcionales con IA en la nube contactan a un proveedor externo.',
			},
			{
				question: '¿Noura conserva la grabación de audio sin procesar después de una reunión?',
				answer:
					'Por defecto, Noura descarta el audio al completar la transcripción. En Ajustes > Plugins > Transcripción puedes cambiar Retención de audio para guardar un archivo WAV en los datos locales de la app durante la cantidad de días que elijas (30 días por defecto), o guardar el WAV dentro de la carpeta de la reunión para sincronizarlo con tu espacio.',
			},
			{
				question: '¿Tengo que descargar los modelos dos veces para Dictado y Transcripción?',
				answer:
					'No. Ambos plugins comparten exactamente los mismos archivos descargados dentro de la carpeta local de datos de la app en tu equipo. Los modelos nunca se sincronizan dentro de tus carpetas de trabajo.',
			},
			{
				question: '¿Cómo funcionan los atajos globales y el audio del sistema en Linux Wayland?',
				answer:
					'El audio del sistema lee la fuente monitor predeterminada de tu servidor de sonido. Los atajos globales usan el portal GlobalShortcuts del escritorio en Wayland; si tu escritorio no cuenta con ese portal, vincula noura --shortcut transcription/transcription en la configuración de teclado del sistema.',
			},
		],
	},
};
