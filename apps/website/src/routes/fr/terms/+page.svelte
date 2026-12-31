<script lang="ts">
	import { resolve } from '$app/paths';
	import LegalPage from '$lib/components/LegalPage.svelte';
	import { addressFr } from '$lib/legal-address';
	import { siteConfig } from '$lib/site-config';

	const legal = siteConfig.legal;
	const processor = legal.paymentProcessor;
	const email = legal.contactEmail;
</script>

<LegalPage
	locale="fr"
	title="Conditions générales"
	description="Les règles d’utilisation du site Noura, de l’application de bureau et de la synchronisation Noura, y compris les abonnements, la résiliation et les remboursements."
	path="fr/terms/"
>
	<p class="note">
		L’application Noura est gratuite, libre et en version alpha. Gardez des
		copies de sauvegarde de vos fichiers. La synchronisation est facultative.
		Les forfaits payants se renouvellent jusqu’à ce que vous les résiliiez, et
		vous pouvez obtenir un remboursement complet dans les 14&nbsp;jours suivant
		tout paiement.
	</p>

	<h2 id="agreement">1. Entente</h2>
	<p>
		Les présentes conditions forment une entente entre vous et {legal.entity} (« Noura
		», « nous »). Elles couvrent le site noura.app, l’application de bureau Noura
		pour macOS, Windows et Linux que vous téléchargez chez nous et la synchronisation
		Noura, le service hébergé à sync.noura.app. En utilisant l’un ou l’autre, vous
		acceptez ces conditions. Si vous ne les acceptez pas, ne les utilisez pas.
	</p>
	<p>
		Ces conditions existent en français et en anglais. Si vous habitez au
		Québec, nous vous remettons la version française en premier, et vous
		choisissez expressément si la version anglaise vous lie. En cas d’écart
		entre les deux versions, celle qui vous est la plus favorable s’applique.
	</p>

	<h2 id="merchant">2. Qui nous sommes</h2>
	<p>
		{legal.entity}, {addressFr}.
		{#if legal.phone}Téléphone&nbsp;: {legal.phone}.{/if}
		Écrivez à <a href={`mailto:${email}`}>{email}</a> pour le soutien, la facturation,
		les remboursements, les plaintes et toute autre question sur ces conditions.
	</p>

	<h2 id="license">3. La licence du logiciel</h2>
	<p>
		Le code source de Noura, y compris le serveur de synchronisation, est offert
		sous la <a href={`${siteConfig.githubUrl}/blob/main/LICENSE`}>licence MIT</a
		>. Cette licence régit la façon dont vous pouvez utiliser, copier, modifier
		et partager le code. Ces conditions ne restreignent pas les droits qu’elle
		vous accorde. Elles ajoutent des règles pour le site, pour les versions que
		nous publions et pour le service de synchronisation que nous exploitons.
	</p>

	<h2 id="alpha">4. Logiciel en version alpha</h2>
	<p>
		Noura est encore en développement. Des fonctions peuvent changer, se briser
		ou disparaître, et des bogues peuvent toucher vos fichiers. Cela comprend
		les fonctions d’IA, les Orbs, les extensions et les outils qui exécutent des
		commandes ou utilisent un navigateur. Faites vos propres copies de
		sauvegarde. L’application enregistre votre espace de travail sous forme de
		fichiers ordinaires, alors votre outil de sauvegarde habituel convient.
	</p>

	<h2 id="updates">5. Mises à jour</h2>
	<p>
		L’application de bureau vérifie s’il existe une nouvelle version et la
		télécharge en arrière-plan. Elle n’installe une mise à jour qu’une fois que
		vous choisissez de redémarrer. Nous signons chaque mise à jour, et
		l’application refuse celles qui n’ont pas de signature valide. À partir de
		la version 0.8.0, les paquets Linux <code>.deb</code> et <code>.rpm</code> se mettent à
		jour par le gestionnaire de paquets de votre système. Pour les versions plus
		anciennes, installez la nouvelle depuis le site. Les mises à jour peuvent modifier des fonctions et des
		comportements, et les présentes conditions couvrent l’application mise à jour.
	</p>

	<h2 id="content">6. Votre contenu</h2>
	<p>
		Tout ce que vous créez dans Noura vous appartient, y compris vos notes, vos
		tâches, vos projets, vos clavardages, vos plans, les fichiers de vos Orbs et
		les fiches d’exécution. Nous ne revendiquons aucun droit sur ce contenu.
		Quand vous activez la synchronisation, vos appareils chiffrent votre espace
		de travail avant de le téléverser, et la seule copie que nous conservons est
		cette copie chiffrée, que nous ne pouvons pas lire. Vous êtes responsable du
		contenu de votre espace de travail, des Orbs que vous créez ou activez, des
		actions que vous approuvez ou laissez les Orbs prendre, des personnes que
		vous y invitez et de ce que vous choisissez d’envoyer à des fournisseurs
		d’IA, à des sites Web ou à d’autres outils. Si vous créez un lien de
		partage, quiconque a le lien peut lire l’instantané de cette note jusqu’à ce
		que le lien expire ou soit révoqué; vous êtes responsable des personnes à
		qui vous le donnez.
	</p>

	<h2 id="ai-orbs">7. Fonctions d’IA et Orbs</h2>
	<p>
		Les fonctions d’IA de Noura se connectent au fournisseur d’IA que vous
		choisissez. L’IA peut lire des fichiers, modifier votre espace de travail,
		faire des recherches sur le Web, ouvrir des pages Web, exécuter des
		commandes et appeler des outils par l’entremise d’Orbs et d’extensions. Les
		réponses et les actions de l’IA peuvent être erronées, incomplètes ou
		nuisibles, et aucune IA n’est sans erreur. Relisez les réponses, les
		approbations et les modifications avant de vous y fier. Vous êtes
		responsable des demandes que vous envoyez, des approbations que vous donnez
		et de l’usage que vous faites des réponses et des actions des fonctions d’IA
		et des Orbs.
	</p>
	<p>
		Vous choisissez votre fournisseur ainsi que son compte, sa clé ou son
		forfait, et vous payez ses frais. Les conditions et la politique de
		confidentialité du fournisseur s’appliquent à votre utilisation. Noura
		envoie au fournisseur le contenu décrit dans la politique de
		confidentialité, comme vos messages, les fichiers <code>AGENTS.md</code>,
		les Agent Skills activées, les instructions et la mémoire d’un Orb, les
		plans, ainsi que les fichiers et le contenu Web qu’une exécution lit.
	</p>
	<p>
		Un Orb s’exécute sur votre appareil pendant que Noura est ouvert, et des
		déclencheurs peuvent le démarrer selon un horaire ou après un événement.
		Vous définissez ce que chaque Orb peut faire par son fichier, ses dossiers,
		hôtes, outils et déclencheurs, et par les autorisations que vous signez. En
		mode Auto, les lectures et les modifications que vous pouvez annuler
		s’exécutent dans ce périmètre, et Noura demande avant les actions
		conséquentes comme supprimer des fichiers, sortir de ce périmètre, contacter
		un nouvel hôte ou un nouveau site, ou dépenser de l’argent. Le mode Ask
		demande aussi avant les modifications réversibles. L’accès complet (Full
		access) exécute les outils et les commandes sans demander, sauf pour les
		paiements ou les achats; ses commandes s’exécutent avec votre compte et vos
		permissions, hors du bac à sable et de l’espace de travail de Noura, peuvent
		atteindre le réseau directement et ne sont pas couvertes par Undo run. Sur
		un ordinateur où Noura ne peut pas isoler les commandes dans un bac à sable,
		chaque commande demande d’abord votre accord dans tous les modes sauf
		l’accès complet. Vérifiez chaque approbation et refusez tout ce que vous ne
		comprenez pas ou ne voulez pas.
	</p>
	<p>
		Les commandes s’exécutent par défaut dans un bac à sable du système
		d’exploitation, et les commandes isolées n’atteignent le réseau que par le
		mandataire (proxy) de Noura. Les outils téléchargés comme Chrome for
		Testing, Python, uv et Node sont des logiciels de tiers régis par leurs
		propres licences. Le navigateur utilisé par un Orb ou un clavardage est un profil Chrome for
		Testing distinct sur votre appareil, avec ses propres témoins et données de
		sites. Noura masque les champs de mot de passe, de carte de paiement et de
		code à usage unique à l’IA et met l’exécution en pause pour que vous vous
		connectiez ou payiez vous-même, mais vous demeurez responsable de ce que
		fait le navigateur et du respect des conditions des sites que vous utilisez.
		L’accès automatisé, l’extraction de données, la messagerie, les achats et
		les actions sur des comptes peuvent être restreints par les conditions d’un
		site ou par la loi.
	</p>
	<p>
		La recherche sur le Web et la lecture de pages passent par la recherche
		propre à votre fournisseur ou par des services sans clé comme Exa, Parallel
		et Tavily, et lisent des pages de sites tiers. Nous ne contrôlons ni ces
		services ni ces sites, et nous ne garantissons pas que les résultats de
		recherche, le contenu des pages ou les liens soient exacts, complets ou
		sûrs. Leurs conditions et politiques de confidentialité s’appliquent.
	</p>
	<p>
		Si vous connectez un assistant d’IA externe par le Model Context Protocol
		(MCP), ou appelez des outils externes par une extension, cet outil peut lire
		et modifier votre espace de travail sur votre appareil. Noura ne vous
		demande pas votre accord avant chaque action MCP; connectez seulement des
		assistants et des outils en qui vous avez confiance, et lisez leurs
		conditions et politiques de confidentialité.
	</p>
	<p>
		Chaque exécution a des limites sur les réponses, le temps de travail, les
		jetons et les appels refusés, et s’arrête pour vous quand elle en atteint
		une ou quand elle vous pose une question. Quand une conversation dépasse la
		fenêtre de contexte du modèle, Noura résume les messages plus anciens et
		envoie ce résumé au fournisseur à leur place; les messages d’origine restent
		dans vos fichiers de conversation. Undo run annule les modifications de
		fichiers qu’une exécution a consignées, sauf si vous avez modifié le fichier
		depuis, et ne couvre pas les commandes en accès complet.
	</p>
	<p>
		Si vous utilisez la dictée ou la transcription, Noura enregistre votre
		microphone, et la transcription peut enregistrer le son du système, puis
		transcrit la parole sur votre appareil. Le résumé d’une réunion envoie la
		transcription et vos notes au fournisseur d’IA de votre choix. Vous êtes
		responsable d’avoir le droit d’enregistrer les personnes et les
		conversations que vous enregistrez.
	</p>

	<h2 id="accounts">8. Votre compte de synchronisation</h2>
	<p>
		L’application ne demande aucun compte. La synchronisation, oui. Vous vous
		connectez avec une adresse courriel, en plus d’une clé d’accès ou de liens
		de connexion envoyés par courriel. Un compte est destiné à une seule
		personne. Protégez votre courriel, vos appareils et votre trousse de
		récupération&nbsp;: quiconque les contrôle peut accéder à votre compte ou à
		vos données.
	</p>
	<p>
		Vos appareils et toute trousse de récupération que vous exportez détiennent
		les clés de vos données synchronisées. Les clés d’accès que vous utilisez
		sur les pages de compte restent sur votre appareil ou votre
		authentificateur; nous conservons leurs clés publiques. Si vous exportez une
		trousse de récupération, gardez son fichier et son secret séparés&nbsp;:
		quiconque détient les deux peut déchiffrer vos données synchronisées et
		récupérer un appareil dans votre compte. Si vous perdez tous vos appareils
		et votre trousse de récupération, nous ne pouvons pas déchiffrer vos données
		synchronisées pour vous. Vos fichiers restent sur tout ordinateur qui les
		contient encore.
	</p>
	<p>
		Vous pouvez supprimer une copie synchronisée d’un espace de travail dans
		Paramètres > Synchronisation (Settings > Sync) avec
		<strong>Delete synced copy</strong>. Cela retire l’espace de travail de nos
		serveurs et arrête sa synchronisation sur tous les appareils, tandis que les
		fichiers sur vos appareils restent. La copie active sur nos serveurs devient
		immédiatement inaccessible, et notre entretien courant récupère les objets
		chiffrés stockés peu après, généralement en quelques minutes; l’entretien
		passe toutes les 60&nbsp;secondes. Nous conservons un identifiant aléatoire
		opaque pour l’espace de travail fermé afin d’empêcher sa réutilisation; il
		n’est plus lié à votre compte après la fermeture. Des copies peuvent
		subsister dans les sauvegardes chiffrées pendant au plus 30&nbsp;jours. Nous
		ne prévoyons pas restaurer une copie supprimée à partir des sauvegardes,
		sauf dans le cadre d’une reprise après sinistre.
	</p>
	<p>
		Vous pouvez supprimer tout votre compte de synchronisation dans Paramètres >
		Compte (Settings > Account) avec <strong>Delete account</strong>, ou écrire
		à <a href={`mailto:${email}`}>{email}</a> si vous ne pouvez pas ouvrir
		l’application. La suppression de votre compte annule tout abonnement payant
		actif avant d’effacer de nos serveurs les données de votre compte et les
		espaces que vous possédez, sans toucher à vos fichiers locaux. Les pages de
		compte à sync.noura.app utilisent un témoin de session essentiel;
		déconnectez-vous quand vous avez terminé sur un ordinateur partagé.
	</p>

	<h2 id="subscriptions">9. Forfaits de synchronisation et abonnements</h2>
	<p>
		La synchronisation garde vos espaces de travail sur vos appareils en passant
		par nos serveurs, avec un chiffrement de bout en bout, et vous permet de
		partager un espace de travail avec les personnes que vous invitez. Elle
		offre un forfait Gratuit et des forfaits payants. La <a
			href={resolve('/fr/pricing/')}>page des tarifs</a
		> indique le prix de chaque forfait, ses périodes de facturation et ses limites
		d’espaces de travail, de stockage, de taille de fichier et de membres.
	</p>
	<ul>
		<li>
			<strong>Prix et taxes.</strong> Les prix sont en dollars américains, par personne.
			Les taxes de vente ou la TVA s’ajoutent au paiement s’il y a lieu, et le total
			s’affiche avant que vous payiez. Aucuns autres frais ne s’appliquent.
		</li>
		<li>
			<strong>Périodes de facturation.</strong> Un forfait payant se paie d’avance,
			chaque mois ou chaque année. Nous vous facturons au début de l’abonnement, et
			la synchronisation commence aussitôt. Nous facturons ensuite au début de chaque
			nouvelle période.
		</li>
		<li>
			<strong>Renouvellement automatique.</strong> Un forfait mensuel se renouvelle
			chaque mois, et un forfait annuel chaque année, au prix en vigueur, jusqu’à
			ce que vous le résiliiez. En vous abonnant, vous autorisez le paiement de chaque
			renouvellement. Si vous habitez au Québec, un forfait annuel se poursuit après
			sa première année pour une durée indéterminée&nbsp;: nous le facturons toujours
			un an d’avance, et vous pouvez le résilier en tout temps et obtenir le remboursement
			de la partie non utilisée.
		</li>
		<li>
			<strong>Rappels de renouvellement.</strong> Avant le renouvellement d’un
			forfait annuel, nous vous écrivons deux fois&nbsp;: entre le 90<sup>e</sup
			>
			et le 60<sup>e</sup>&nbsp;jour avant, puis entre le 45<sup>e</sup> et le
			15<sup>e</sup>&nbsp;jour avant. Chaque rappel indique la date du
			renouvellement, le montant et la façon de résilier.
		</li>
		<li>
			<strong>Changer de forfait.</strong> Vous pouvez passer à un forfait supérieur
			ou changer de période de facturation depuis votre compte. Le montant à payer
			s’affiche avant que vous confirmiez.
		</li>
	</ul>

	<h2 id="seller">10. Qui vous vend l’abonnement</h2>
	<p>
		{processor} traite nos commandes à titre de marchand officiel (<em
			>merchant of record</em
		>). C’est donc {processor} qui vous vend l’abonnement, perçoit votre paiement,
		facture les taxes de vente ou la TVA, et vous envoie vos factures et vos reçus.
		Nous fournissons le service de synchronisation et en demeurons responsables.
	</p>
	<p>
		Quand vous achetez un forfait, les <a href={legal.paymentProcessorTermsUrl}
			>conditions d’achat</a
		>
		de {processor} (en anglais) s’appliquent aussi à l’achat. En cas de conflit avec
		les présentes conditions au sujet du service de synchronisation, ce sont les présentes
		qui s’appliquent. Ni les unes ni les autres ne restreignent les droits que vous
		accorde la loi sur la protection du consommateur. En particulier, si vous êtes
		un consommateur au Québec, aucune clause des présentes ni des conditions d’achat
		de {processor} ne peut vous obliger à recourir à l’arbitrage, vous empêcher de
		vous adresser aux tribunaux ou vous empêcher d’intenter une action collective
		ou d’y participer.
	</p>

	<h2 id="changes">11. Modifications des prix et des conditions</h2>
	<p>Nous pouvons modifier quatre éléments d’un forfait payant&nbsp;:</p>
	<ul>
		<li>son prix;</li>
		<li>
			ses limites d’espaces de travail, de stockage, de taille de fichier et de
			membres;
		</li>
		<li>les fonctions du service de synchronisation;</li>
		<li>les autres clauses des présentes conditions.</li>
	</ul>
	<p>
		Si une modification augmente ce que vous payez ou réduit ce que nous
		fournissons, nous vous envoyons un avis écrit par courriel au moins
		30&nbsp;jours avant son entrée en vigueur, puis un rappel entre 30 et
		7&nbsp;jours avant. L’avis présente la nouvelle clause, ou la clause
		modifiée à côté de l’ancienne, la date d’entrée en vigueur et votre droit de
		refuser la modification. Un nouveau prix commence à votre premier
		renouvellement après cette date.
	</p>
	<p>
		Quand nous annonçons une modification de prix, toute personne abonnée à ce
		forfait peut y mettre fin le jour même avec le bouton <strong
			>Mettre fin aujourd’hui</strong
		> de la page de résiliation de son compte, de l’annonce jusqu’à 30&nbsp;jours
		après l’entrée en vigueur de la modification. Nous remboursons la partie de la
		période payée qui n’a pas été utilisée, sans frais ni pénalité.
	</p>
	<p>
		Pour toute autre modification qui réduit ce que nous fournissons, vous avez
		le même droit pendant la même période, par courriel&nbsp;: écrivez à
		<a href={`mailto:${email}`}>{email}</a>, et nous mettons fin à votre forfait
		le jour même et vous remboursons la partie non utilisée, sans frais ni
		pénalité. Les autres modifications sont publiées sur cette page, avec une
		nouvelle date d’entrée en vigueur.
	</p>

	<h2 id="cancellation">12. Résiliation</h2>
	<p>
		Vous pouvez résilier un forfait payant en tout temps avec le bouton
		<strong>Résilier le forfait</strong> de votre compte sur sync.noura.app, ou
		en écrivant à
		<a href={`mailto:${email}`}>{email}</a>. Nous confirmons chaque résiliation
		par courriel.
	</p>
	<p>
		Si vous habitez au Québec, la page de résiliation vous offre deux
		choix&nbsp;: <strong>Mettre fin aujourd’hui</strong>, ou
		<strong>Mettre fin le</strong>
		dernier jour de la période payée. Si vous y mettez fin aujourd’hui, nous vous
		remboursons la partie de la période payée que vous n’avez pas utilisée, sans indemnité
		de résiliation. Votre abonnement prend fin ce jour-là, et votre compte passe au
		forfait Gratuit. Si vous résiliez par courriel, indiquez-nous votre choix.
	</p>
	<p>
		Si vous habitez ailleurs, le forfait reste actif jusqu’à la fin de la
		période payée. Votre compte passe ensuite au forfait Gratuit, et nous ne
		vous facturons plus.
	</p>

	<h2 id="refunds">13. Remboursements</h2>
	<p>
		Vous pouvez obtenir le remboursement complet de tout paiement, le premier ou
		un renouvellement, dans les 14&nbsp;jours suivant ce paiement. Utilisez le
		bouton
		<strong>Rembourser le dernier paiement</strong> de votre compte sur
		sync.noura.app, ou écrivez à
		<a href={`mailto:${email}`}>{email}</a> depuis l’adresse de votre compte. Vous
		n’avez pas à donner de motif.
	</p>
	<p>
		Si vous êtes un consommateur dans l’Union européenne ou au Royaume-Uni et
		que vous avez acheté votre forfait il y a moins de 14&nbsp;jours, votre
		compte affiche plutôt le bouton <strong>Se rétracter du contrat ici</strong
		>. Il donne le même remboursement complet, comme l’explique
		l’article&nbsp;14.
	</p>
	<ul>
		<li>
			Nous effectuons chaque remboursement dans les 15&nbsp;jours suivant votre
			demande, par l’intermédiaire de {processor}, sur le moyen de paiement
			utilisé, taxes payées sur ce paiement comprises. Votre institution
			financière peut prendre quelques jours de plus pour l’afficher.
		</li>
		<li>
			Tout remboursement que nous effectuons met fin à votre abonnement, qu’il
			fasse suite à une demande selon le présent article, à une résiliation au
			Québec (article&nbsp;12) ou à une rétractation dans l’Union européenne ou
			au Royaume-Uni (article&nbsp;14). La période payée s’arrête, nous ne vous
			facturons plus, et votre compte passe au forfait Gratuit. Si vous possédez
			alors plus d’espaces de travail synchronisés que le forfait Gratuit n’en
			permet, l’article&nbsp;15 explique ce qu’il advient des autres.
		</li>
		<li>
			Après 14&nbsp;jours, vous pouvez toujours résilier pour que le forfait ne
			se renouvelle pas. Si vous habitez au Québec, vous pouvez plutôt y mettre
			fin le jour même et obtenir le remboursement de la partie non utilisée,
			comme l’explique l’article&nbsp;12.
		</li>
		<li>
			Si nous mettons fin à votre forfait payant pour un motif autre qu’un
			manquement de votre part à ces conditions, ou si vous refusez une
			modification selon l’article&nbsp;11, nous vous remboursons la partie non
			utilisée de la période payée.
		</li>
		<li>
			Si vous contestez un paiement auprès de votre institution financière,
			c’est cette contestation qui en décide.
		</li>
	</ul>
	<p>
		Cette politique ne restreint aucun remboursement que la loi vous accorde,
		par exemple pour un service que nous ne fournissons pas.
	</p>

	<h2 id="withdrawal">
		14. Droit de rétractation dans l’Union européenne et au Royaume-Uni
	</h2>
	<p>
		Si vous êtes un consommateur dans l’Union européenne ou au Royaume-Uni, vous
		pouvez vous rétracter d’un forfait payant dans les 14&nbsp;jours suivant le
		jour de l’achat, sans avoir à donner de motif.
	</p>
	<p>
		Pour vous rétracter, utilisez le bouton <strong
			>Se rétracter du contrat ici</strong
		>
		de votre compte sur sync.noura.app, puis
		<strong>Confirmer la rétractation</strong>, ou envoyez-nous une déclaration
		claire par courriel à <a href={`mailto:${email}`}>{email}</a>, ou par la
		poste à
		{legal.entity}, {addressFr}. Vous pouvez utiliser le modèle de formulaire
		ci-dessous, sans y être obligé. Le délai est respecté si vous envoyez votre
		déclaration avant la fin des 14&nbsp;jours.
	</p>
	<p>
		Si vous vous rétractez, nous vous remboursons tout ce que vous avez payé
		pour le forfait, taxes comprises, dans les 14&nbsp;jours suivant la
		réception de votre déclaration, sur le moyen de paiement utilisé. Aucuns
		frais ne vous sont facturés. Votre abonnement prend fin, et votre compte
		passe au forfait Gratuit.
	</p>
	<p>
		La synchronisation commence dès le paiement. Avant de payer, on vous demande
		de confirmer&nbsp;:
	</p>
	<blockquote>
		«&nbsp;Je demande à Noura de commencer mon abonnement de synchronisation
		immédiatement, pendant le délai de rétractation de 14&nbsp;jours. Je
		comprends que si je me rétracte dans les 14&nbsp;jours, je serai remboursé
		en entier.&nbsp;»
	</blockquote>
	<p>
		Comme nous remboursons le montant complet, vous ne payez rien pour les jours
		d’utilisation précédant votre rétractation.
	</p>
	<div class="form-box">
		<p><strong>Modèle de formulaire de rétractation</strong></p>
		<p>
			(Veuillez compléter et renvoyer le présent formulaire uniquement si vous
			souhaitez vous rétracter du contrat.)
		</p>
		<p>À l’attention de {legal.entity}, {addressFr}, {email}&nbsp;:</p>
		<p>
			Je/Nous vous notifie/notifions par la présente ma/notre rétractation du
			contrat pour la prestation de services ci-dessous&nbsp;: Noura sync,
			forfait ______.
		</p>
		<p>Commandé le ______</p>
		<p>Nom du (des) consommateur(s) ______</p>
		<p>Adresse du (des) consommateur(s) ______</p>
		<p>
			Signature du (des) consommateur(s) (uniquement en cas de notification du
			présent formulaire sur papier) ______
		</p>
		<p>Date ______</p>
	</div>

	<h2 id="limits">15. Stockage et limites</h2>
	<p>
		Chaque forfait limite le nombre d’espaces de travail synchronisés, le
		stockage, la taille des fichiers et le nombre de membres, comme l’indique la
		page des tarifs. Le stockage d’un espace de travail compte pour son
		propriétaire, historique des versions compris. Rejoindre l’espace de travail
		de quelqu’un d’autre est gratuit et n’utilise pas votre stockage. Vous
		pouvez utiliser la synchronisation sur autant d’appareils que vous le
		souhaitez.
	</p>
	<p>
		Si vous utilisez plus de stockage que votre forfait n’en comprend, y compris
		après être passé à un forfait plus petit, la synchronisation met les
		nouvelles modifications en attente jusqu’à ce que vous libériez de l’espace
		ou changiez de forfait. Vos fichiers restent sur votre ordinateur, et vous
		pouvez continuer à y travailler.
	</p>
	<p id="over-plan">
		Si votre forfait change et que vous possédez plus d’espaces de travail
		synchronisés qu’il n’en permet, par exemple quand un forfait payant prend
		fin et que votre compte passe au forfait Gratuit, vous choisissez lesquels
		restent actifs. Sans choix de votre part, ce sont les plus anciens. Les
		autres passent en lecture seule sur nos serveurs, et personne ne peut plus y
		synchroniser de nouvelles modifications. Nous écrivons au propriétaire et à
		tous les membres dès le début, puis 60 et 85&nbsp;jours plus tard. Le 90<sup
			>e</sup
		>&nbsp;jour, nous fermons ces espaces de travail sur nos serveurs. Les
		membres gardent leurs dossiers locaux, et chacun peut réactiver la
		synchronisation de son dossier. Pour garder ces espaces de travail, passez à
		un forfait supérieur avant le 90<sup>e</sup>&nbsp;jour.
	</p>
	<p>
		Si un compte Gratuit et toutes les personnes des espaces de travail qu’il
		possède passent 10&nbsp;mois sans utiliser la synchronisation, nous envoyons
		un premier avis par courriel, puis un deuxième à 11&nbsp;mois. À
		13&nbsp;mois, nous fermons les espaces de travail que le compte possède et
		supprimons leurs données synchronisées, au moins 60&nbsp;jours après le
		premier avis. Ouvrir Noura ou vous connecter à sync.noura.app avant cette
		date rend le compte actif et annule la suppression, et passer à un forfait
		payant les garde aussi. Les fichiers sur vos appareils ne sont pas touchés.
	</p>

	<h2 id="acceptable-use">16. Utilisation équitable et acceptable</h2>
	<p>
		La synchronisation sert à garder vos espaces de travail sur vos appareils et
		à les partager avec les personnes que vous invitez. Ces règles s’appliquent
		aussi aux Orbs, aux commandes et aux actions du navigateur. Quand vous
		utilisez le site, l’application, les Orbs ou la synchronisation, vous ne
		devez pas&nbsp;:
	</p>
	<ul>
		<li>
			enfreindre la loi, ni conserver ou partager du contenu qui porte atteinte
			aux droits d’autrui;
		</li>
		<li>
			utiliser un Orb pour enfreindre les conditions d’un site, accéder à un
			compte ou à un système que vous n’êtes pas autorisé à utiliser, ou
			attaquer, surcharger ou sonder les systèmes de quiconque sans permission;
		</li>
		<li>
			propager des logiciels malveillants, ni utiliser la synchronisation comme
			hébergement public de fichiers ou réseau de diffusion de contenu;
		</li>
		<li>
			partager un compte entre plusieurs personnes, ni ouvrir plusieurs comptes
			Gratuits pour contourner les limites d’un forfait;
		</li>
		<li>
			attaquer, surcharger ou sonder nos systèmes sans permission. Pour signaler
			une faille de sécurité, suivez notre
			<a href={`${siteConfig.githubUrl}/blob/main/SECURITY.md`}
				>politique de sécurité</a
			> (en anglais);
		</li>
		<li>
			contourner les limites de débit, les quotas ou les contrôles d’accès;
		</li>
		<li>
			revendre la synchronisation ou l’accès à celle-ci sans notre permission
			écrite.
		</li>
	</ul>
	<p>
		Comme nous ne pouvons pas lire vos données chiffrées, nous agissons à partir
		des signalements et de ce que nos serveurs voient, comme le volume des
		requêtes et la taille des données.
	</p>

	<h2 id="termination">17. Suspension et fermeture d’un compte</h2>
	<p>
		Vous pouvez cesser d’utiliser Noura en tout temps. Vous pouvez supprimer une
		copie synchronisée d’un espace de travail dans Paramètres > Synchronisation
		(Settings > Sync), désactiver la synchronisation d’un dossier, quitter un
		espace de travail, retirer des appareils ou supprimer tout votre compte de
		synchronisation dans Paramètres > Compte (Settings > Account), ou écrire à
		<a href={`mailto:${email}`}>{email}</a> pour nous demander de le fermer. Vos
		fichiers restent sur vos appareils et vous appartiennent.
	</p>
	<p>
		Si vous commettez un manquement grave à l’article&nbsp;16, ou y manquez plus
		d’une fois, nous pouvons suspendre ou fermer votre compte de
		synchronisation. Nous vous indiquons d’abord le manquement et vous laissons
		un délai raisonnable pour y remédier, sauf si la loi l’interdit ou si
		l’attente mettait d’autres personnes ou nos systèmes en danger. Si vous
		n’êtes pas d’accord, écrivez-nous&nbsp;: une personne réexamine la décision.
		La fermeture d’un compte met fin à sa synchronisation et supprime ses
		données sur nos serveurs. Elle ne touche pas les fichiers sur vos appareils.
	</p>
	<p>
		Si vous n’avez pas manqué à ces conditions et que nous décidons de fermer
		votre compte ou de mettre fin à votre forfait payant, nous vous écrivons au
		moins 60&nbsp;jours avant et vous remboursons la partie non utilisée de
		toute période payée.
	</p>

	<h2 id="availability">18. Disponibilité du service</h2>
	<p>
		Nous travaillons à garder la synchronisation en service, et nous pouvons
		l’interrompre pendant de courtes périodes d’entretien. L’application
		continue de fonctionner hors ligne pendant une interruption. Si nous cessons
		d’offrir la synchronisation hébergée, nous vous écrivons au moins
		60&nbsp;jours avant et vous remboursons la partie non utilisée de toute
		période payée. Comme le serveur de synchronisation est libre, vous pouvez
		aussi <a href={siteConfig.selfHostingUrl}>héberger le vôtre</a> (guide en anglais).
	</p>
	<p>
		Les fonctions d’IA et les Orbs dépendent aussi de votre appareil, du
		fournisseur d’IA que vous choisissez, de services de recherche tiers et de
		sites Web que nous ne contrôlons pas. Nous ne promettons pas qu’ils seront
		disponibles, exacts ou ininterrompus.
	</p>

	<h2 id="third-parties">19. Services de tiers</h2>
	<p>
		Noura peut se connecter à des services que nous ne contrôlons pas. Ceux-ci
		comprennent les fournisseurs d’IA que vous choisissez, les services de
		recherche sur le Web comme Exa, Parallel et Tavily, les sites et pages que
		vous ou un Orb ouvrez ou lisez, les assistants d’IA que vous connectez par
		MCP, les extensions et leurs tiers, les hôtes de téléchargement comme
		GitHub, Google, Hugging Face et Node.js, et {processor}, qui traite les
		paiements des forfaits de synchronisation. Leurs propres conditions et
		politiques de confidentialité s’appliquent à ce qu’ils font et à votre
		utilisation de ces services. Vous êtes responsable de les respecter.
	</p>

	<h2 id="your-rights">20. Les droits que la loi vous accorde</h2>
	<p>
		Les lois de l’endroit où vous habitez peuvent vous accorder des droits
		auxquels aucun contrat ne peut déroger, comme la garantie légale que le
		service est conforme à sa description. Rien dans ces conditions ne restreint
		ces droits. Les articles&nbsp;21 et 22 s’appliquent dans la mesure où ces
		lois le permettent.
	</p>

	<h2 id="warranty">21. Absence de garantie</h2>
	<p class="qc-notice">
		Si vous êtes un consommateur au Québec, cet article ne s’applique pas à
		vous.
	</p>
	<p>
		Dans la mesure permise par la loi, nous fournissons Noura «&nbsp;tel
		quel&nbsp;» et «&nbsp;selon la disponibilité&nbsp;», sans garantie d’aucune
		sorte, notamment d’adaptation à un usage particulier ou d’absence de
		contrefaçon. Nous ne promettons pas que Noura sera exempt d’erreurs ou
		toujours disponible.
	</p>

	<h2 id="liability">22. Limitation de responsabilité</h2>
	<p class="qc-notice">
		Si vous êtes un consommateur au Québec, cet article ne s’applique pas à
		vous.
	</p>
	<p>
		Dans la mesure permise par la loi, Noura n’est pas responsable des dommages
		indirects, accessoires, spéciaux ou consécutifs, ni de la perte de données
		ou de profits. Notre responsabilité totale pour toute réclamation liée au
		site, à l’application ou à la synchronisation est limitée au plus élevé des
		montants suivants&nbsp;: ce que vous nous avez payé dans les 12&nbsp;mois
		précédant la réclamation, ou 50&nbsp;$&nbsp;CA.
	</p>

	<h2 id="law">23. Droit applicable et litiges</h2>
	<p>
		Les lois de {legal.governingLawFr} régissent ces conditions. Si vous êtes un consommateur,
		vous gardez aussi la protection des lois impératives de l’endroit où vous habitez,
		et vous pouvez vous adresser aux tribunaux de chez vous.
	</p>

	<h2 id="contact">24. Nous joindre</h2>
	<p>
		{legal.entity}, {addressFr}.
		{#if legal.phone}Téléphone&nbsp;: {legal.phone}.{/if}
		Courriel&nbsp;: <a href={`mailto:${email}`}>{email}</a>.
	</p>
</LegalPage>

<style>
	code {
		font-size: 14px;
	}
	blockquote {
		margin: 0 0 16px;
		padding: 14px 18px;
		border-left: 3px solid var(--lavender);
		border-radius: 0 12px 12px 0;
		background: var(--mist);
		color: #3c3b41;
	}
	.form-box {
		margin: 0 0 16px;
		padding: 18px 20px 4px;
		border: 1px solid var(--line);
		border-radius: 12px;
		font-size: 15px;
	}
	.form-box p {
		margin: 0 0 12px;
	}
	.qc-notice {
		padding: 10px 14px;
		border-radius: 10px;
		background: #fff4e5;
		color: #5c3b00;
		font-weight: 650;
	}
</style>
