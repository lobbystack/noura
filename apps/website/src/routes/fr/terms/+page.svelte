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
	description="Les règles d’utilisation du site noura, de l’application de bureau et de la synchronisation noura, y compris les abonnements, la résiliation et les remboursements."
	path="fr/terms/"
>
	<p class="note">
		L’application noura est gratuite, libre et en version alpha. Gardez des
		copies de sauvegarde de vos fichiers. La synchronisation est facultative.
		Les forfaits payants se renouvellent jusqu’à ce que vous les résiliiez, et
		vous pouvez obtenir un remboursement complet dans les 14&nbsp;jours suivant
		tout paiement.
	</p>

	<h2 id="agreement">1. Entente</h2>
	<p>
		Les présentes conditions forment une entente entre vous et {legal.entity} (« noura
		», « nous »). Elles couvrent le site noura.app, l’application de bureau noura
		que vous téléchargez chez nous et la synchronisation noura, le service hébergé
		à sync.noura.app. En utilisant l’un ou l’autre, vous acceptez ces conditions.
		Si vous ne les acceptez pas, ne les utilisez pas.
	</p>
	<p>
		Ces conditions existent en français et en anglais. Si vous habitez au
		Québec, la version française vous est remise en premier, et la version
		anglaise ne vous lie que si vous la choisissez expressément. En cas d’écart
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
		Le code source de noura, y compris le serveur de synchronisation, est offert
		sous la <a href={`${siteConfig.githubUrl}/blob/main/LICENSE`}>licence MIT</a
		>. Cette licence régit la façon dont vous pouvez utiliser, copier, modifier
		et partager le code. Ces conditions ne restreignent pas les droits qu’elle
		vous accorde. Elles ajoutent des règles pour le site, pour les versions que
		nous publions et pour le service de synchronisation que nous exploitons.
	</p>

	<h2 id="alpha">4. Logiciel en version alpha</h2>
	<p>
		noura est encore en développement. Des fonctions peuvent changer, se briser
		ou disparaître, et des bogues peuvent toucher vos fichiers. Faites vos
		propres copies de sauvegarde. L’application enregistre votre espace de
		travail sous forme de fichiers ordinaires, alors votre outil de sauvegarde
		habituel convient.
	</p>

	<h2 id="updates">5. Mises à jour</h2>
	<p>
		L’application de bureau vérifie s’il existe une nouvelle version et la
		télécharge en arrière-plan. Elle n’installe une mise à jour qu’une fois que
		vous choisissez de redémarrer. Nous signons chaque mise à jour, et
		l’application refuse celles qui n’ont pas de signature valide. Le paquet
		Linux <code>.deb</code> ne se met pas à jour lui-même&nbsp;: installez les nouvelles
		versions depuis le site.
	</p>

	<h2 id="content">6. Votre contenu</h2>
	<p>
		Tout ce que vous créez dans noura vous appartient. Nous ne revendiquons
		aucun droit sur ce contenu. Quand vous activez la synchronisation, vos
		appareils chiffrent votre espace de travail avant de le téléverser, et nous
		ne conservons que cette copie chiffrée, que nous ne pouvons pas lire. Vous
		êtes responsable du contenu de votre espace de travail, des personnes que
		vous y invitez et de ce que vous choisissez d’envoyer à des fournisseurs
		d’IA ou à d’autres outils.
	</p>

	<h2 id="accounts">7. Votre compte de synchronisation</h2>
	<p>
		L’application ne demande aucun compte. La synchronisation, oui. Vous vous
		connectez avec une adresse courriel, en plus d’une clé d’accès ou de liens
		de connexion envoyés par courriel. Un compte est destiné à une seule
		personne. Protégez votre courriel et vos appareils&nbsp;: quiconque les
		contrôle peut accéder à votre compte.
	</p>
	<p>
		Seuls vos appareils détiennent les clés de vos données synchronisées. Si
		vous perdez tous vos appareils et votre trousse de récupération, nous ne
		pouvons pas déchiffrer vos données synchronisées pour vous. Vos fichiers
		restent sur tout ordinateur qui les contient encore.
	</p>

	<h2 id="subscriptions">8. Forfaits de synchronisation et abonnements</h2>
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

	<h2 id="seller">9. Qui vous vend l’abonnement</h2>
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

	<h2 id="changes">10. Modifications des prix et des conditions</h2>
	<p>
		Nous pouvons modifier seulement les éléments suivants d’un forfait
		payant&nbsp;:
	</p>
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
		30&nbsp;jours avant son entrée en vigueur, puis un rappel au cours des
		30&nbsp;derniers jours. L’avis présente la nouvelle clause, ou la clause
		modifiée à côté de l’ancienne, la date d’entrée en vigueur et votre droit de
		refuser la modification. Un nouveau prix ne s’applique qu’à partir de votre
		premier renouvellement après cette date.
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

	<h2 id="cancellation">11. Résiliation</h2>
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

	<h2 id="refunds">12. Remboursements</h2>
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
		l’article&nbsp;13.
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
			Québec (article&nbsp;11) ou à une rétractation dans l’Union européenne ou
			au Royaume-Uni (article&nbsp;13). La période payée s’arrête, nous ne vous
			facturons plus, et votre compte passe au forfait Gratuit. Si vous possédez
			alors plus d’espaces de travail synchronisés que le forfait Gratuit n’en
			permet, l’article&nbsp;14 explique ce qu’il advient des autres.
		</li>
		<li>
			Après 14&nbsp;jours, vous pouvez toujours résilier pour que le forfait ne
			se renouvelle pas. Si vous habitez au Québec, vous pouvez plutôt y mettre
			fin le jour même et obtenir le remboursement de la partie non utilisée,
			comme l’explique l’article&nbsp;11.
		</li>
		<li>
			Si nous mettons fin à votre forfait payant pour un motif autre qu’un
			manquement de votre part à ces conditions, ou si vous refusez une
			modification selon l’article&nbsp;10, nous vous remboursons la partie non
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
		13. Droit de rétractation dans l’Union européenne et au Royaume-Uni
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
		«&nbsp;Je demande à noura de commencer mon abonnement de synchronisation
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
			contrat pour la prestation de services ci-dessous&nbsp;: noura sync,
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

	<h2 id="limits">14. Stockage et limites</h2>
	<p>
		Chaque forfait limite le nombre d’espaces de travail synchronisés, le
		stockage, la taille des fichiers et le nombre de membres, comme l’indique la
		page des tarifs. Le stockage est compté au propriétaire de l’espace de
		travail, historique des versions compris. Rejoindre l’espace de travail de
		quelqu’un d’autre est gratuit et n’utilise pas votre stockage. Vous pouvez
		utiliser la synchronisation sur autant d’appareils que vous le souhaitez.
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
		Si un compte Gratuit n’utilise pas la synchronisation pendant 12&nbsp;mois,
		nous supprimons ses données synchronisées de nos serveurs. Nous vous
		écrivons au moins 60&nbsp;jours avant, et vous reconnecter avant cette date
		annule la suppression. Les fichiers sur vos appareils ne sont pas touchés.
	</p>

	<h2 id="acceptable-use">15. Utilisation équitable et acceptable</h2>
	<p>
		La synchronisation sert à garder vos espaces de travail sur vos appareils et
		à les partager avec les personnes que vous invitez. Quand vous utilisez le
		site ou la synchronisation, vous ne devez pas&nbsp;:
	</p>
	<ul>
		<li>
			enfreindre la loi, ni conserver ou partager du contenu qui porte atteinte
			aux droits d’autrui;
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

	<h2 id="termination">16. Suspension et fermeture d’un compte</h2>
	<p>
		Vous pouvez cesser d’utiliser noura en tout temps et nous demander de
		supprimer votre compte de synchronisation. Vos fichiers restent sur vos
		appareils et vous appartiennent.
	</p>
	<p>
		Si vous manquez gravement ou de façon répétée à l’article&nbsp;15, nous
		pouvons suspendre ou fermer votre compte de synchronisation. Nous vous
		indiquons d’abord le manquement et vous laissons un délai raisonnable pour y
		remédier, sauf si la loi l’interdit ou si l’attente mettait d’autres
		personnes ou nos systèmes en danger. Si vous n’êtes pas d’accord,
		écrivez-nous&nbsp;: une personne réexamine la décision. La fermeture d’un
		compte met fin à sa synchronisation et supprime ses données sur nos
		serveurs. Elle ne touche pas les fichiers sur vos appareils.
	</p>
	<p>
		Si vous n’avez pas manqué à ces conditions et que nous décidons de fermer
		votre compte ou de mettre fin à votre forfait payant, nous vous écrivons au
		moins 60&nbsp;jours avant et vous remboursons la partie non utilisée de
		toute période payée.
	</p>

	<h2 id="availability">17. Disponibilité du service</h2>
	<p>
		Nous travaillons à garder la synchronisation en service, et nous pouvons
		l’interrompre brièvement pour de l’entretien. L’application continue de
		fonctionner hors ligne pendant une interruption. Si nous cessons d’offrir la
		synchronisation hébergée, nous vous écrivons au moins 60&nbsp;jours avant et
		vous remboursons la partie non utilisée de toute période payée. Comme le
		serveur de synchronisation est libre, vous pouvez aussi <a
			href={siteConfig.selfHostingUrl}>héberger le vôtre</a
		> (guide en anglais).
	</p>

	<h2 id="third-parties">18. Services de tiers</h2>
	<p>
		noura peut se connecter à des services que nous ne contrôlons pas, comme les
		fournisseurs d’IA que vous choisissez, les assistants d’IA que vous
		connectez par MCP et GitHub, qui héberge nos téléchargements. {processor} traite
		les paiements des forfaits de synchronisation. Leurs propres conditions et politiques
		de confidentialité s’appliquent à ce qu’ils font.
	</p>

	<h2 id="your-rights">19. Les droits que la loi vous accorde</h2>
	<p>
		Les lois de l’endroit où vous habitez peuvent vous accorder des droits
		auxquels aucun contrat ne peut déroger, comme la garantie légale que le
		service est conforme à sa description. Rien dans ces conditions ne restreint
		ces droits. Les articles&nbsp;20 et 21 ne s’appliquent que dans la mesure où
		ces lois le permettent.
	</p>

	<h2 id="warranty">20. Absence de garantie</h2>
	<p class="qc-notice">
		Si vous êtes un consommateur au Québec, cet article ne s’applique pas à
		vous.
	</p>
	<p>
		Dans la mesure permise par la loi, nous fournissons noura «&nbsp;tel
		quel&nbsp;» et «&nbsp;selon la disponibilité&nbsp;», sans garantie d’aucune
		sorte, notamment d’adaptation à un usage particulier ou d’absence de
		contrefaçon. Nous ne promettons pas que noura sera exempt d’erreurs ou
		toujours disponible.
	</p>

	<h2 id="liability">21. Limitation de responsabilité</h2>
	<p class="qc-notice">
		Si vous êtes un consommateur au Québec, cet article ne s’applique pas à
		vous.
	</p>
	<p>
		Dans la mesure permise par la loi, noura n’est pas responsable des dommages
		indirects, accessoires, spéciaux ou consécutifs, ni de la perte de données
		ou de profits. Notre responsabilité totale pour toute réclamation liée au
		site, à l’application ou à la synchronisation est limitée au plus élevé des
		montants suivants&nbsp;: ce que vous nous avez payé dans les 12&nbsp;mois
		précédant la réclamation, ou 50&nbsp;$&nbsp;CA.
	</p>

	<h2 id="law">22. Droit applicable et litiges</h2>
	<p>
		Les lois de {legal.governingLawFr} régissent ces conditions. Si vous êtes un consommateur,
		vous gardez aussi la protection des lois impératives de l’endroit où vous habitez,
		et vous pouvez vous adresser aux tribunaux de chez vous.
	</p>

	<h2 id="contact">23. Nous joindre</h2>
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
