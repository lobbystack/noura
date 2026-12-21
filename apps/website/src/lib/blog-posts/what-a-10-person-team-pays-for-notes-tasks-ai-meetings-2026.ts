import type { BlogPost } from '$lib/blog-posts';
import type { Locale } from '$lib/i18n';

export const post: Record<Locale, BlogPost> = {
	en: {
		slug: 'what-a-10-person-team-pays-for-notes-tasks-ai-meetings-2026',
		title:
			'What a 10-person team pays for notes, tasks, AI, and meetings in 2026',
		metaTitle: '10-person team tool costs: notes, tasks & AI (2026)',
		description:
			'Compare 2026 annual pricing for a 10-person team across Notion, ClickUp, Obsidian Sync, and Noura hosted or self-hosted sync, plus AI and mobile caveats.',
		category: 'Pricing',
		publishedAt: '2026-12-19',
		updatedAt: '2026-12-19',
		publishedLabel: 'December 19, 2026',
		readingTime: '6 min read',
		author: 'Noura Team',
		lead: 'Per-seat pricing looks small at $4 to $20 per month until you multiply by ten teammates and twelve months. When a team needs shared notes, tasks, projects, calendar, AI, and meeting transcripts, annual bills climb from $480 for notes alone to $2,400 before extra add-ons. Noura prices hosted sync per workspace owner instead of per invited member, which drops a shared 10-person workspace to $48 or $96 per year, or $0 in software license cost when self-hosted.',
		heroVisual: {
			src: '/blog/what-a-10-person-team-pays-for-notes-tasks-ai-meetings-2026.webp',
			alt: 'Separate per-seat tools for Notes, Tasks, AI, and Meetings contrasted with Noura combining all four for 10 seats',
			caption:
				'Every teammate runs the free MIT desktop app with Notes, Tasks, Projects, Calendar, local Dictation, Meeting Transcription, AI chat, Orbs, and MCP.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'why-per-seat-adds-up',
				heading: 'How per-seat pricing multiplies across ten people',
				paragraphs: [
					'Most workspace apps tie every feature tier to headcount. Even if one manager maintains the project board and nine coworkers mostly read docs, check due dates, and join meetings, every account gets billed the same monthly seat fee.',
					'Noura bills the workspace owner, not each member. The desktop app is free under the MIT license for macOS, Windows, and Linux. Paid plans cover hosted end-to-end encrypted storage for the workspaces you own. Joining someone else’s workspace is free on every plan and uses none of the member’s storage, so a 10-person team sharing one workspace owned by a single account pays for one plan, not ten.',
					'We checked published yearly US dollar prices in December 2026, before sales tax or VAT.',
				],
			},
			{
				id: 'annual-cost-breakdown',
				heading: 'Annual cost for ten people across four setups',
				paragraphs: [
					'For per-seat tools, the annual total is the yearly-plan monthly rate times 10 people times 12 months. For Noura, one account owns the shared workspace (Standard and Plus allow up to 20 members per workspace), and the other nine join for free.',
					'Noura’s Free tier caps storage at 100 MB and limits each workspace to 4 members, so a 10-person team starts at Standard ($48/yr) or Plus ($96/yr for 10 GB, or $192/yr for 100 GB).',
				],
				table: {
					headers: ['Setup', '10-person annual cost', 'Included scope'],
					rows: [
						[
							'Notion Plus',
							'$1,200/yr ($10/member/mo)',
							'Notes, docs, and projects with a limited AI trial; full AI and AI Meeting Notes require Business',
						],
						[
							'Notion Business',
							'$2,400/yr ($20/member/mo)',
							'Notes, tasks, databases, full Notion AI, and AI Meeting Notes bundled per member',
						],
						[
							'ClickUp Unlimited',
							'$840/yr ($7/user/mo)',
							'Tasks, docs, and project views before separate AI or meeting-notes add-ons',
						],
						[
							'ClickUp Business',
							'$1,440/yr ($12/user/mo)',
							'Expanded project and task controls before separate AI or meeting-notes add-ons',
						],
						[
							'Obsidian Sync Standard',
							'$480/yr ($4/user/mo)',
							'1 GB notes sync per member (desktop free commercially); no built-in tasks, calendar, or transcription',
						],
						[
							'Obsidian Sync Plus',
							'$960/yr ($8/user/mo)',
							'10 GB notes sync per member; no built-in tasks, calendar, or meeting transcription',
						],
						[
							'Noura Hosted Standard',
							'$48/yr ($4/mo total)',
							'1 workspace, 1 GB, up to 20 members, 5 MB max file, E2EE, and all built-in plugins',
						],
						[
							'Noura Hosted Plus (10 GB)',
							'$96/yr ($8/mo total)',
							'10 workspaces, 10 GB, up to 20 members, 200 MB max file, E2EE, and all built-in plugins',
						],
						[
							'Noura Hosted Plus (100 GB)',
							'$192/yr ($16/mo total)',
							'10 workspaces, 100 GB, up to 20 members, 200 MB max file, E2EE, and all built-in plugins',
						],
						[
							'Noura Self-hosted (MIT)',
							'$0 license ($60 to $120/yr VPS)',
							'Your own SQLite or PostgreSQL sync server on a typical $5 to $10/mo VPS',
						],
					],
				},
			},
			{
				id: 'line-item-comparison',
				heading: 'Line-by-line math on a shared team workspace',
				paragraphs: [
					'Switching from Notion Business ($2,400/yr) to Noura Hosted Plus 10 GB ($96/yr) saves $2,304 a year before AI API tokens. Against ClickUp Business ($1,440/yr), the gap is $1,344 a year before ClickUp AI add-ons or API usage. Even compared to Obsidian Sync Plus ($960/yr), Noura Hosted Plus costs one-tenth as much for 10 people while including Tasks, Projects, Calendar, Dictation, and Meeting Transcription.',
					'Hiring teammates 11 through 20 widens the gap. On per-seat tools, ten more people double the invoice. On Noura Standard or Plus, up to 20 members share the same workspace with no added seat fee.',
				],
				diagram: {
					src: '/blog/diagrams/team-pricing-comparison-en.webp',
					alt: 'Horizontal bar chart comparing annual costs for a 10-person team across Notion, ClickUp, and Obsidian Sync per-seat pricing versus Noura account-based sync',
					caption: 'Per-seat billing multiplies every user by 12 months. Noura charges once per owner account while members join free, cutting 10-person hosted sync to $48 or $96 a year.',
					width: 1840,
					height: 980,
				},
			},
			{
				id: 'byok-and-local-ai-costs',
				heading: 'BYOK tokens and local transcription vs. bundled AI seats',
				paragraphs: [
					'Bundled AI explains half of Notion Business’s price. Upgrading 10 seats from Plus ($1,200/yr) to Business ($2,400/yr) adds $1,200/yr to include full Notion AI and AI Meeting Notes across the whole roster, including people who open the app once a week.',
					'Noura does not resell tokens with a per-seat markup. Local Dictation and local Meeting Transcription run on each computer through the built-in speech kernel with no per-minute cloud fee. AI chat, Orbs, and MCP connect either to your own API keys (BYOK), where you pay actual token usage straight to the provider, or to local Ollama models for $0 in inference charges.',
					'A team doing modest AI summarization spends far less than $1,200/yr on raw tokens, or nothing at all on Ollama. A team running heavy frontier-model agents continuously can spend more than a flat seat fee, though usage stays visible on your provider invoice and light users cost nothing.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Noura desktop AI chat and Orbs running on local Markdown files',
					caption:
						'AI chat and Orbs read and edit your workspace folder using your own API keys or local Ollama models, with no per-seat AI surcharge.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'honest-tradeoffs',
				heading: 'Trade-offs to verify before choosing',
				paragraphs: [
					'A lower bill does not cover every gap. Noura is desktop-first today in version 0.6.0 (macOS, Windows, and Linux), with mobile clients ahead on the roadmap. Notion, ClickUp, and Obsidian already ship iOS and Android apps, and Notion and ClickUp run inside any web browser.',
					'Storage caps and file limits matter too. Hosted Standard caps individual files at 5 MB inside 1 GB of total encrypted storage, which works well for Markdown notes, tasks, and transcripts. Teams storing larger attachments, PDFs, or exported audio need Plus (200 MB per file, 10 GB or 100 GB total) or their own self-hosted server.',
					'Account ownership also decides how billing scales. If one owner hosts up to 10 workspaces for the team, one Plus subscription covers all 20 members. If separate departments insist on owning their own synced workspaces on hosted plans, each owning account pays its own plan. Every price shown here excludes sales tax or VAT added at checkout.',
				],
			},
		],
		takeaways: [
			'Per-seat annual pricing for 10 people runs $480 to $2,400/yr before add-ons; Noura bills one workspace owner ($48/yr Standard, $96/yr Plus 10 GB, or $192/yr Plus 100 GB) for up to 20 members.',
			'Self-hosting Noura’s MIT sync server brings the license cost to $0, leaving only $60 to $120/yr for a typical $5 to $10/mo VPS.',
			'Include BYOK token bills (or $0 with local Ollama), tax/VAT at checkout, and Noura’s desktop-first 0.6.0 status with mobile on the roadmap.',
		],
		relatedLinks: [
			{ label: 'See hosted sync pricing', href: '/pricing/' },
			{ label: 'Noura for small businesses', href: '/solutions/small-business/' },
			{ label: 'Explore encrypted sync', href: '/product/sync/' },
		],
		faqs: [
			{
				question:
					'Do invited team members need paid Noura accounts to join a workspace?',
				answer:
					'No. Joining someone else’s workspace is free on every plan and consumes none of the invited member’s storage. Only the owner’s plan counts the shared workspace storage, up to 20 members per workspace on Standard or Plus.',
			},
			{
				question: 'Can a 10-person team use Noura’s Free sync tier?',
				answer:
					'No. The Free tier allows 100 MB of storage and up to 4 members per workspace. A 10-person team needs Hosted Standard ($48/yr), Hosted Plus ($96/yr for 10 GB or $192/yr for 100 GB), or the self-hosted MIT sync server.',
			},
			{
				question: 'How much does AI and meeting transcription cost in Noura?',
				answer:
					'Dictation and Meeting Transcription run locally on each device for $0 inside the MIT desktop app. AI chat and Orbs cost $0 with local Ollama models, or actual token usage paid directly to your chosen provider with your own API key.',
			},
			{
				question: 'Are these prices billed yearly and do they include tax?',
				answer:
					'Yes, every figure in this comparison uses annual billing in US dollars as published in December 2026. Sales tax or VAT is calculated and added separately at checkout where applicable.',
			},
		],
	},
	fr: {
		slug: 'what-a-10-person-team-pays-for-notes-tasks-ai-meetings-2026',
		title:
			'Ce qu’une équipe de 10 personnes paie pour notes, tâches, IA et réunions en 2026',
		metaTitle: 'Coût pour 10 personnes : notes, tâches et IA (2026)',
		description:
			'Comparez les tarifs annuels 2026 pour 10 personnes : Notion, ClickUp, Obsidian Sync et Noura (hébergé ou auto-hébergé), avec les coûts IA et le mobile.',
		category: 'Tarifs',
		publishedAt: '2026-12-19',
		updatedAt: '2026-12-19',
		publishedLabel: '19 décembre 2026',
		readingTime: '6 min de lecture',
		author: 'L’équipe Noura',
		lead: 'Un abonnement à 4 $ ou 20 $ par mois paraît modeste tant qu’on ne le multiplie pas par dix collègues et douze mois. Pour réunir notes, tâches, projets, calendrier, IA et transcriptions de réunions, la facture annuelle grimpe de 480 $ (notes seules) à 2 400 $ avant modules complémentaires. Noura facture la synchronisation hébergée par propriétaire d’espace plutôt que par siège, ce qui ramène un espace partagé de 10 personnes à 48 $ ou 96 $ par année, ou 0 $ de licence en auto-hébergement.',
		heroVisual: {
			src: '/blog/what-a-10-person-team-pays-for-notes-tasks-ai-meetings-2026.webp',
			alt: 'Outils séparés facturés par siège pour Notes, Tâches, IA et Réunions comparés à Noura qui réunit les quatre pour 10 personnes',
			caption:
				'Chaque collègue utilise l’application de bureau MIT gratuite avec Notes, Tâches, Projets, Calendrier, Dictée locale, Transcription de réunions, chat IA, Orbs et MCP.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'why-per-seat-adds-up',
				heading:
					'Comment la facturation par siège s’additionne pour dix personnes',
				paragraphs: [
					'La plupart des suites lient chaque forfait au nombre d’utilisateurs. Même si une seule personne pilote les projets et que neuf autres consultent surtout les notes, cochent leurs tâches et suivent les réunions, chaque compte paie le même tarif mensuel.',
					'Noura facture le propriétaire de l’espace, pas chaque membre. L’application de bureau est gratuite sous licence MIT sur macOS, Windows et Linux. Les forfaits payants couvrent le stockage chiffré de bout en bout des espaces dont vous êtes propriétaire. Rejoindre l’espace de quelqu’un d’autre est gratuit sur tous les forfaits et ne consomme pas votre stockage : une équipe de 10 personnes partageant un espace appartenant à un seul compte paie un seul forfait.',
					'Nous avons vérifié les tarifs annuels publiés en dollars américains en décembre 2026, avant taxes de vente ou TVA.',
				],
			},
			{
				id: 'annual-cost-breakdown',
				heading: 'Coût annuel pour dix personnes selon quatre formules',
				paragraphs: [
					'Pour les outils au siège, le total annuel multiplie le tarif mensuel (facturé à l’année) par 10 personnes et par 12 mois. Pour Noura, un compte détient l’espace partagé (Standard et Plus acceptent jusqu’à 20 membres par espace), et les neuf autres rejoignent gratuitement.',
					'Le forfait Gratuit de Noura se limite à 100 Mo et à 4 membres par espace ; une équipe de 10 personnes commence donc à Standard (48 $/an) ou Plus (96 $/an pour 10 Go, ou 192 $/an pour 100 Go).',
				],
				table: {
					headers: [
						'Formule',
						'Coût annuel (10 personnes)',
						'Périmètre inclus',
					],
					rows: [
						[
							'Notion Plus',
							'1 200 $/an (10 $/membre/mois)',
							'Notes, documents et projets avec essai IA limité ; l’IA complète et les notes de réunion IA demandent Business',
						],
						[
							'Notion Business',
							'2 400 $/an (20 $/membre/mois)',
							'Notes, tâches, bases de données, IA Notion complète et notes de réunion IA par membre',
						],
						[
							'ClickUp Unlimited',
							'840 $/an (7 $/utilisateur/mois)',
							'Tâches, documents et vues projet, hors modules payants d’IA ou de notes de réunion',
						],
						[
							'ClickUp Business',
							'1 440 $/an (12 $/utilisateur/mois)',
							'Fonctions avancées de tâches et projets, hors modules payants d’IA ou de notes de réunion',
						],
						[
							'Obsidian Sync Standard',
							'480 $/an (4 $/utilisateur/mois)',
							'Synchro de notes 1 Go par membre (app gratuite au travail) ; sans tâches, calendrier ni transcription intégrés',
						],
						[
							'Obsidian Sync Plus',
							'960 $/an (8 $/utilisateur/mois)',
							'Synchro de notes 10 Go par membre ; sans tâches, calendrier ni transcription intégrés',
						],
						[
							'Noura Standard hébergé',
							'48 $/an (4 $/mois au total)',
							'1 espace, 1 Go, jusqu’à 20 membres, fichiers jusqu’à 5 Mo, chiffrement de bout en bout et extensions intégrées',
						],
						[
							'Noura Plus hébergé (10 Go)',
							'96 $/an (8 $/mois au total)',
							'10 espaces, 10 Go, jusqu’à 20 membres, fichiers jusqu’à 200 Mo, chiffrement de bout en bout et extensions intégrées',
						],
						[
							'Noura Plus hébergé (100 Go)',
							'192 $/an (16 $/mois au total)',
							'10 espaces, 100 Go, jusqu’à 20 membres, fichiers jusqu’à 200 Mo, chiffrement de bout en bout et extensions intégrées',
						],
						[
							'Noura auto-hébergé (MIT)',
							'0 $ de licence (60 $ à 120 $/an de VPS)',
							'Votre propre serveur SQLite ou PostgreSQL sur un VPS typique de 5 $ à 10 $/mois',
						],
					],
				},
			},
			{
				id: 'line-item-comparison',
				heading: 'Le calcul ligne par ligne sur un espace partagé',
				paragraphs: [
					'Entre Notion Business (2 400 $/an) et Noura Plus hébergé 10 Go (96 $/an), la différence est de 2 304 $/an avant jetons API d’IA. Face à ClickUp Business (1 440 $/an), elle est de 1 344 $/an avant modules d’IA ou consommation API. Même devant Obsidian Sync Plus (960 $/an), Noura Plus hébergé coûte dix fois moins cher pour 10 personnes tout en incluant Tâches, Projets, Calendrier, Dictée et Transcription.',
					'Passer de 10 à 20 personnes accentue encore l’écart. Sur un outil au siège, dix embauches doublent la facture. Sur Noura Standard ou Plus, jusqu’à 20 membres accèdent au même espace sans supplément par siège.',
				],
				diagram: {
					src: '/blog/diagrams/team-pricing-comparison-fr.webp',
					alt: 'Graphique comparant le coût annuel pour une équipe de 10 personnes entre les tarifs par siège de Notion, ClickUp et Obsidian Sync et la synchro par compte Noura',
					caption: 'La facturation par siège multiplie chaque utilisateur par douze mois. Noura facture un seul compte propriétaire et invite les membres gratuitement : 48 $ ou 96 $ par an.',
					width: 1840,
					height: 980,
				},
			},
			{
				id: 'byok-and-local-ai-costs',
				heading:
					'Vos clés API et la transcription locale face aux sièges IA groupés',
				paragraphs: [
					'L’IA incluse explique la moitié du prix de Notion Business. Passer 10 sièges de Plus (1 200 $/an) à Business (2 400 $/an) ajoute 1 200 $/an pour activer l’IA complète et les notes de réunion IA chez tout le monde, y compris pour les collègues qui ouvrent l’outil une fois par semaine.',
					'Noura ne revend pas de jetons avec marge par siège. La Dictée locale et la Transcription de réunions tournent sur chaque ordinateur via le moteur vocal intégré, sans facturation à la minute. Le chat IA, les Orbs et MCP fonctionnent soit avec vos propres clés API (facturation réelle chez votre fournisseur), soit avec des modèles locaux Ollama pour 0 $ d’inférence.',
					'Une équipe qui résume occasionnellement ses réunions dépense beaucoup moins de 1 200 $/an en jetons, voire rien du tout avec Ollama. Une équipe qui lance des agents en continu sur des modèles de pointe peut dépasser un forfait fixe, mais la dépense reste transparente sur la facture du fournisseur et les utilisateurs légers ne coûtent rien.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Le chat IA et les Orbs de Noura travaillant sur des fichiers Markdown locaux',
					caption:
						'Le chat IA et les Orbs lisent et modifient votre dossier avec vos propres clés API ou des modèles Ollama locaux, sans supplément IA par siège.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'honest-tradeoffs',
				heading: 'Les compromis à vérifier avant de choisir',
				paragraphs: [
					'Une facture plus basse ne couvre pas tout. Noura est axé sur le bureau aujourd’hui en version 0.6.0 (macOS, Windows et Linux), avec les applications mobiles sur la feuille de route. Notion, ClickUp et Obsidian proposent déjà iOS et Android, et Notion comme ClickUp tournent dans un navigateur.',
					'Les plafonds de stockage et de taille comptent aussi. Standard hébergé limite chaque fichier à 5 Mo dans 1 Go de stockage chiffré, ce qui suffit pour des notes Markdown, des tâches et des transcriptions. Les équipes qui gardent des pièces jointes lourdes, des PDF volumineux ou des fichiers audio ont intérêt à prendre Plus (200 Mo par fichier, 10 Go ou 100 Go) ou à auto-héberger le serveur.',
					'La propriété du compte fixe aussi l’échelle de facturation. Si une seule personne détient jusqu’à 10 espaces pour l’équipe, un seul abonnement Plus couvre les 20 membres. Si plusieurs services veulent posséder leurs propres espaces hébergés séparément, chaque compte propriétaire paie son forfait. Tous les prix indiqués s’entendent hors taxes de vente et TVA ajoutées au paiement.',
				],
			},
		],
		takeaways: [
			'Les outils au siège coûtent 480 $ à 2 400 $/an pour 10 personnes avant options ; Noura facture un propriétaire (48 $/an Standard, 96 $/an Plus 10 Go ou 192 $/an Plus 100 Go) jusqu’à 20 membres.',
			'Auto-héberger le serveur de synchronisation MIT ramène la licence logicielle à 0 $, pour ne payer qu’un VPS typique de 60 $ à 120 $/an (5 $ à 10 $/mois).',
			'Tenez compte de votre consommation réelle de jetons API (ou 0 $ avec Ollama local), des taxes au paiement et du format bureau actuel (0.6.0) avec mobile prévu ensuite.',
		],
		relatedLinks: [
			{ label: 'Voir les tarifs hébergés', href: '/fr/pricing/' },
			{
				label: 'Noura pour petites entreprises',
				href: '/fr/solutions/small-business/',
			},
			{
				label: 'Découvrir la synchronisation chiffrée',
				href: '/fr/product/sync/',
			},
		],
		faqs: [
			{
				question:
					'Les membres invités doivent-ils payer un compte Noura pour rejoindre un espace ?',
				answer:
					'Non. Rejoindre l’espace de quelqu’un d’autre est gratuit sur tous les forfaits et n’utilise aucun stockage du membre invité. Seul le forfait du propriétaire compte le stockage de l’espace partagé, jusqu’à 20 membres sur Standard ou Plus.',
			},
			{
				question:
					'Une équipe de 10 personnes peut-elle utiliser le forfait Gratuit de Noura ?',
				answer:
					'Non. Le forfait Gratuit se limite à 100 Mo et à 4 membres par espace. Pour 10 personnes, il faut Standard (48 $/an), Plus (96 $/an pour 10 Go ou 192 $/an pour 100 Go) ou le serveur MIT auto-hébergé.',
			},
			{
				question:
					'Combien coûtent l’IA et la transcription de réunions dans Noura ?',
				answer:
					'La Dictée et la Transcription de réunions s’exécutent localement sur chaque appareil pour 0 $ dans l’application MIT. Le chat IA et les Orbs coûtent 0 $ avec Ollama local, ou le coût réel des jetons payé directement à votre fournisseur avec votre clé API.',
			},
			{
				question:
					'Ces prix sont-ils facturés annuellement et incluent-ils les taxes ?',
				answer:
					'Oui, chaque montant présenté correspond à une facturation annuelle en dollars américains vérifiée en décembre 2026. Les taxes de vente ou la TVA applicables sont ajoutées au moment du paiement.',
			},
		],
	},
	es: {
		slug: 'what-a-10-person-team-pays-for-notes-tasks-ai-meetings-2026',
		title:
			'Cuánto paga un equipo de 10 personas por notas, tareas, IA y reuniones en 2026',
		metaTitle: 'Costo para 10 personas: notas, tareas e IA (2026)',
		description:
			'Compara precios anuales 2026 para 10 personas en Notion, ClickUp, Obsidian Sync y Noura (alojado o autoalojado), más costos de IA y apps móviles.',
		category: 'Precios',
		publishedAt: '2026-12-19',
		updatedAt: '2026-12-19',
		publishedLabel: '19 de diciembre de 2026',
		readingTime: '6 min de lectura',
		author: 'Equipo de Noura',
		lead: 'Cobrar por asiento parece poco a $4 o $20 al mes hasta que multiplicas por diez personas y doce meses. Cuando un equipo necesita notas compartidas, tareas, proyectos, calendario, IA y transcripciones de reuniones, la factura anual sube de $480 solo por notas hasta $2,400 antes de complementos. Noura cobra la sincronización alojada por propietario del espacio en lugar de por miembro invitado, lo que deja un espacio compartido de 10 personas en $48 o $96 al año, o $0 en licencias si lo autoalojas.',
		heroVisual: {
			src: '/blog/what-a-10-person-team-pays-for-notes-tasks-ai-meetings-2026.webp',
			alt: 'Herramientas separadas por asiento para Notas, Tareas, IA y Reuniones contrastadas con Noura reuniendo las cuatro para 10 personas',
			caption:
				'Cada integrante usa la aplicación de escritorio MIT gratuita con Notas, Tareas, Proyectos, Calendario, Dictado local, Transcripción de reuniones, chat de IA, Orbs y MCP.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'why-per-seat-adds-up',
				heading: 'Cómo se multiplica el cobro por asiento con diez personas',
				paragraphs: [
					'La mayoría de las aplicaciones de espacio de trabajo atan cada plan al número de usuarios. Aunque una sola persona gestione el tablero de proyectos y nueve colegas solo lean documentos, revisen fechas de entrega y entren a reuniones, cada cuenta paga la misma cuota mensual.',
					'Noura factura al propietario del espacio de trabajo, no a cada miembro. La aplicación de escritorio es gratuita bajo licencia MIT para macOS, Windows y Linux. Los planes de pago cubren el almacenamiento cifrado de extremo a extremo alojado para los espacios de tu propiedad. Unirse al espacio de otra persona es gratis en todos los planes y no consume almacenamiento del invitado, así que un equipo de 10 personas que comparte un espacio propiedad de una sola cuenta paga un solo plan, no diez.',
					'Verificamos los precios anuales publicados en dólares estadounidenses en diciembre de 2026, antes de impuestos sobre ventas o IVA.',
				],
			},
			{
				id: 'annual-cost-breakdown',
				heading: 'Costo anual para diez personas en cuatro opciones',
				paragraphs: [
					'En las herramientas por asiento, el total anual es la tarifa mensual del plan anual multiplicada por 10 personas y por 12 meses. En Noura, una cuenta es propietaria del espacio compartido (Standard y Plus permiten hasta 20 miembros por espacio) y las otras nueve se unen sin costo.',
					'El plan Gratuito de Noura limita el almacenamiento a 100 MB y a 4 miembros por espacio, por lo que un equipo de 10 personas parte en Standard ($48/año) o Plus ($96/año para 10 GB, o $192/año para 100 GB).',
				],
				table: {
					headers: ['Configuración', 'Costo anual (10 personas)', 'Alcance incluido'],
					rows: [
						[
							'Notion Plus',
							'$1,200/año ($10/miembro/mes)',
							'Notas, documentos y proyectos con prueba limitada de IA; IA completa y AI Meeting Notes requieren Business',
						],
						[
							'Notion Business',
							'$2,400/año ($20/miembro/mes)',
							'Notas, tareas, bases de datos, Notion AI completo y AI Meeting Notes incluidos por miembro',
						],
						[
							'ClickUp Unlimited',
							'$840/año ($7/usuario/mes)',
							'Tareas, documentos y vistas de proyecto antes de complementos separados de IA o notas de reunión',
						],
						[
							'ClickUp Business',
							'$1,440/año ($12/usuario/mes)',
							'Controles ampliados de proyectos y tareas antes de complementos separados de IA o notas de reunión',
						],
						[
							'Obsidian Sync Standard',
							'$480/año ($4/usuario/mes)',
							'1 GB de sincronización de notas por miembro (escritorio gratis en uso comercial); sin tareas, calendario ni transcripción integrados',
						],
						[
							'Obsidian Sync Plus',
							'$960/año ($8/usuario/mes)',
							'10 GB de sincronización de notas por miembro; sin tareas, calendario ni transcripción de reuniones integrados',
						],
						[
							'Noura Standard alojado',
							'$48/año ($4/mes total)',
							'1 espacio, 1 GB, hasta 20 miembros, archivos de hasta 5 MB, E2EE y todos los plugins integrados',
						],
						[
							'Noura Plus alojado (10 GB)',
							'$96/año ($8/mes total)',
							'10 espacios, 10 GB, hasta 20 miembros, archivos de hasta 200 MB, E2EE y todos los plugins integrados',
						],
						[
							'Noura Plus alojado (100 GB)',
							'$192/año ($16/mes total)',
							'10 espacios, 100 GB, hasta 20 miembros, archivos de hasta 200 MB, E2EE y todos los plugins integrados',
						],
						[
							'Noura autoalojado (MIT)',
							'$0 en licencias ($60 a $120/año de VPS)',
							'Tu propio servidor de sincronización con SQLite o PostgreSQL en un VPS típico de $5 a $10/mes',
						],
					],
				},
			},
			{
				id: 'line-item-comparison',
				heading: 'Cuentas línea por línea para un espacio de equipo',
				paragraphs: [
					'Pasar de Notion Business ($2,400/año) a Noura Plus alojado de 10 GB ($96/año) ahorra $2,304 al año antes de contar tokens de API de IA. Frente a ClickUp Business ($1,440/año), la diferencia es de $1,344 al año antes de complementos de ClickUp AI o consumo de API. Incluso frente a Obsidian Sync Plus ($960/año), Noura Plus alojado cuesta una décima parte para 10 personas e incluye Tareas, Proyectos, Calendario, Dictado y Transcripción de reuniones.',
					'Contratar a las personas 11 a 20 agranda la diferencia. En herramientas por asiento, diez integrantes más duplican la factura. En Noura Standard o Plus, hasta 20 miembros comparten el mismo espacio sin cargos adicionales por asiento.',
				],
				diagram: {
					src: '/blog/diagrams/team-pricing-comparison-es.webp',
					alt: 'Gráfico de barras horizontales comparando costos anuales para un equipo de 10 personas entre el cobro por asiento de Notion, ClickUp y Obsidian Sync frente a la sincronización por cuenta de Noura',
					caption:
						'El cobro por asiento multiplica a cada usuario por 12 meses. Noura cobra una vez por cuenta propietaria y los miembros se unen gratis, reduciendo la sincronización alojada de 10 personas a $48 o $96 al año.',
					width: 1840,
					height: 980,
				},
			},
			{
				id: 'byok-and-local-ai-costs',
				heading: 'Tokens con tu propia clave y transcripción local frente a asientos de IA',
				paragraphs: [
					'La IA incluida explica la mitad del precio de Notion Business. Subir 10 asientos de Plus ($1,200/año) a Business ($2,400/año) suma $1,200/año para activar Notion AI completo y AI Meeting Notes en toda la plantilla, incluidas las personas que abren la app una vez por semana.',
					'Noura no revende tokens con recargo por asiento. El Dictado local y la Transcripción local de reuniones corren en cada computadora mediante el motor de voz integrado sin tarifa por minuto en la nube. El chat de IA, los Orbs y MCP se conectan a tus propias claves de API (BYOK), pagando el consumo real directo al proveedor, o a modelos locales de Ollama por $0 en inferencia.',
					'Un equipo que resume reuniones con moderación gasta mucho menos de $1,200/año en tokens directos, o nada si usa Ollama. Un equipo que corre agentes pesados de forma continua sobre modelos de frontera puede gastar más que una cuota fija por asiento, aunque el consumo queda visible en la factura del proveedor y los usuarios ocasionales no generan gasto.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Chat de IA y Orbs de Noura en escritorio trabajando sobre archivos Markdown locales',
					caption:
						'El chat de IA y los Orbs leen y editan tu carpeta usando tus propias claves de API o modelos locales de Ollama, sin recargo de IA por asiento.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'honest-tradeoffs',
				heading: 'Compromisos que conviene revisar antes de elegir',
				paragraphs: [
					'Una factura más baja no cubre todas las diferencias. Hoy Noura prioriza el escritorio en su versión 0.6.0 (macOS, Windows y Linux), con las aplicaciones móviles aún en la hoja de ruta. Notion, ClickUp y Obsidian ya ofrecen apps para iOS y Android, y tanto Notion como ClickUp funcionan en cualquier navegador.',
					'Los topes de almacenamiento y tamaño de archivo también importan. Standard alojado limita cada archivo a 5 MB dentro de 1 GB total cifrado, suficiente para notas Markdown, tareas y transcripciones. Los equipos que guardan adjuntos pesados, PDFs grandes o audio exportado necesitan Plus (200 MB por archivo, 10 GB o 100 GB totales) o su propio servidor autoalojado.',
					'La propiedad de la cuenta también define cómo escala la facturación. Si un propietario aloja hasta 10 espacios para el equipo, una suscripción Plus cubre a los 20 miembros. Si distintos departamentos prefieren ser dueños de sus propios espacios sincronizados en planes alojados, cada cuenta propietaria paga su plan. Todos los precios mostrados excluyen impuestos sobre ventas o IVA que se calculan al pagar.',
				],
			},
		],
		takeaways: [
			'Los planes anuales por asiento para 10 personas van de $480 a $2,400/año antes de complementos; Noura cobra a un propietario de espacio ($48/año Standard, $96/año Plus 10 GB o $192/año Plus 100 GB) para hasta 20 miembros.',
			'Autoalojar el servidor de sincronización MIT de Noura deja el costo de licencia en $0, con solo $60 a $120/año de un VPS típico de $5 a $10/mes.',
			'Ten en cuenta el consumo de tokens con tus claves (o $0 con Ollama local), impuestos o IVA al pagar y el enfoque actual de escritorio en la versión 0.6.0 con apps móviles en camino.',
		],
		relatedLinks: [
			{ label: 'Ver precios de sincronización alojada', href: '/es/pricing/' },
			{
				label: 'Noura para pequeñas empresas',
				href: '/es/solutions/small-business/',
			},
			{
				label: 'Explorar la sincronización cifrada',
				href: '/es/product/sync/',
			},
		],
		faqs: [
			{
				question:
					'¿Los miembros invitados necesitan una cuenta de pago en Noura para unirse a un espacio?',
				answer:
					'No. Unirse al espacio de otra persona es gratis en todos los planes y no consume almacenamiento del miembro invitado. Solo el plan del propietario cuenta el almacenamiento del espacio compartido, hasta 20 miembros por espacio en Standard o Plus.',
			},
			{
				question:
					'¿Un equipo de 10 personas puede usar el plan Gratuito de sincronización de Noura?',
				answer:
					'No. El plan Gratuito permite 100 MB de almacenamiento y hasta 4 miembros por espacio. Un equipo de 10 personas necesita Standard alojado ($48/año), Plus alojado ($96/año para 10 GB o $192/año para 100 GB) o el servidor de sincronización MIT autoalojado.',
			},
			{
				question:
					'¿Cuánto cuestan la IA y la transcripción de reuniones en Noura?',
				answer:
					'El Dictado y la Transcripción de reuniones corren localmente en cada dispositivo por $0 dentro de la app de escritorio MIT. El chat de IA y los Orbs cuestan $0 con modelos locales de Ollama, o el uso real de tokens pagado directamente a tu proveedor con tu propia clave de API.',
			},
			{
				question:
					'¿Estos precios corresponden a facturación anual e incluyen impuestos?',
				answer:
					'Sí, todas las cifras de esta comparativa usan facturación anual en dólares estadounidenses publicada en diciembre de 2026. El impuesto sobre ventas o el IVA se calcula y añade aparte al finalizar la compra cuando corresponde.',
			},
		],
	},
};
