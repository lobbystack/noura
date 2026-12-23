/**
 * Words on the pricing page, one entry per language. Prices and limits come
 * from `plans.ts`, so each language only words them.
 */
import type { Locale, Period, Plan, PlanKey } from '$lib/plans';

/** A link the page fills in: a site route or an outside URL. */
export type LinkTarget =
	| { route: 'terms' | 'refunds' | 'privacy' | 'download' }
	| { href: 'selfHosting' | 'email' };

export interface PricingCopy {
	title: string;
	description: string;
	kicker: string;
	heading: [string, string];
	intro: string;
	periodLegend: string;
	periods: Record<Period, string>;
	save: string;
	plans: Record<PlanKey, { name: string; summary: string }>;
	freePrice: string;
	perMonth: (period: Period, yearlyTotal: string) => string;
	getPlan: (name: string) => string;
	freeButton: string;
	freeNote: string;
	renewal: (period: Period, amount: string) => string;
	limits: (plan: Plan, size: (mb: number) => string) => string[];
	addon: (period: Period, monthly: string, yearlyTotal: string) => string;
	addonLink: string;
	includedHeading: string;
	included: string[];
	finePrint: [string, string, string, string, string];
	compareHeading: string;
	compareRows: {
		billedYearly: string;
		billedMonthly: string;
		perYear: (amount: string) => string;
		perMonth: (amount: string) => string;
		workspaces: string;
		storage: string;
		storageOr: (small: string, large: string) => string;
		largestFile: string;
		members: string;
		devices: string;
		unlimited: string;
		encryption: string;
		includedValue: string;
	};
	compareNote: (period: Period, amount: string) => string;
	saleHeading: string;
	saleIntro: string;
	saleSeller: string;
	sale: ReadonlyArray<{ term: string; detail: string }>;
	saleLink: string;
	startKicker: string;
	startHeading: string;
	steps: ReadonlyArray<{ title: string; body: string }>;
	faqKicker: string;
	faqHeading: string;
	faqMore: string;
	faqs: ReadonlyArray<{
		question: string;
		answer: string;
		link?: { label: string; target: LinkTarget };
	}>;
}

const en: PricingCopy = {
	title: 'Free MIT App, Zero AI Credit Tax & Encrypted Sync Pricing · Noura',
	description:
		'The Noura desktop app, plugins, Chat, and BYOK or Ollama Orbs are free under MIT with zero AI credit tax. Optional E2EE sync starts at $0 (4 members), $4/mo yearly (20 members), or self-host free.',
	kicker: 'Pricing',
	heading: ['Free app and AI agents.', 'Optional encrypted sync.'],
	intro:
		'The MIT desktop app, all built-in plugins, and Chat and Orbs with your own API keys or local Ollama models cost $0, with zero metered AI credit tax. Add optional end-to-end encrypted sync from $0 for up to 4 members or $4 a month billed yearly for up to 20, or self-host the MIT sync server free forever.',
	periodLegend: 'Billing period',
	periods: { year: 'Yearly', month: 'Monthly' },
	save: 'Save 20%',
	plans: {
		free: {
			name: 'Free',
			summary: 'Sync one workspace across unlimited devices and up to 4 members.',
		},
		standard: {
			name: 'Standard',
			summary: 'One shared workspace up to 1 GB and 20 members.',
		},
		plus: {
			name: 'Plus',
			summary: 'Up to 10 workspaces, 20 members each, and files up to 200 MB.',
		},
	},
	freePrice: 'with a free account',
	perMonth: (period, yearlyTotal) =>
		period === 'year'
			? `per month, billed yearly at ${yearlyTotal}`
			: 'per month, billed monthly',
	getPlan: (name) => `Get ${name}`,
	freeButton: 'Download and turn on sync',
	freeNote: 'No payment details needed.',
	renewal: (period, amount) =>
		period === 'year'
			? `Renews every year at ${amount} plus tax until you cancel.`
			: `Renews every month at ${amount} plus tax until you cancel.`,
	limits: (plan, size) => [
		plan.workspaces === 1
			? '1 synced workspace'
			: `${plan.workspaces} synced workspaces`,
		plan.storageUpgradeMb
			? `${size(plan.storageMb)} of storage, or ${size(plan.storageUpgradeMb)}`
			: `${size(plan.storageMb)} of storage`,
		`Files up to ${size(plan.fileMb)}`,
		`Up to ${plan.members} members per workspace`,
	],
	addon: (period, monthly, yearlyTotal) =>
		period === 'year'
			? `Plus with 100 GB: ${monthly} per month, billed yearly at ${yearlyTotal}.`
			: `Plus with 100 GB: ${monthly} per month, billed monthly.`,
	addonLink: 'Get 100 GB',
	includedHeading: 'Every plan includes',
	included: [
		'End-to-end encryption',
		'Unlimited devices and version history',
		'Zero AI credit tax (BYOK or Ollama)',
		'Joining other people’s workspaces, free',
	],
	finePrint: [
		'Prices in US dollars, per account. Our payment partner adds sales tax or VAT at checkout where it applies. Read the ',
		'subscription terms',
		' and the ',
		'refund policy',
		'.',
	],
	compareHeading: 'Compare plans',
	compareRows: {
		billedYearly: 'Billed yearly',
		billedMonthly: 'Billed monthly',
		perYear: (amount) => `${amount} a year`,
		perMonth: (amount) => `${amount} a month`,
		workspaces: 'Synced workspaces you own',
		storage: 'Storage',
		storageOr: (small, large) => `${small} or ${large}`,
		largestFile: 'Largest file',
		members: 'Members per workspace',
		devices: 'Devices',
		unlimited: 'Unlimited',
		encryption: 'End-to-end encryption',
		includedValue: 'Included',
	},
	compareNote: (period, amount) =>
		period === 'year'
			? `Plus with 100 GB costs ${amount} a year. Your storage counts the workspaces you own.`
			: `Plus with 100 GB costs ${amount} a month. Your storage counts the workspaces you own.`,
	saleHeading: 'Before you buy',
	saleIntro: 'You agree to these terms when you pay for a plan.',
	saleSeller: 'Seller',
	sale: [
		{
			term: 'Service',
			detail:
				'End-to-end encrypted sync of your Noura workspaces through our servers, with the limits of the plan you choose. It starts as soon as you pay.',
		},
		{
			term: 'Price',
			detail:
				'In US dollars, per account, as listed above. Our payment partner adds sales tax or VAT where it applies, and checkout shows the total before you pay. There are no other fees.',
		},
		{
			term: 'Billing and renewal',
			detail:
				'You pay in advance for a month or a year. Your plan renews for the same period until you cancel. Before each yearly renewal, we email you a reminder.',
		},
		{
			term: 'Cancellation',
			detail:
				'Cancel at any time with the Cancel plan button in your account or by email. Your plan runs to the end of the period you paid for, then moves to Free. If you live in Québec, you can instead choose End today and get the unused part refunded.',
		},
		{
			term: 'Refunds',
			detail:
				'You get a full refund of any charge if you ask within 14 days. Consumers in the EU and UK have 14 days from buying to withdraw. Any refund ends the subscription and moves your account to Free.',
		},
		{
			term: 'Payment',
			detail:
				'Our payment partner takes the payment, charges the tax, and sends your receipt at checkout.',
		},
	],
	saleLink: 'Read the full terms',
	startKicker: 'Start syncing',
	startHeading: 'Three steps in the app.',
	steps: [
		{
			title: 'Install Noura',
			body: 'Download the app and open a workspace folder.',
		},
		{
			title: 'Sign in',
			body: 'In Settings > Account, choose Sign in with your browser. A new account starts on Free.',
		},
		{
			title: 'Turn on sync',
			body: 'In Settings > Sync and devices, choose Turn on sync.',
		},
	],
	faqKicker: 'FAQ',
	faqHeading: 'Questions about pricing, AI, and sync.',
	faqMore: 'Something else? Email',
	faqs: [
		{
			question: 'Do I pay Noura for AI credits or Orbs?',
			answer:
				'No. Interactive Chat, long-running Orbs, built-in plugins, and two-way MCP are included free in the MIT desktop app. Connect your own API keys for 300+ providers, sign in with ChatGPT Plus or Pro, or run local Ollama models offline. Noura adds zero token markup and sells no AI credit packs.',
		},
		{
			question: 'Do I need an account?',
			answer:
				'Not for the app. Noura works offline with no account. Hosted sync needs a free account: an email address, plus a passkey or email sign-in links.',
		},
		{
			question: 'What counts toward my storage?',
			answer:
				'The encrypted files of the workspaces you own, including their version history. A workspace you join counts toward its owner’s storage, not yours.',
		},
		{
			question: 'Can I share a workspace without paying per seat?',
			answer:
				'Yes. Invite people directly from the app. Joining someone else’s workspace is free on all three plans and uses none of your storage. One owner on Free can invite up to 4 members, and one owner on Standard ($4/mo yearly) or Plus ($8/mo yearly) can invite up to 20.',
		},
		{
			question: 'What happens if I go over my limit?',
			answer:
				'If you use more storage than your plan includes, sync pauses new changes until you free up space or upgrade. Your files stay on your computer, and you can keep working in them. If you own more workspaces than a smaller plan allows, the extra ones become read-only and close after 90 days unless you upgrade. Members keep their local folders.',
		},
		{
			question: 'How do I cancel, and can I get a refund?',
			answer:
				'Cancel any time with the Cancel plan button in your account at sync.noura.app. Your plan runs to the end of the period you paid for, then moves to Free. If you live in Québec, you can instead choose End today and get the unused part refunded. If you ask within 14 days of a charge, we refund it in full, and your account moves to Free.',
			link: { label: 'Refund policy', target: { route: 'refunds' } },
		},
		{
			question: 'Do prices include tax?',
			answer:
				'No. Prices are in US dollars, per account, and our payment partner adds sales tax or VAT at checkout where it applies.',
		},
		{
			question: 'Can I host sync myself?',
			answer:
				'Yes. The sync server is open source under the MIT license, like the app. Run it on your own machine free forever and these hosted plans do not apply.',
			link: { label: 'Self-hosting guide', target: { href: 'selfHosting' } },
		},
		{
			question: 'Can you read my workspace?',
			answer:
				'No. Your devices encrypt each file before it leaves them, and the keys stay on your devices and your members’ devices. The server stores encrypted data and the details it needs to sync it, such as sizes and who belongs to a workspace.',
			link: { label: 'Privacy policy', target: { route: 'privacy' } },
		},
	],
};

const fr: PricingCopy = {
	title: 'Tarifs : app MIT gratuite, zéro taxe IA et synchro chiffrée · Noura',
	description:
		'Application Noura, extensions, Chat et Orbs (clés API ou Ollama) gratuits sous licence MIT, sans taxe en crédits IA. Synchro chiffrée dès 0\u00a0$ (4 membres), 4\u00a0$\u00a0US/mois annuel (20 membres) ou auto-hébergement gratuit.',
	kicker: 'Tarifs',
	heading: [
		'App et agents IA gratuits.',
		'Synchro chiffrée facultative.',
	],
	intro:
		'L’application de bureau MIT, toutes les extensions intégrées ainsi que le Chat et les Orbs avec vos clés API ou Ollama coûtent 0\u00a0$, sans taxe en crédits IA. Ajoutez la synchronisation chiffrée dès 0\u00a0$ jusqu’à 4\u00a0membres ou 4\u00a0$\u00a0US par mois en facturation annuelle jusqu’à 20\u00a0membres, ou auto-hébergez le serveur MIT gratuitement pour toujours.',
	periodLegend: 'Période de facturation',
	periods: { year: 'Annuel', month: 'Mensuel' },
	save: 'Économisez 20\u00a0%',
	plans: {
		free: {
			name: 'Gratuit',
			summary:
				'Synchronisez un espace sur tous vos appareils, jusqu’à 4 membres.',
		},
		standard: {
			name: 'Standard',
			summary: 'Un espace partagé jusqu’à 1\u00a0Go et 20 membres.',
		},
		plus: {
			name: 'Plus',
			summary:
				'Jusqu’à 10 espaces, 20 membres chacun et fichiers jusqu’à 200\u00a0Mo.',
		},
	},
	freePrice: 'avec un compte gratuit',
	perMonth: (period, yearlyTotal) =>
		period === 'year'
			? `par mois, facturé ${yearlyTotal} par année`
			: 'par mois, facturé mensuellement',
	getPlan: (name) => `Choisir ${name}`,
	freeButton: 'Télécharger et activer la synchronisation',
	freeNote: 'Aucune information de paiement requise.',
	renewal: (period, amount) =>
		period === 'year'
			? `Se renouvelle chaque année à ${amount} plus taxes, jusqu’à ce que vous résiliiez.`
			: `Se renouvelle chaque mois à ${amount} plus taxes, jusqu’à ce que vous résiliiez.`,
	limits: (plan, size) => [
		plan.workspaces === 1
			? '1 espace de travail synchronisé'
			: `${plan.workspaces} espaces de travail synchronisés`,
		plan.storageUpgradeMb
			? `${size(plan.storageMb)} de stockage, ou ${size(plan.storageUpgradeMb)}`
			: `${size(plan.storageMb)} de stockage`,
		`Fichiers jusqu’à ${size(plan.fileMb)}`,
		`Jusqu’à ${plan.members} membres par espace de travail`,
	],
	addon: (period, monthly, yearlyTotal) =>
		period === 'year'
			? `Plus avec 100\u00a0Go\u00a0: ${monthly} par mois, facturé ${yearlyTotal} par année.`
			: `Plus avec 100\u00a0Go\u00a0: ${monthly} par mois, facturé mensuellement.`,
	addonLink: 'Choisir 100\u00a0Go',
	includedHeading: 'Inclus dans tous les forfaits',
	included: [
		'Chiffrement de bout en bout',
		'Appareils illimités et historique des versions',
		'Zéro taxe en crédits IA (vos clés ou Ollama)',
		'Accès sans frais aux espaces des autres',
	],
	finePrint: [
		'Prix en dollars américains, par compte. Notre partenaire de paiement ajoute les taxes de vente ou la TVA applicables au moment du paiement. Consultez les ',
		'conditions d’abonnement',
		' et la ',
		'politique de remboursement',
		'.',
	],
	compareHeading: 'Comparer les forfaits',
	compareRows: {
		billedYearly: 'Facturation annuelle',
		billedMonthly: 'Facturation mensuelle',
		perYear: (amount) => `${amount} par année`,
		perMonth: (amount) => `${amount} par mois`,
		workspaces: 'Espaces de travail synchronisés à vous',
		storage: 'Stockage',
		storageOr: (small, large) => `${small} ou ${large}`,
		largestFile: 'Taille maximale d’un fichier',
		members: 'Membres par espace de travail',
		devices: 'Appareils',
		unlimited: 'Illimités',
		encryption: 'Chiffrement de bout en bout',
		includedValue: 'Inclus',
	},
	compareNote: (period, amount) =>
		period === 'year'
			? `Plus avec 100\u00a0Go coûte ${amount} par année. Votre stockage compte les espaces de travail dont vous êtes propriétaire.`
			: `Plus avec 100\u00a0Go coûte ${amount} par mois. Votre stockage compte les espaces de travail dont vous êtes propriétaire.`,
	saleHeading: 'Avant d’acheter',
	saleIntro: 'Vous acceptez ces conditions quand vous payez un forfait.',
	saleSeller: 'Commerçant',
	sale: [
		{
			term: 'Service',
			detail:
				'Synchronisation chiffrée de bout en bout de vos espaces de travail Noura par nos serveurs, selon les limites du forfait choisi. Elle commence dès le paiement.',
		},
		{
			term: 'Prix',
			detail:
				'En dollars américains, par compte, comme indiqué plus haut. Notre partenaire de paiement ajoute les taxes de vente ou la TVA s’il y a lieu, et le total s’affiche avant que vous payiez. Aucuns autres frais ne s’appliquent.',
		},
		{
			term: 'Facturation et renouvellement',
			detail:
				'Vous payez d’avance, pour un mois ou pour une année. Votre forfait se renouvelle pour la même période jusqu’à ce que vous le résiliiez. Avant chaque renouvellement annuel, nous vous envoyons un rappel par courriel.',
		},
		{
			term: 'Résiliation',
			detail:
				'Résiliez en tout temps avec le bouton «\u00a0Résilier le forfait\u00a0» de votre compte ou par courriel. Votre forfait reste actif jusqu’à la fin de la période payée, puis passe au forfait Gratuit. Si vous habitez au Québec, vous pouvez plutôt choisir «\u00a0Mettre fin aujourd’hui\u00a0» et obtenir le remboursement de la partie non utilisée.',
		},
		{
			term: 'Remboursements',
			detail:
				'Vous obtenez le remboursement complet de tout paiement si vous le demandez dans les 14\u00a0jours. Dans l’Union européenne et au Royaume-Uni, vous avez 14\u00a0jours après l’achat pour vous rétracter. Tout remboursement met fin à l’abonnement et fait passer votre compte au forfait Gratuit.',
		},
		{
			term: 'Paiement',
			detail:
				'Notre partenaire de paiement perçoit le paiement et les taxes, et vous envoie votre reçu.',
		},
	],
	saleLink: 'Lire les conditions complètes',
	startKicker: 'Activer la synchronisation',
	startHeading: 'Trois étapes dans l’application.',
	steps: [
		{
			title: 'Installer Noura',
			body: 'Téléchargez l’application et ouvrez un dossier d’espace de travail.',
		},
		{
			title: 'Vous connecter',
			body: 'L’application est en anglais pour l’instant. Dans Settings > Account, choisissez «\u00a0Sign in with your browser\u00a0». Un nouveau compte commence avec le forfait Gratuit.',
		},
		{
			title: 'Activer la synchronisation',
			body: 'Dans Settings > Sync and devices, choisissez «\u00a0Turn on sync\u00a0».',
		},
	],
	faqKicker: 'FAQ',
	faqHeading: 'Questions sur les tarifs, l’IA et la synchro.',
	faqMore: 'Une autre question? Écrivez à',
	faqs: [
		{
			question: 'Dois-je payer Noura pour des crédits IA ou les Orbs\u00a0?',
			answer:
				'Non. Le Chat interactif, les Orbs autonomes, les extensions intégrées et le MCP bidirectionnel sont inclus gratuitement dans l’application de bureau sous licence MIT. Branchez vos clés API pour plus de 300 fournisseurs, utilisez ChatGPT Plus ou Pro ou lancez Ollama hors ligne. Noura n’ajoute aucune marge sur les jetons et ne vend aucun forfait de crédits IA.',
		},
		{
			question: 'Ai-je besoin d’un compte\u00a0?',
			answer:
				'Pas pour l’application. Noura fonctionne hors ligne, sans compte. La synchronisation hébergée exige un compte gratuit\u00a0: une adresse courriel, avec une clé d’accès ou des liens de connexion envoyés par courriel.',
		},
		{
			question: 'Qu’est-ce qui compte dans mon stockage\u00a0?',
			answer:
				'Les fichiers chiffrés des espaces de travail dont vous êtes propriétaire, historique des versions compris. Un espace de travail que vous rejoignez compte dans le stockage de son propriétaire, pas dans le vôtre.',
		},
		{
			question: 'Puis-je partager un espace sans payer par siège\u00a0?',
			answer:
				'Oui. Invitez des personnes depuis l’application. Rejoindre l’espace de quelqu’un d’autre est gratuit sur les trois forfaits et n’utilise pas votre stockage. Un propriétaire sur Gratuit accueille jusqu’à 4\u00a0membres, et sur Standard (4\u00a0$\u00a0US/mois annuel) ou Plus (8\u00a0$\u00a0US/mois annuel), jusqu’à 20.',
		},
		{
			question: 'Que se passe-t-il si je dépasse ma limite\u00a0?',
			answer:
				'Si vous utilisez plus de stockage que votre forfait n’en comprend, la synchronisation met les nouvelles modifications en attente jusqu’à ce que vous libériez de l’espace ou changiez de forfait. Vos fichiers restent sur votre ordinateur, et vous pouvez continuer à y travailler. Si vous possédez plus d’espaces de travail qu’un forfait plus petit n’en permet, les espaces en trop passent en lecture seule et sont fermés après 90\u00a0jours, à moins que vous changiez de forfait. Les membres gardent leurs dossiers locaux.',
		},
		{
			question: 'Comment résilier, et puis-je être remboursé\u00a0?',
			answer:
				'Résiliez en tout temps avec le bouton «\u00a0Résilier le forfait\u00a0» de votre compte sur sync.noura.app. Votre forfait reste actif jusqu’à la fin de la période payée, puis passe au forfait Gratuit. Si vous habitez au Québec, vous pouvez plutôt choisir «\u00a0Mettre fin aujourd’hui\u00a0» et obtenir le remboursement de la partie non utilisée. Si vous le demandez dans les 14\u00a0jours suivant un paiement, nous le remboursons en entier, et votre compte passe au forfait Gratuit.',
			link: {
				label: 'Politique de remboursement',
				target: { route: 'refunds' },
			},
		},
		{
			question: 'Les prix incluent-ils les taxes\u00a0?',
			answer:
				'Non. Les prix sont en dollars américains, par compte, et notre partenaire de paiement ajoute les taxes de vente ou la TVA applicables au moment du paiement.',
		},
		{
			question: 'Puis-je héberger la synchronisation moi-même\u00a0?',
			answer:
				'Oui. Le serveur de synchronisation est libre, sous licence MIT, comme l’application. Installez-le sur votre propre machine gratuitement pour toujours; ces forfaits hébergés ne s’appliquent alors pas.',
			link: {
				label: 'Guide d’auto-hébergement (en anglais)',
				target: { href: 'selfHosting' },
			},
		},
		{
			question: 'Pouvez-vous lire mon espace de travail\u00a0?',
			answer:
				'Non. Vos appareils chiffrent chaque fichier avant qu’il ne les quitte, et les clés restent sur vos appareils et ceux de vos membres. Le serveur conserve des données chiffrées et ce qu’il lui faut pour les synchroniser, comme leur taille et la liste des membres d’un espace de travail.',
			link: {
				label: 'Politique de confidentialité',
				target: { route: 'privacy' },
			},
		},
	],
};

const es: PricingCopy = {
	title: 'Precios: app MIT gratis, cero recargo IA y sincronización cifrada · Noura',
	description:
		'La app de escritorio MIT, los plugins, Chat y Orbs con tus claves u Ollama son gratis y sin recargo por créditos de IA. Sincronización cifrada desde $0 (4 miembros), $4 USD/mes anual (20 miembros) o autoalojamiento gratis.',
	kicker: 'Precios',
	heading: ['App y agentes de IA gratis.', 'Sincronización cifrada opcional.'],
	intro:
		'La aplicación de escritorio MIT, todos los plugins integrados y Chat y Orbs con tus propias claves API u Ollama cuestan $0, con cero recargo por créditos de IA. Añade sincronización cifrada de extremo a extremo desde $0 hasta para 4 miembros o $4 USD al mes con facturación anual hasta para 20, o autoaloja el servidor MIT gratis para siempre.',
	periodLegend: 'Periodo de facturación',
	periods: { year: 'Anual', month: 'Mensual' },
	save: 'Ahorra 20%',
	plans: {
		free: {
			name: 'Gratis',
			summary:
				'Sincroniza un espacio en dispositivos ilimitados y hasta 4 miembros.',
		},
		standard: {
			name: 'Estándar',
			summary: 'Un espacio compartido de hasta 1 GB y 20 miembros.',
		},
		plus: {
			name: 'Plus',
			summary: 'Hasta 10 espacios, 20 miembros cada uno y archivos de hasta 200 MB.',
		},
	},
	freePrice: 'con una cuenta gratuita',
	perMonth: (period, yearlyTotal) =>
		period === 'year'
			? `al mes, facturado al año en ${yearlyTotal}`
			: 'al mes, facturado mensualmente',
	getPlan: (name) => `Elegir ${name}`,
	freeButton: 'Descargar y activar sincronización',
	freeNote: 'No se requieren datos de pago.',
	renewal: (period, amount) =>
		period === 'year'
			? `Se renueva cada año por ${amount} más impuestos hasta que canceles.`
			: `Se renueva cada mes por ${amount} más impuestos hasta que canceles.`,
	limits: (plan, size) => [
		plan.workspaces === 1
			? '1 espacio de trabajo sincronizado'
			: `${plan.workspaces} espacios de trabajo sincronizados`,
		plan.storageUpgradeMb
			? `${size(plan.storageMb)} de almacenamiento, o ${size(plan.storageUpgradeMb)}`
			: `${size(plan.storageMb)} de almacenamiento`,
		`Archivos de hasta ${size(plan.fileMb)}`,
		`Hasta ${plan.members} miembros por espacio de trabajo`,
	],
	addon: (period, monthly, yearlyTotal) =>
		period === 'year'
			? `Plus con 100 GB: ${monthly} al mes, facturado al año en ${yearlyTotal}.`
			: `Plus con 100 GB: ${monthly} al mes, facturado mensualmente.`,
	addonLink: 'Elegir 100 GB',
	includedHeading: 'Todos los planes incluyen',
	included: [
		'Cifrado de extremo a extremo',
		'Dispositivos ilimitados e historial de versiones',
		'Cero recargo por créditos de IA (tus claves u Ollama)',
		'Unirte gratis a espacios de otras personas',
	],
	finePrint: [
		'Precios en dólares estadounidenses, por cuenta. Nuestro socio de pagos añade impuestos de venta o IVA al finalizar la compra cuando corresponde. Consulta los ',
		'términos de suscripción',
		' y la ',
		'política de reembolso',
		'.',
	],
	compareHeading: 'Comparar planes',
	compareRows: {
		billedYearly: 'Facturación anual',
		billedMonthly: 'Facturación mensual',
		perYear: (amount) => `${amount} al año`,
		perMonth: (amount) => `${amount} al mes`,
		workspaces: 'Espacios sincronizados propios',
		storage: 'Almacenamiento',
		storageOr: (small, large) => `${small} o ${large}`,
		largestFile: 'Archivo máximo',
		members: 'Miembros por espacio',
		devices: 'Dispositivos',
		unlimited: 'Ilimitados',
		encryption: 'Cifrado de extremo a extremo',
		includedValue: 'Incluido',
	},
	compareNote: (period, amount) =>
		period === 'year'
			? `Plus con 100 GB cuesta ${amount} al año. Tu almacenamiento cuenta los espacios de trabajo que te pertenecen.`
			: `Plus con 100 GB cuesta ${amount} al mes. Tu almacenamiento cuenta los espacios de trabajo que te pertenecen.`,
	saleHeading: 'Antes de comprar',
	saleIntro: 'Al pagar un plan aceptas estas condiciones.',
	saleSeller: 'Vendedor',
	sale: [
		{
			term: 'Servicio',
			detail:
				'Sincronización cifrada de extremo a extremo de tus espacios de Noura mediante nuestros servidores, según los límites del plan elegido. Empieza en cuanto completas el pago.',
		},
		{
			term: 'Precio',
			detail:
				'En dólares estadounidenses, por cuenta, tal como se muestra arriba. Nuestro socio de pagos añade impuestos de venta o IVA cuando corresponde y muestra el total antes de pagar. No hay cargos adicionales.',
		},
		{
			term: 'Facturación y renovación',
			detail:
				'Pagas por adelantado un mes o un año. Tu plan se renueva por el mismo periodo hasta que lo canceles. Antes de cada renovación anual enviamos un recordatorio por correo electrónico.',
		},
		{
			term: 'Cancelación',
			detail:
				'Cancela en cualquier momento con el botón "Cancel plan" en tu cuenta o por correo electrónico. Tu plan sigue activo hasta el final del periodo pagado y luego pasa a Gratis. Si vives en Quebec, puedes elegir "End today" y recibir el reembolso de la parte no usada.',
		},
		{
			term: 'Reembolsos',
			detail:
				'Recibes el reembolso completo de cualquier cargo si lo pides dentro de los 14 días. Los consumidores en la Unión Europea y el Reino Unido tienen 14 días desde la compra para desistir. Cualquier reembolso termina la suscripción y pasa tu cuenta a Gratis.',
		},
		{
			term: 'Pago',
			detail:
				'Nuestro socio de pagos procesa el cobro, calcula los impuestos y te envía el recibo al completar la compra.',
		},
	],
	saleLink: 'Leer los términos completos',
	startKicker: 'Empieza a sincronizar',
	startHeading: 'Tres pasos en la aplicación.',
	steps: [
		{
			title: 'Instala Noura',
			body: 'Descarga la aplicación y abre una carpeta como espacio de trabajo.',
		},
		{
			title: 'Inicia sesión',
			body: 'La aplicación está en inglés por ahora. En Settings > Account, elige "Sign in with your browser". Cada cuenta nueva empieza en el plan Gratis.',
		},
		{
			title: 'Activa la sincronización',
			body: 'En Settings > Sync and devices, elige "Turn on sync".',
		},
	],
	faqKicker: 'FAQ',
	faqHeading: 'Preguntas sobre precios, IA y sincronización.',
	faqMore: '¿Tienes otra duda? Escribe a',
	faqs: [
		{
			question: '¿Tengo que pagar a Noura por créditos de IA u Orbs?',
			answer:
				'No. El Chat interactivo, los Orbs autónomos, los plugins integrados y el MCP bidireccional vienen incluidos gratis en la aplicación de escritorio bajo licencia MIT. Conecta tus propias claves API para más de 300 proveedores, inicia sesión con ChatGPT Plus o Pro o corre Ollama sin conexión. Noura añade cero recargo por tokens y no vende paquetes de créditos de IA.',
		},
		{
			question: '¿Necesito una cuenta?',
			answer:
				'No para la aplicación. Noura funciona sin conexión y sin cuenta. La sincronización alojada requiere una cuenta gratuita: un correo electrónico, más una llave de acceso o enlaces de inicio de sesión por correo.',
		},
		{
			question: '¿Qué cuenta dentro de mi almacenamiento?',
			answer:
				'Los archivos cifrados de los espacios de trabajo que te pertenecen, incluido su historial de versiones. Un espacio al que te unes cuenta en el almacenamiento de su propietario, no en el tuyo.',
		},
		{
			question: '¿Puedo compartir un espacio sin pagar por asiento?',
			answer:
				'Sí. Invita a otras personas desde la aplicación. Unirse al espacio de alguien más es gratis en los tres planes y no consume tu almacenamiento. Un titular en Gratis puede invitar hasta a 4 miembros, y en Estándar ($4 USD/mes anual) o Plus ($8 USD/mes anual), hasta a 20.',
		},
		{
			question: '¿Qué pasa si supero mi límite?',
			answer:
				'Si usas más almacenamiento del que incluye tu plan, la sincronización pausa los cambios nuevos hasta que liberes espacio o subas de plan. Tus archivos siguen en tu equipo y puedes continuar trabajando en ellos. Si tienes más espacios propios de los que permite un plan menor, los adicionales pasan a solo lectura y se cierran tras 90 días salvo que cambies de plan. Los miembros conservan sus carpetas locales.',
		},
		{
			question: '¿Cómo cancelo y puedo pedir un reembolso?',
			answer:
				'Cancela en cualquier momento con el botón "Cancel plan" en tu cuenta en sync.noura.app. Tu plan sigue activo hasta el final del periodo pagado y luego pasa a Gratis. Si vives en Quebec, puedes elegir "End today" y recibir el reembolso de la parte no usada. Si pides un reembolso dentro de los 14 días posteriores a un cobro, devolvemos el monto completo y tu cuenta pasa a Gratis.',
			link: { label: 'Política de reembolso', target: { route: 'refunds' } },
		},
		{
			question: '¿Los precios incluyen impuestos?',
			answer:
				'No. Los precios están en dólares estadounidenses, por cuenta, y nuestro socio de pagos añade impuestos de venta o IVA al finalizar la compra cuando corresponde.',
		},
		{
			question: '¿Puedo alojar la sincronización por mi cuenta?',
			answer:
				'Sí. El servidor de sincronización es de código abierto bajo licencia MIT, igual que la aplicación. Ejecútalo gratis en tu propio servidor para siempre y estos planes alojados no se aplican.',
			link: {
				label: 'Guía de autoalojamiento',
				target: { href: 'selfHosting' },
			},
		},
		{
			question: '¿Pueden leer mi espacio de trabajo?',
			answer:
				'No. Tus dispositivos cifran cada archivo antes de enviarlo, y las claves permanecen en tus dispositivos y en los de tus miembros. El servidor guarda datos cifrados y la información necesaria para sincronizarlos, como tamaños y miembros del espacio.',
			link: {
				label: 'Política de privacidad',
				target: { route: 'privacy' },
			},
		},
	],
};

export const pricingCopy = { en, fr, es } satisfies Record<Locale, PricingCopy>;
