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
	title: 'Free Desktop App & Encrypted Sync Pricing · Noura',
	description:
		'The Noura app is free. Sync is optional and end-to-end encrypted: Free with 100 MB, Standard from $4 a month, and Plus from $8 a month, in US dollars.',
	kicker: 'Pricing',
	heading: ['The app is free.', 'Sync is optional.'],
	intro:
		'The app runs offline and costs nothing. Add end-to-end encrypted sync to keep your workspaces on all your computers and share them with the people you invite.',
	periodLegend: 'Billing period',
	periods: { year: 'Yearly', month: 'Monthly' },
	save: 'Save 20%',
	plans: {
		free: { name: 'Free', summary: 'Sync one workspace on all your devices.' },
		standard: {
			name: 'Standard',
			summary: 'For one workspace that has outgrown 100 MB.',
		},
		plus: {
			name: 'Plus',
			summary: 'For several workspaces, or files up to 200 MB.',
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
		'Unlimited devices',
		'Version history, kept within your storage',
		'Joining other people’s workspaces, free',
	],
	finePrint: [
		'Prices in US dollars, per person. Our payment partner adds sales tax or VAT at checkout where it applies. Read the ',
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
				'In US dollars, per person, as listed above. Our payment partner adds sales tax or VAT where it applies, and checkout shows the total before you pay. There are no other fees.',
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
	faqHeading: 'Questions about sync.',
	faqMore: 'Something else? Email',
	faqs: [
		{
			question: 'Do I need an account?',
			answer:
				'Not for the app. Noura works offline with no account. Sync needs a free account: an email address, plus a passkey or email sign-in links.',
		},
		{
			question: 'What counts toward my storage?',
			answer:
				'The encrypted files of the workspaces you own, including their version history. A workspace you join counts toward its owner’s storage, not yours.',
		},
		{
			question: 'Can I share a workspace?',
			answer:
				'Yes. Invite people from the app. Joining someone else’s workspace is free on all three plans and uses none of your storage. A Free workspace holds up to 4 members, and a Standard or Plus workspace up to 20.',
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
				'No. Prices are in US dollars, per person, and our payment partner adds sales tax or VAT at checkout where it applies.',
		},
		{
			question: 'Can I host sync myself?',
			answer:
				'Yes. The sync server is open source under the MIT license, like the app. Run it on your own machine and these plans don’t apply.',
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
	title: 'Tarifs : application gratuite et synchro chiffrée · Noura',
	description:
		'Application Noura gratuite et libre. Synchronisation chiffrée facultative : Gratuit (100 Mo), Standard dès 4 $ US/mois et Plus dès 8 $ US/mois.',
	kicker: 'Tarifs',
	heading: [
		'L’application est gratuite.',
		'La synchronisation est facultative.',
	],
	intro:
		'L’application fonctionne hors ligne et ne coûte rien. Ajoutez la synchronisation chiffrée de bout en bout pour retrouver vos espaces de travail sur tous vos ordinateurs et les partager avec les personnes que vous invitez.',
	periodLegend: 'Période de facturation',
	periods: { year: 'Annuel', month: 'Mensuel' },
	save: 'Économisez 20 %',
	plans: {
		free: {
			name: 'Gratuit',
			summary: 'Synchronisez un espace de travail sur tous vos appareils.',
		},
		standard: {
			name: 'Standard',
			summary: 'Pour un espace de travail qui dépasse 100\u00a0Mo.',
		},
		plus: {
			name: 'Plus',
			summary:
				'Pour plusieurs espaces de travail, ou des fichiers jusqu’à 200\u00a0Mo.',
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
			? `Plus avec 100 Go : ${monthly} par mois, facturé ${yearlyTotal} par année.`
			: `Plus avec 100 Go : ${monthly} par mois, facturé mensuellement.`,
	addonLink: 'Choisir 100 Go',
	includedHeading: 'Inclus dans tous les forfaits',
	included: [
		'Chiffrement de bout en bout',
		'Appareils illimités',
		'Historique des versions, compris dans votre stockage',
		'Accès sans frais aux espaces de travail des autres',
	],
	finePrint: [
		'Prix en dollars américains, par personne. Notre partenaire de paiement ajoute les taxes de vente ou la TVA applicables au moment du paiement. Consultez les ',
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
			? `Plus avec 100 Go coûte ${amount} par année. Votre stockage compte les espaces de travail dont vous êtes propriétaire.`
			: `Plus avec 100 Go coûte ${amount} par mois. Votre stockage compte les espaces de travail dont vous êtes propriétaire.`,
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
				'En dollars américains, par personne, comme indiqué plus haut. Notre partenaire de paiement ajoute les taxes de vente ou la TVA s’il y a lieu, et le total s’affiche avant que vous payiez. Aucuns autres frais ne s’appliquent.',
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
				'Vous obtenez le remboursement complet de tout paiement si vous le demandez dans les 14 jours. Dans l’Union européenne et au Royaume-Uni, vous avez 14\u00a0jours après l’achat pour vous rétracter. Tout remboursement met fin à l’abonnement et fait passer votre compte au forfait Gratuit.',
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
			body: 'L’application est en anglais pour l’instant. Dans Settings > Account, choisissez « Sign in with your browser ». Un nouveau compte commence avec le forfait Gratuit.',
		},
		{
			title: 'Activer la synchronisation',
			body: 'Dans Settings > Sync and devices, choisissez « Turn on sync ».',
		},
	],
	faqKicker: 'FAQ',
	faqHeading: 'Questions sur la synchronisation.',
	faqMore: 'Une autre question? Écrivez à',
	faqs: [
		{
			question: 'Ai-je besoin d’un compte?',
			answer:
				'Pas pour l’application. Noura fonctionne hors ligne, sans compte. La synchronisation exige un compte gratuit : une adresse courriel, avec une clé d’accès ou des liens de connexion envoyés par courriel.',
		},
		{
			question: 'Qu’est-ce qui compte dans mon stockage?',
			answer:
				'Les fichiers chiffrés des espaces de travail dont vous êtes propriétaire, historique des versions compris. Un espace de travail que vous rejoignez compte dans le stockage de son propriétaire, pas dans le vôtre.',
		},
		{
			question: 'Puis-je partager un espace de travail?',
			answer:
				'Oui. Invitez des personnes depuis l’application. Rejoindre l’espace de travail de quelqu’un d’autre est gratuit avec les trois forfaits et n’utilise pas votre stockage. Un espace Gratuit accueille jusqu’à 4 membres, et un espace Standard ou Plus, jusqu’à 20.',
		},
		{
			question: 'Que se passe-t-il si je dépasse ma limite?',
			answer:
				'Si vous utilisez plus de stockage que votre forfait n’en comprend, la synchronisation met les nouvelles modifications en attente jusqu’à ce que vous libériez de l’espace ou changiez de forfait. Vos fichiers restent sur votre ordinateur, et vous pouvez continuer à y travailler. Si vous possédez plus d’espaces de travail qu’un forfait plus petit n’en permet, les espaces en trop passent en lecture seule et sont fermés après 90\u00a0jours, à moins que vous changiez de forfait. Les membres gardent leurs dossiers locaux.',
		},
		{
			question: 'Comment résilier, et puis-je être remboursé?',
			answer:
				'Résiliez en tout temps avec le bouton «\u00a0Résilier le forfait\u00a0» de votre compte sur sync.noura.app. Votre forfait reste actif jusqu’à la fin de la période payée, puis passe au forfait Gratuit. Si vous habitez au Québec, vous pouvez plutôt choisir «\u00a0Mettre fin aujourd’hui\u00a0» et obtenir le remboursement de la partie non utilisée. Si vous le demandez dans les 14 jours suivant un paiement, nous le remboursons en entier, et votre compte passe au forfait Gratuit.',
			link: {
				label: 'Politique de remboursement',
				target: { route: 'refunds' },
			},
		},
		{
			question: 'Les prix incluent-ils les taxes?',
			answer:
				'Non. Les prix sont en dollars américains, par personne, et notre partenaire de paiement ajoute les taxes de vente ou la TVA applicables au moment du paiement.',
		},
		{
			question: 'Puis-je héberger la synchronisation moi-même?',
			answer:
				'Oui. Le serveur de synchronisation est libre, sous licence MIT, comme l’application. Installez-le sur votre propre machine; ces forfaits ne s’appliquent alors pas.',
			link: {
				label: 'Guide d’auto-hébergement (en anglais)',
				target: { href: 'selfHosting' },
			},
		},
		{
			question: 'Pouvez-vous lire mon espace de travail?',
			answer:
				'Non. Vos appareils chiffrent chaque fichier avant qu’il ne les quitte, et les clés restent sur vos appareils et ceux de vos membres. Le serveur conserve des données chiffrées et ce qu’il lui faut pour les synchroniser, comme leur taille et la liste des membres d’un espace de travail.',
			link: {
				label: 'Politique de confidentialité',
				target: { route: 'privacy' },
			},
		},
	],
};

export const pricingCopy = { en, fr } satisfies Record<Locale, PricingCopy>;
