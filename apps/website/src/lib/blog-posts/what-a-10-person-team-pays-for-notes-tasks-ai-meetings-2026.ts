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
			src: '/screens/tasks.webp',
			alt: 'Noura desktop app showing Tasks, notes, and workspace folders included in the free MIT client',
			caption:
				'Every teammate runs the free MIT desktop app with Notes, Tasks, Projects, Calendar, local Dictation, Meeting Transcription, AI chat, Orbs, and MCP.',
			width: 2400,
			height: 1560,
		},
		sections: [
			{
				id: 'why-per-seat-adds-up',
				heading: 'How per-seat pricing multiplies across ten people',
				paragraphs: [
					'Most workspace apps tie every feature tier to headcount. Even if one manager maintains the project board and nine coworkers mostly read docs, check due dates, and join meetings, every account gets billed the same monthly seat fee.',
					'Noura flips that billing unit. The desktop app is free under the MIT license for macOS, Windows, and Linux. Paid plans cover hosted end-to-end encrypted storage for the workspaces you own. Joining someone else’s workspace is free on every plan and uses none of the member’s storage, so a 10-person team sharing one workspace owned by a single account pays for one plan, not ten.',
					'All prices below come from published yearly billing in US dollars, verified in December 2026, before sales tax or VAT.',
				],
			},
			{
				id: 'annual-cost-breakdown',
				heading: 'Annual cost for ten people across four setups',
				paragraphs: [
					'Each row multiplies monthly yearly-billed seat prices by 10 people and 12 months for per-seat tools. For Noura, one account owns the shared workspace (Standard and Plus allow up to 20 members per workspace), while the other nine join for free.',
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
					'Comparing Notion Business ($2,400/yr) with Noura Hosted Plus 10 GB ($96/yr) leaves a $2,304 annual software gap before AI API tokens. Comparing ClickUp Business ($1,440/yr) with Noura Hosted Plus 10 GB leaves $1,344/yr before ClickUp AI add-ons or API usage. Even against Obsidian Sync Plus ($960/yr), Noura Hosted Plus costs one-tenth as much for 10 people while including Tasks, Projects, Calendar, Dictation, and Meeting Transcription.',
					'Adding teammates 11 through 20 changes the contrast further. On per-seat tools, ten more hires double the invoice. On Noura Standard or Plus, up to 20 members belong to the same workspace with no added seat fee.',
				],
				example: {
					beforeTitle: 'Per-seat annual billing (10 users, yearly)',
					beforeCode: [
						'Notion Business:   10 x $20/mo x 12 = $2,400/yr',
						'Notion Plus:       10 x $10/mo x 12 = $1,200/yr (limited AI trial)',
						'ClickUp Business:  10 x $12/mo x 12 = $1,440/yr (+ AI add-ons)',
						'ClickUp Unlimited: 10 x  $7/mo x 12 =   $840/yr (+ AI add-ons)',
						'Obsidian Sync +:   10 x  $8/mo x 12 =   $960/yr (notes only)',
						'Obsidian Sync Std: 10 x  $4/mo x 12 =   $480/yr (notes only)',
					].join('\n'),
					afterTitle: 'Noura account-based sync (1 owner, 9 free members)',
					afterPoints: [
						'MIT desktop app for all 10 people: $0 (Notes, Tasks, Projects, Calendar, Dictation, Meeting Transcription, AI, Orbs, MCP).',
						'Hosted Standard (1 GB, 1 workspace, up to 20 members, 5 MB file limit): $4/mo yearly = $48/yr total.',
						'Hosted Plus (10 GB, 10 workspaces, up to 20 members, 200 MB file limit): $8/mo yearly = $96/yr total, or 100 GB at $192/yr.',
						'Self-hosted MIT sync server: $0 software license; expect roughly $5 to $10/mo ($60 to $120/yr) for your own VPS.',
					],
				},
			},
			{
				id: 'byok-and-local-ai-costs',
				heading: 'BYOK tokens and local transcription vs. bundled AI seats',
				paragraphs: [
					'Bundled AI explains half of Notion Business’s price. Upgrading 10 seats from Plus ($1,200/yr) to Business ($2,400/yr) adds $1,200/yr to include full Notion AI and AI Meeting Notes across the whole roster, including people who open the app once a week.',
					'Noura does not resell tokens with a per-seat markup. Local Dictation and local Meeting Transcription run on each computer through the built-in speech kernel with no per-minute cloud fee. AI chat, Orbs, and MCP connect either to your own API keys (BYOK), where you pay actual token usage straight to the provider, or to local Ollama models for $0 in inference charges.',
					'That tradeoff cuts both ways. A team doing modest AI summarization spends far less than $1,200/yr on raw tokens or nothing at all on Ollama. A team running heavy frontier-model agents continuously can spend more than a flat seat fee, though usage stays visible on your provider invoice and light users cost nothing.',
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
					'Lower software cost does not erase product differences. Noura is desktop-first today in version 0.6.0 (macOS, Windows, and Linux), with mobile clients ahead on the roadmap. Notion, ClickUp, and Obsidian already ship iOS and Android apps, and Notion and ClickUp run inside any web browser.',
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
			src: '/screens/tasks.webp',
			alt: 'Application de bureau Noura affichant les tâches, notes et dossiers inclus dans le client MIT gratuit',
			caption:
				'Chaque collègue utilise l’application de bureau MIT gratuite avec Notes, Tâches, Projets, Calendrier, Dictée locale, Transcription de réunions, chat IA, Orbs et MCP.',
			width: 2400,
			height: 1560,
		},
		sections: [
			{
				id: 'why-per-seat-adds-up',
				heading:
					'Comment la facturation par siège s’additionne pour dix personnes',
				paragraphs: [
					'La plupart des suites lient chaque forfait au nombre d’utilisateurs. Même si une seule personne pilote les projets et que neuf autres consultent surtout les notes, cochent leurs tâches et suivent les réunions, chaque compte paie le même tarif mensuel.',
					'Noura change l’unité de facturation. L’application de bureau est gratuite sous licence MIT sur macOS, Windows et Linux. Les forfaits payants couvrent le stockage chiffré de bout en bout des espaces dont vous êtes propriétaire. Rejoindre l’espace de quelqu’un d’autre est gratuit sur tous les forfaits et ne consomme pas votre stockage : une équipe de 10 personnes partageant un espace appartenant à un seul compte paie un seul forfait.',
					'Tous les prix ci-dessous proviennent des tarifs annuels publiés en dollars américains, vérifiés en décembre 2026, avant taxes de vente ou TVA.',
				],
			},
			{
				id: 'annual-cost-breakdown',
				heading: 'Coût annuel pour dix personnes selon quatre formules',
				paragraphs: [
					'Pour les outils facturés au siège, chaque ligne multiplie le prix mensuel annuel par 10 personnes et par 12 mois. Pour Noura, un compte détient l’espace partagé (Standard et Plus acceptent jusqu’à 20 membres par espace), tandis que les neuf autres membres rejoignent sans frais.',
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
					'Entre Notion Business (2 400 $/an) et Noura Plus hébergé 10 Go (96 $/an), l’écart logiciel atteint 2 304 $/an avant jetons API d’IA. Face à ClickUp Business (1 440 $/an), l’écart atteint 1 344 $/an avant modules d’IA ou consommation API. Même devant Obsidian Sync Plus (960 $/an), Noura Plus hébergé coûte dix fois moins cher pour 10 personnes tout en incluant Tâches, Projets, Calendrier, Dictée et Transcription.',
					'Passer de 10 à 20 personnes accentue encore l’écart. Sur un outil au siège, dix embauches doublent la facture. Sur Noura Standard ou Plus, jusqu’à 20 membres accèdent au même espace sans supplément par siège.',
				],
				example: {
					beforeTitle: 'Facturation annuelle par siège (10 personnes)',
					beforeCode: [
						'Notion Business :   10 x 20 $/mois x 12 = 2 400 $/an',
						'Notion Plus :       10 x 10 $/mois x 12 = 1 200 $/an (essai IA limité)',
						'ClickUp Business :  10 x 12 $/mois x 12 = 1 440 $/an (+ modules IA)',
						'ClickUp Unlimited : 10 x  7 $/mois x 12 =   840 $/an (+ modules IA)',
						'Obsidian Sync + :   10 x  8 $/mois x 12 =   960 $/an (notes seules)',
						'Obsidian Sync Std : 10 x  4 $/mois x 12 =   480 $/an (notes seules)',
					].join('\n'),
					afterTitle:
						'Synchro Noura par compte (1 propriétaire, 9 membres gratuits)',
					afterPoints: [
						'Application de bureau MIT pour les 10 personnes : 0 $ (Notes, Tâches, Projets, Calendrier, Dictée, Transcription, IA, Orbs, MCP).',
						'Standard hébergé (1 Go, 1 espace, jusqu’à 20 membres, fichiers 5 Mo) : 4 $/mois facturé annuellement = 48 $/an au total.',
						'Plus hébergé (10 Go, 10 espaces, jusqu’à 20 membres, fichiers 200 Mo) : 8 $/mois = 96 $/an au total, ou 100 Go à 192 $/an.',
						'Serveur de synchro MIT auto-hébergé : 0 $ de licence ; comptez environ 5 $ à 10 $/mois (60 $ à 120 $/an) pour votre VPS.',
					],
				},
			},
			{
				id: 'byok-and-local-ai-costs',
				heading:
					'Vos clés API et la transcription locale face aux sièges IA groupés',
				paragraphs: [
					'L’IA incluse explique la moitié du prix de Notion Business. Passer 10 sièges de Plus (1 200 $/an) à Business (2 400 $/an) ajoute 1 200 $/an pour activer l’IA complète et les notes de réunion IA chez tout le monde, y compris pour les collègues qui ouvrent l’outil une fois par semaine.',
					'Noura ne revend pas de jetons avec marge par siège. La Dictée locale et la Transcription de réunions tournent sur chaque ordinateur via le moteur vocal intégré, sans facturation à la minute. Le chat IA, les Orbs et MCP fonctionnent soit avec vos propres clés API (facturation réelle chez votre fournisseur), soit avec des modèles locaux Ollama pour 0 $ d’inférence.',
					'Le compromis va dans les deux sens. Une équipe qui résume occasionnellement ses réunions dépense beaucoup moins de 1 200 $/an en jetons, voire rien du tout avec Ollama. Une équipe qui lance des agents en continu sur des modèles de pointe peut dépasser un forfait fixe, mais la dépense reste transparente sur la facture du fournisseur et les utilisateurs légers ne coûtent rien.',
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
					'Un tarif plus bas n’efface pas les différences de produit. Noura est axé sur le bureau aujourd’hui en version 0.6.0 (macOS, Windows et Linux), avec les applications mobiles sur la feuille de route. Notion, ClickUp et Obsidian proposent déjà iOS et Android, et Notion comme ClickUp tournent dans un navigateur.',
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
};
