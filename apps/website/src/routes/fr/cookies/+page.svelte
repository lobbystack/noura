<script lang="ts">
	import { resolve } from '$app/paths';
	import LegalPage from '$lib/components/LegalPage.svelte';
	import { siteConfig } from '$lib/site-config';

	const legal = siteConfig.legal;
</script>

<LegalPage
	locale="fr"
	title="Politique relative aux témoins"
	description="Comment noura.app évite les témoins et le stockage du navigateur, compte les pages vues et les clics de téléchargement sans témoins et comment gérer les témoins dans votre navigateur."
	path="fr/cookies/"
>
	<p class="note">
		noura.app n’utilise aucun témoin. Il compte les pages vues et les clics sur
		les boutons de téléchargement sans témoins et ne conserve aucun identifiant
		d’analyse dans votre navigateur.
	</p>

	<h2>Ce que sont les témoins</h2>
	<p>
		Les témoins (<em>cookies</em>) sont de petits fichiers qu’un site enregistre
		dans votre navigateur. D’autres outils, comme le stockage local, conservent
		des renseignements sur votre appareil de la même façon. Cette politique
		couvre les deux.
	</p>

	<h2>Sur noura.app</h2>
	<p>
		Le site n’enregistre aucun témoin et n’utilise aucun stockage local.
		SvelteKit, l’infrastructure qui génère le site, conserve la position de
		défilement et l’état de la page dans le stockage de session de l’onglet
		courant, et le navigateur l’efface à sa fermeture. Nous comptons les pages
		vues et les clics sur les boutons de téléchargement avec
		{legal.analyticsProvider} en mode sans témoin, qui n’enregistre aucun
		témoin, ne crée aucun profil de personne et ne conserve aucun identifiant
		dans votre navigateur. La
		<a href={resolve('/fr/privacy/')}>politique de confidentialité</a> décrit ce
		que {legal.analyticsProvider} reçoit.
	</p>

	<h2>Sur sync.noura.app</h2>
	<p>
		Les pages de compte à sync.noura.app utilisent des témoins essentiels au
		fonctionnement du service&nbsp;: <code>noura_session</code> vous garde
		connecté, <code>noura_lang</code> retient la langue que vous choisissez et
		<code>noura_upgrade</code> transporte un choix de forfait jusqu’au paiement
		pendant au plus 30&nbsp;minutes. Ils sont SameSite, les témoins de session
		et de forfait sont HttpOnly, et le témoin de session est Secure sur HTTPS.
		Nous n’y enregistrons aucun témoin d’analyse ni de publicité. La visionneuse
		de partage à <code>/s/…</code> conserve dans le stockage local de votre navigateur
		la version la plus élevée d’une note partagée qu’il a affichée, sous une clé dérivée
		de l’empreinte du jeton du lien, pour vous avertir si une visite ultérieure montre
		une version plus ancienne.
	</p>

	<h2>Autres sites</h2>
	<p>
		Les liens vers GitHub et d’autres sites mènent à des services qui ont leur
		propre politique sur les témoins. GitHub peut enregistrer des témoins quand
		vous téléchargez Noura ou visitez notre dépôt.
	</p>

	<h2>Vos choix</h2>
	<p>
		Vous pouvez bloquer ou supprimer les témoins dans les réglages de votre
		navigateur. Le site et son comptage des visites ne dépendent pas des témoins
		et fonctionnent si vous les bloquez. Pour désactiver le comptage des visites
		pendant une session du navigateur, ajoutez <code>?noph</code> à l’adresse
		d’une page de noura.app, ou bloquez <code>us.i.posthog.com</code> dans votre navigateur.
		Les pages de compte de synchronisation ont besoin de leurs témoins pour la connexion
		et le paiement; les bloquer les empêche de fonctionner.
	</p>

	<h2>Questions</h2>
	<p>
		Écrivez à <a href={`mailto:${legal.contactEmail}`}>{legal.contactEmail}</a>.
		La <a href={resolve('/fr/privacy/')}>politique de confidentialité</a> explique
		comment nous traitons les renseignements personnels.
	</p>
</LegalPage>

<style>
	code {
		font-size: 14px;
	}
</style>
