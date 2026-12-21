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

const es: PricingCopy = {
	title: 'Precios: app gratuita y sincronización cifrada · Noura',
	description:
		'La aplicación de Noura es gratis. La sincronización es opcional y cifrada de extremo a extremo: Gratis con 100 MB, Estándar desde $4 USD al mes y Plus desde $8 USD al mes.',
	kicker: 'Precios',
	heading: ['La aplicación es gratis.', 'La sincronización es opcional.'],
	intro:
		'La aplicación funciona sin conexión y no cuesta nada. Añade sincronización cifrada de extremo a extremo para mantener tus espacios de trabajo en todos tus equipos y compartirlos con quienes invites.',
	periodLegend: 'Periodo de facturación',
	periods: { year: 'Anual', month: 'Mensual' },
	save: 'Ahorra 20%',
	plans: {
		free: {
			name: 'Gratis',
			summary: 'Sincroniza un espacio de trabajo en todos tus dispositivos.',
		},
		standard: {
			name: 'Estándar',
			summary: 'Para un espacio de trabajo que ya superó los 100 MB.',
		},
		plus: {
			name: 'Plus',
			summary: 'Para varios espacios de trabajo o archivos de hasta 200 MB.',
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
		'Dispositivos ilimitados',
		'Historial de versiones dentro de tu almacenamiento',
		'Unirte gratis a espacios de otras personas',
	],
	finePrint: [
		'Precios en dólares estadounidenses, por persona. Nuestro socio de pagos añade impuestos de venta o IVA al finalizar la compra cuando corresponde. Consulta los ',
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
				'En dólares estadounidenses, por persona, tal como se muestra arriba. Nuestro socio de pagos añade impuestos de venta o IVA cuando corresponde y muestra el total antes de pagar. No hay cargos adicionales.',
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
	faqHeading: 'Preguntas sobre la sincronización.',
	faqMore: '¿Tienes otra duda? Escribe a',
	faqs: [
		{
			question: '¿Necesito una cuenta?',
			answer:
				'No para la aplicación. Noura funciona sin conexión y sin cuenta. La sincronización requiere una cuenta gratuita: un correo electrónico, más una llave de acceso o enlaces de inicio de sesión por correo.',
		},
		{
			question: '¿Qué cuenta dentro de mi almacenamiento?',
			answer:
				'Los archivos cifrados de los espacios de trabajo que te pertenecen, incluido su historial de versiones. Un espacio al que te unes cuenta en el almacenamiento de su propietario, no en el tuyo.',
		},
		{
			question: '¿Puedo compartir un espacio de trabajo?',
			answer:
				'Sí. Invita a otras personas desde la aplicación. Unirse al espacio de alguien más es gratis en los tres planes y no consume tu almacenamiento. Un espacio Gratis admite hasta 4 miembros, y uno Estándar o Plus hasta 20.',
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
				'No. Los precios están en dólares estadounidenses, por persona, y nuestro socio de pagos añade impuestos de venta o IVA al finalizar la compra cuando corresponde.',
		},
		{
			question: '¿Puedo alojar la sincronización por mi cuenta?',
			answer:
				'Sí. El servidor de sincronización es de código abierto bajo licencia MIT, igual que la aplicación. Ejecútalo en tu propio servidor y estos planes no se aplican.',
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
