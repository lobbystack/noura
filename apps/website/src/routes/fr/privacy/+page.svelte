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
	title="Politique de confidentialité"
	description="Comment Noura traite vos données dans l’application locale, sur noura.app et pour la synchronisation chiffrée facultative, ainsi que vos droits."
	path="fr/privacy/"
>
	<p class="note">
		Noura fonctionne sur votre ordinateur, et vos notes, tâches et projets
		restent dans des fichiers sur votre appareil. Si vous activez la
		synchronisation, nous conservons une copie chiffrée que nous ne pouvons pas
		lire. L’application ne nous envoie aucune donnée d’analyse, et nous ne
		vendons ni ne louons aucun renseignement personnel.
	</p>

	<h2 id="who-we-are">Qui nous sommes</h2>
	<p>
		{legal.entity} (« Noura », « nous ») publie le site et l’application de bureau
		Noura, et exploite la synchronisation Noura. Notre entreprise est située au Québec
		(Canada).
	</p>
	<p>
		{legal.privacyOfficerFr}, est responsable de la protection des
		renseignements personnels et répond aux demandes à
		<a href={`mailto:${email}`}>{email}</a>, ou par la poste à {legal.entity},
		{addressFr}.
	</p>

	<h2 id="scope">Ce que couvre cette politique</h2>
	<ul>
		<li>Le site noura.app</li>
		<li>L’application de bureau Noura pour macOS, Windows et Linux</li>
		<li>La synchronisation Noura, le service hébergé à sync.noura.app</li>
	</ul>
	<p>
		L’application fonctionne sans compte. La synchronisation est facultative et
		exige un compte gratuit. Si vous exploitez votre propre serveur de
		synchronisation, nous ne recevons aucune de ses données, et cette politique
		ne s’y applique pas.
	</p>

	<h2 id="collect">Ce que nous recueillons</h2>

	<h3>Quand vous visitez noura.app</h3>
	<p>
		Le site n’enregistre aucun témoin et ne conserve aucun identifiant d’analyse
		dans votre navigateur. SvelteKit, l’infrastructure qui génère le site,
		conserve la position de défilement et l’état de la page dans le stockage de
		session de l’onglet courant; le navigateur l’efface à sa fermeture. Nous
		comptons les pages vues avec {legal.analyticsProvider} en mode sans témoin. Votre
		navigateur transmet à {legal.analyticsProvider} l’adresse de la page, le site
		d’origine, ainsi que des renseignements sur votre navigateur et votre appareil.
		{legal.analyticsProvider} calcule une empreinte de votre adresse IP avec un sel
		renouvelé chaque jour pour compter les visites sans identifiant persistant, ne
		conserve pas l’adresse et n’ajoute aucune donnée de localisation dans ce mode.
		Ces comptes nous indiquent quelles pages sont consultées. Le site n’enregistre
		aucune session, ne capture aucun clic ni champ de formulaire, n’affiche aucun
		sondage et n’évalue aucun indicateur de fonctionnalités. Aucune donnée d’espace
		de travail ou de compte n’est en cause.
	</p>
	<p>
		Notre hébergeur, {legal.websiteHost}, tient des journaux de serveur
		courants&nbsp;: votre adresse IP, votre type de navigateur, la page demandée
		et l’heure. {legal.websiteHost} Web Analytics envoie aussi à
		{legal.websiteHost} des mesures de pages vues et de rendement sans témoins. Ces
		journaux et mesures nous servent à garder le site en marche et sécuritaire. Voir
		la
		<a href={resolve('/fr/cookies/')}>politique relative aux témoins</a>. Pour
		désactiver le comptage dans votre navigateur, ajoutez
		<code>?noph</code> à l’adresse d’une page de noura.app.
	</p>

	<h3>Quand vous téléchargez ou mettez à jour l’application</h3>
	<p>
		GitHub héberge notre code source, nos versions publiées et nos fichiers de
		mise à jour. Quand vous téléchargez Noura, ou quand l’application vérifie
		s’il existe une mise à jour, GitHub reçoit votre adresse IP et des détails
		de base sur la requête. L’application vérifie peu après son démarrage, puis
		toutes les 6&nbsp;heures. Cette vérification n’envoie aucune donnée d’espace
		de travail ni d’utilisation. Le paquet Linux <code>.deb</code> ne vérifie
		pas les mises à jour. GitHub traite ces renseignements selon sa
		<a
			href="https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement"
			>déclaration de confidentialité</a
		>
		(en anglais). Nous ne transmettons à GitHub aucun renseignement personnel sur
		nos utilisateurs. Si vous ouvrez un signalement (<em>issue</em>) sur GitHub,
		il est public et régi par les conditions de GitHub.
	</p>

	<h3>Quand vous utilisez l’application de bureau</h3>
	<p>
		Votre espace de travail est un dossier sur votre appareil. À moins que vous
		n’activiez la synchronisation, nous n’en recevons pas le contenu.
		L’application ne nous envoie aucune donnée d’utilisation ni aucun rapport de
		plantage.
	</p>
	<ul>
		<li>
			<strong>Clavardage avec l’IA.</strong> L’IA reste désactivée jusqu’à ce
			que vous connectiez le fournisseur d’IA de votre choix, avec votre propre
			clé ou votre forfait ChatGPT. Quand vous clavardez, Noura envoie à ce
			fournisseur, de votre appareil, vos messages, le fichier
			<code>AGENTS.md</code> de votre espace de travail et ce que l’IA lit avec ses
			outils, comme vos tâches. Les Orbs que vous configurez envoient le même genre
			de contenu quand ils s’exécutent. Dans une conversation, Noura vous demande
			votre accord avant que l’IA modifie votre espace de travail, à moins que vous
			ne désactiviez cette option. La politique de confidentialité du fournisseur
			s’applique. Nous ne recevons rien de tout cela.
		</li>
		<li>
			<strong>Recherche sur le Web.</strong> La recherche sur le Web reste
			activée jusqu’à ce que vous la désactiviez dans les réglages de l’IA.
			Quand une conversation ou un Orb fait une recherche sur le Web, Noura
			envoie la requête, de votre appareil, au fournisseur d’IA de cette
			conversation si ce fournisseur fait lui-même ses recherches&nbsp;: OpenAI,
			y compris votre forfait ChatGPT, Anthropic, DeepSeek, xAI ou OpenRouter.
			Avec tout autre fournisseur, ou si cette recherche échoue, Noura envoie la
			requête à
			<a href="https://exa.ai/privacy-policy">Exa</a>,
			<a href="https://parallel.ai/privacy-policy">Parallel</a> ou
			<a href="https://www.tavily.com/privacy">Tavily</a>, qui n’exigent aucun
			compte. Chacun reçoit la requête et votre adresse IP, et les traite selon
			sa propre politique de confidentialité (en anglais). Quand l’IA lit une
			page Web, ce site reçoit votre adresse IP, comme il la recevrait de votre
			navigateur. Nous ne recevons rien de tout cela.
		</li>
		<li>
			<strong>Clés d’API.</strong> Noura conserve les clés des fournisseurs et votre
			connexion ChatGPT dans le gestionnaire d’identifiants de votre système d’exploitation.
			Elles ne nous parviennent jamais. Si vous continuez avec ChatGPT, c’est OpenAI
			qui gère cette connexion.
		</li>
		<li>
			<strong>Outils d’IA externes.</strong> Si vous connectez un assistant d’IA à
			Noura par le Model Context Protocol (MCP), cet assistant peut lire et modifier
			votre espace de travail sur votre appareil. Noura ne vous demande votre accord
			pour aucune de ses actions. La politique de confidentialité de l’assistant couvre
			ce qu’il envoie à son fournisseur.
		</li>
	</ul>

	<h3 id="sync">Quand vous utilisez la synchronisation</h3>
	<p>
		Vos appareils chiffrent votre espace de travail avant de le téléverser.
		Seuls vos appareils et ceux des personnes que vous invitez en détiennent les
		clés&nbsp;: nous ne pouvons donc pas lire vos notes, vos noms de fichiers ni
		vos pièces jointes. Pour faire fonctionner la synchronisation, notre serveur
		conserve&nbsp;:
	</p>
	<table>
		<thead>
			<tr><th>Quoi</th><th>Détails</th></tr>
		</thead>
		<tbody>
			<tr>
				<td>Compte</td>
				<td>
					Votre adresse courriel, un identifiant de compte qui en est dérivé, la
					confirmation de l’adresse et les clés publiques de vos clés d’accès
				</td>
			</tr>
			<tr>
				<td>Appareils</td>
				<td>
					L’identifiant et les clés publiques de chaque appareil, la liste
					signée des appareils de votre compte et une empreinte du jeton de
					connexion de chaque appareil
				</td>
			</tr>
			<tr>
				<td>Données chiffrées des espaces de travail</td>
				<td>
					Vos fichiers, pièces jointes, historique des versions et nom d’espace
					de travail, tous chiffrés et complétés pour que nous ne voyions que
					leur taille approximative
				</td>
			</tr>
			<tr>
				<td>Registres de synchronisation</td>
				<td>
					Les identifiants des espaces de travail, leur propriétaire, leurs
					membres et leurs rôles, l’appareil à l’origine de chaque modification
					et leur ordre, le moment où vous avez téléversé chaque pièce jointe,
					ainsi que les invitations et les liens de partage en cours
				</td>
			</tr>
			<tr>
				<td>Utilisation</td>
				<td>
					Le stockage utilisé par chaque espace de travail, et le nombre de vos
					espaces de travail et de vos membres, pour appliquer les limites de
					votre forfait
				</td>
			</tr>
			<tr>
				<td>Forfait</td>
				<td>
					Votre forfait, et vos identifiants de client et d’abonnement chez {processor}
				</td>
			</tr>
			<tr>
				<td>Activité</td>
				<td>Le dernier mois où votre compte a utilisé la synchronisation</td>
			</tr>
		</tbody>
	</table>
	<p>
		{legal.syncHost} ({legal.syncHostEntity}) exploite le serveur de
		synchronisation dans son centre de données de {legal.syncRegionFr}. Tout ce
		que présente ce tableau est donc conservé aux États-Unis.
	</p>
	<p>
		Le serveur conserve aussi certaines données brièvement&nbsp;: les liens et
		codes de connexion pendant au plus 10&nbsp;minutes, les compteurs de
		requêtes servant à prévenir les abus, qui contiennent un identifiant
		d’appareil, un identifiant de compte ou une empreinte chiffrée de votre
		adresse IP, pendant environ une minute après chaque période de comptage, et
		les journaux du serveur pendant au plus 14&nbsp;jours. Les journaux
		indiquent le type de requête reçue et son résultat. Ils ne contiennent ni
		identifiant de compte ni données d’espace de travail.
	</p>
	<p>
		Nous vous envoyons par courriel des liens de connexion et des avis sur votre
		compte, par exemple quand un espace de travail atteint sa limite de stockage
		ou quand nous sommes sur le point de vider un compte inactif.
	</p>

	<h3 id="payments">Quand vous achetez un forfait de synchronisation</h3>
	<p>
		{processor} vend nos forfaits de synchronisation à titre de marchand officiel.
		Quand vous en achetez un, {processor} recueille votre nom, votre adresse courriel,
		votre adresse de facturation, vos renseignements de paiement et tout numéro de
		taxe que vous fournissez, et les traite selon sa propre
		<a href={legal.paymentProcessorPrivacyUrl}>politique de confidentialité</a>
		(en anglais). {processor} nous transmet votre adresse courriel, le forfait acheté,
		vos identifiants de client et d’abonnement et l’état de votre abonnement. Nous
		ne recevons pas votre numéro de carte complet.
	</p>

	<h3>Quand vous nous écrivez</h3>
	<p>
		Si vous nous écrivez, nous recevons votre adresse courriel et votre message.
		Nous nous en servons pour vous répondre.
	</p>

	<h2 id="use">L’utilisation des renseignements</h2>
	<p>Nous utilisons les renseignements personnels pour&nbsp;:</p>
	<ul>
		<li>
			faire fonctionner, sécuriser et corriger le site, l’application et la
			synchronisation;
		</li>
		<li>
			vous connecter, synchroniser vos espaces de travail, et appliquer les
			limites et la facturation de votre forfait;
		</li>
		<li>vous envoyer des liens de connexion et des avis sur votre compte;</li>
		<li>répondre à vos messages;</li>
		<li>prévenir la fraude et les abus;</li>
		<li>
			respecter nos obligations légales, comme la tenue des registres fiscaux.
		</li>
	</ul>
	<p>
		Nous n’utilisons pas vos renseignements à des fins publicitaires et ne
		dressons aucun profil de vous.
	</p>
	<p>
		Nous recueillons ces renseignements auprès de vous quand vous visitez le
		site, vous connectez, utilisez la synchronisation, achetez un forfait ou
		nous écrivez, et auprès de {processor} quand vous payez. Nous les utilisons à
		ces fins, et nous vous demanderions votre consentement avant de les utiliser à
		une autre fin.
	</p>

	<h3 id="legal-bases">Fondements juridiques selon le RGPD</h3>
	<p>Si le RGPD s’applique à vous, nous nous appuyons sur&nbsp;:</p>
	<ul>
		<li>
			<strong>notre contrat avec vous</strong>, pour gérer votre compte de
			synchronisation, synchroniser vos espaces de travail, appliquer votre
			forfait et vous envoyer des avis sur votre compte;
		</li>
		<li>
			<strong>notre intérêt légitime</strong> à garder le site et la synchronisation
			sécuritaires, à compter les visites du site, à prévenir les abus et à répondre
			à vos messages;
		</li>
		<li>
			<strong>nos obligations légales</strong>, comme la tenue des registres
			fiscaux et comptables.
		</li>
	</ul>

	<h2 id="share">À qui nous les communiquons</h2>
	<p>
		Nous ne communiquons des renseignements personnels qu’aux destinataires
		suivants&nbsp;:
	</p>
	<ul>
		<li>
			les fournisseurs qui exploitent certaines parties de Noura pour
			nous&nbsp;:
			<ul>
				<li>
					{legal.websiteHost} héberge le site et protège l’accès au serveur de synchronisation.
					Il voit votre adresse IP et les requêtes chiffrées de vos appareils.
				</li>
				<li>
					{legal.analyticsProvider} compte les visites de noura.app pour nous. Il
					reçoit les données de pages vues décrites ci-dessus et les stocke aux
					{legal.analyticsRegionFr}, selon sa
					<a href={legal.analyticsProviderPrivacyUrl}
						>politique de confidentialité</a
					>
					(en anglais).
				</li>
				<li>
					{legal.syncHost} ({legal.syncHostEntity}) exploite les serveurs de
					synchronisation à {legal.syncRegionFr}, aux États-Unis, qui conservent
					les données de votre compte et les données chiffrées de vos espaces de
					travail.
				</li>
				<li>
					{legal.emailProvider} achemine nos liens de connexion et nos courriels liés
					au compte. Il reçoit donc votre adresse courriel et ces messages.
				</li>
				<li>
					Notre fournisseur de courriel achemine les messages que vous nous
					envoyez.
				</li>
			</ul>
		</li>
		<li>
			{processor}, qui vend les forfaits de synchronisation à titre de marchand
			officiel et traite vos renseignements de paiement en tant que responsable
			distinct;
		</li>
		<li>les autorités, quand la loi l’exige;</li>
		<li>
			un acquéreur ou un successeur, si Noura est vendu ou fusionné, avec les
			mêmes protections que celles décrites ici.
		</li>
	</ul>
	<p>
		Les membres d’un espace de travail que vous partagez peuvent voir que vous
		en faites partie et votre rôle. Nous ne vendons ni ne louons jamais de
		renseignements personnels.
	</p>

	<h2 id="location">Où nous les conservons</h2>
	<p>
		Notre entreprise est au Québec, mais la plupart des fournisseurs ci-dessus
		conservent ou traitent des renseignements à l’extérieur du Québec. Vos
		renseignements peuvent donc être communiqués à l’extérieur du Québec et du
		Canada&nbsp;:
	</p>
	<table>
		<thead>
			<tr><th>Fournisseur</th><th>Ce qu’il traite</th><th>Où</th></tr>
		</thead>
		<tbody>
			<tr>
				<td>{legal.websiteHost}</td>
				<td>Le site et le trafic vers le serveur de synchronisation</td>
				<td>Entreprise américaine, serveurs partout dans le monde</td>
			</tr>
			<tr>
				<td>{legal.analyticsProvider}</td>
				<td>Comptes de pages vues sans témoins</td>
				<td>{legal.analyticsRegionFr}</td>
			</tr>
			<tr>
				<td>{legal.syncHost}</td>
				<td>
					Les serveurs de synchronisation, avec les données de votre compte et
					les données chiffrées de vos espaces de travail
				</td>
				<td>États-Unis ({legal.syncRegionFr})</td>
			</tr>
			<tr>
				<td>{legal.emailProvider}</td>
				<td>Les courriels de connexion et liés au compte</td>
				<td>États-Unis</td>
			</tr>
			<tr>
				<td>{processor}</td>
				<td>Les paiements, les taxes et les factures des forfaits</td>
				<td>États-Unis</td>
			</tr>
			<tr>
				<td>GitHub</td>
				<td>
					Le code, les versions publiées et les mises à jour. Il reçoit votre
					adresse IP de votre appareil.
				</td>
				<td>États-Unis</td>
			</tr>
		</tbody>
	</table>
	<p>
		{legal.websiteHost}, {legal.syncHost}, {legal.emailProvider} et {processor} traitent
		chacun vos renseignements selon une entente écrite, leurs conditions de traitement
		des données, qui les limite à nous fournir leur service, exige des mesures de
		sécurité et les oblige à nous signaler tout incident. Nous n’avons pas d’entente
		de ce type avec GitHub, qui n’agit pas pour notre compte. Il reçoit votre adresse
		IP de votre appareil quand vous téléchargez Noura ou une mise à jour, et la traite
		selon sa propre déclaration de confidentialité. {processor} suit aussi sa propre
		<a href={legal.paymentProcessorPrivacyUrl}>politique de confidentialité</a>
		à titre de vendeur de votre forfait. Vous pouvez lire l’<a
			href={legal.syncHostDpaUrl}>entente de traitement des données</a
		>
		et la <a href={legal.syncHostPrivacyUrl}>politique de confidentialité</a>
		d’{legal.syncHost}
		(en anglais).
	</p>
	<p>
		Pour les personnes dans l’Union européenne et au Royaume-Uni, nous nous
		appuyons sur les décisions d’adéquation lorsqu’elles existent, comme pour le
		Canada et pour les entreprises américaines certifiées selon le cadre de
		protection des données UE–États-Unis, et sinon sur les clauses
		contractuelles types de la Commission européenne prévues dans les conditions
		de traitement des données des fournisseurs.
	</p>

	<h2 id="retention">Combien de temps nous les conservons</h2>
	<ul>
		<li>Journaux du serveur du site&nbsp;: 30&nbsp;jours</li>
		<li>
			Événements de pages vues dans {legal.analyticsProvider}&nbsp;: jusqu’à
			7&nbsp;ans, la durée de conservation configurée pour notre projet
		</li>
		<li>Journaux du serveur de synchronisation&nbsp;: au plus 14&nbsp;jours</li>
		<li>Liens et codes de connexion&nbsp;: au plus 10&nbsp;minutes</li>
		<li>
			Votre compte de synchronisation, vos appareils et vos données chiffrées
			d’espaces de travail&nbsp;: jusqu’à ce que vous les supprimiez ou fermiez
			votre compte. Des copies peuvent subsister dans nos sauvegardes jusqu’à
			leur expiration.
		</li>
		<li>
			Comptes Gratuits inactifs&nbsp;: si un compte Gratuit n’utilise pas la
			synchronisation pendant 12&nbsp;mois, nous supprimons ses données
			synchronisées de nos serveurs. Nous vous écrivons au moins 60&nbsp;jours
			avant, et vous reconnecter avant cette date annule la suppression. Les
			fichiers sur vos appareils ne sont pas touchés.
		</li>
		<li>
			Registres de forfait et de facturation&nbsp;: tant que vous avez un
			compte, puis aussi longtemps que l’exigent les lois fiscales et comptables
		</li>
		<li>
			Courriels que vous nous envoyez&nbsp;: le temps nécessaire pour vous
			répondre
		</li>
	</ul>
	<p>
		Quand nous n’avons plus besoin de renseignements pour ces fins, nous les
		détruisons ou les anonymisons.
	</p>

	<h2 id="governance">Notre gestion des renseignements personnels</h2>
	<ul>
		<li>
			{legal.privacyOfficerFr}, est responsable de la protection des
			renseignements personnels chez {legal.entity} et approuve nos façons de les
			traiter.
		</li>
		<li>
			Nous donnons aux personnes qui exploitent le service l’accès aux systèmes
			qui contiennent des renseignements personnels, pour le travail qui
			l’exige.
		</li>
		<li>
			Nous conservons et détruisons les renseignements selon le calendrier
			ci-dessus, et nous tenons un registre des incidents de confidentialité.
		</li>
		<li>
			Pour vous plaindre de notre façon de traiter vos renseignements, écrivez à
			<a href={`mailto:${email}`}>{email}</a>. La personne responsable examine
			votre plainte et vous répond dans les 30&nbsp;jours. Si la réponse ne vous
			satisfait pas, vous pouvez vous adresser à une autorité de contrôle, comme
			l’explique la section suivante.
		</li>
	</ul>

	<h2 id="security">Comment nous les protégeons</h2>
	<p>
		Vos appareils chiffrent votre espace de travail de bout en bout&nbsp;: une
		intrusion dans nos serveurs n’en exposerait donc pas le contenu. Vous vous
		connectez avec une clé d’accès ou un lien envoyé par courriel, alors nous ne
		conservons aucun mot de passe. Nous limitons l’accès du personnel aux
		systèmes qui contiennent des renseignements personnels, et nos services
		utilisent des connexions chiffrées. Si un incident de confidentialité
		présente un risque de préjudice sérieux, nous vous en avisons, ainsi que les
		autorités compétentes, comme la loi l’exige.
	</p>

	<h2 id="rights">Vos droits</h2>
	<p>
		La Loi sur la protection des renseignements personnels dans le secteur privé
		du Québec (modifiée par la Loi&nbsp;25), la Loi sur la protection des
		renseignements personnels et les documents électroniques du Canada (LPRPDE)
		et, si vous habitez dans l’Union européenne ou au Royaume-Uni, le RGPD vous
		donnent des droits sur vos renseignements personnels. Vous pouvez nous
		demander&nbsp;:
	</p>
	<ul>
		<li>
			de vous dire quels renseignements personnels nous détenons sur vous et de
			vous en remettre une copie;
		</li>
		<li>de corriger des renseignements inexacts;</li>
		<li>
			de supprimer vos renseignements ou de fermer votre compte de
			synchronisation;
		</li>
		<li>
			de vous remettre vos renseignements dans un format structuré et couramment
			utilisé;
		</li>
		<li>
			de cesser de diffuser un renseignement vous concernant, ou de désindexer
			un lien qui y mène, dans les cas prévus par la loi;
		</li>
		<li>
			de cesser une utilisation précise, ou de retirer un consentement que vous
			avez donné. Dans l’Union européenne et au Royaume-Uni, vous pouvez aussi
			vous opposer à un traitement fondé sur notre intérêt légitime et demander
			la limitation du traitement.
		</li>
	</ul>
	<p>
		Comme nous ne pouvons pas lire vos données chiffrées d’espaces de travail,
		la copie que nous vous remettons reste chiffrée. Vos appareils détiennent
		les fichiers lisibles. Nous ne prenons aucune décision à votre sujet fondée
		exclusivement sur un traitement automatisé.
	</p>
	<p>
		Écrivez à <a href={`mailto:${email}`}>{email}</a>. Nous répondons dans les
		30&nbsp;jours. Vous pouvez aussi porter plainte auprès d’une autorité de
		protection des renseignements personnels, comme la Commission d’accès à
		l’information du Québec, le Commissariat à la protection de la vie privée du
		Canada, ou l’autorité de protection des données de votre pays dans l’Union
		européenne ou au Royaume-Uni.
	</p>

	<h2 id="children">Enfants</h2>
	<p>
		Noura ne s’adresse pas aux enfants de moins de 16&nbsp;ans, et nous ne
		recueillons pas sciemment leurs renseignements personnels. Si vous croyez
		qu’un enfant nous a fourni des renseignements, écrivez-nous et nous les
		supprimerons.
	</p>

	<h2 id="changes">Modifications de cette politique</h2>
	<p>
		Nous publions les mises à jour sur cette page et changeons la date d’entrée
		en vigueur en haut. Si une modification touche la façon dont nous traitons
		votre compte de synchronisation, nous vous écrivons aussi.
	</p>

	<h2 id="contact">Nous joindre</h2>
	<p>
		{legal.entity}, {addressFr}. Courriel&nbsp;:
		<a href={`mailto:${email}`}>{email}</a>.
	</p>
</LegalPage>

<style>
	code {
		font-size: 14px;
	}
</style>
