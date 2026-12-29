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
		Noura fonctionne sur votre ordinateur, iPhone ou iPad, et vos notes, tâches
		et projets restent dans des fichiers sur votre appareil. Si vous activez la
		synchronisation, nous conservons une copie chiffrée que nous ne pouvons pas
		lire. L’application ne nous envoie aucune donnée d’analyse, et nous ne
		vendons ni ne louons aucun renseignement personnel.
	</p>

	<h2 id="who-we-are">Qui nous sommes</h2>
	<p>
		{legal.entity} (« Noura », « nous ») publie le site Noura et les
		applications Noura pour ordinateur, iPhone et iPad, et exploite la
		synchronisation Noura. Notre entreprise est située au Québec (Canada).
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
		<li>Les applications Noura pour macOS, Windows, Linux, iPhone et iPad</li>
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
		comptons les pages vues et les clics sur les boutons de téléchargement de
		l’application de bureau avec {legal.analyticsProvider} en mode sans témoin,
		sans profil de personne ni conservation d’adresse IP. Votre navigateur
		transmet à {legal.analyticsProvider} l’adresse de la page, le site d’origine,
		ainsi que des renseignements sur votre navigateur et votre appareil. Quand
		vous cliquez sur un bouton de téléchargement, il transmet aussi le système
		d’exploitation, le format de l’installateur et l’emplacement du bouton.
		{legal.analyticsProvider} calcule une empreinte de votre adresse IP avec un sel
		renouvelé chaque jour pour compter les visites sans identifiant persistant, ne
		conserve pas l’adresse et n’ajoute aucune donnée de localisation dans ce mode.
		Ces comptes nous indiquent quelles pages sont consultées et quels
		installateurs sont téléchargés. Le site n’enregistre aucune session, ne
		capture aucun champ de formulaire ni clic général, n’affiche aucun sondage
		et n’évalue aucun indicateur de fonctionnalités. Aucune donnée d’espace de
		travail ou de compte n’est en cause.
	</p>
	<p>
		Notre hébergeur, {legal.websiteHost}, tient des journaux de serveur
		courants&nbsp;: votre adresse IP, votre type de navigateur, la page demandée
		et l’heure. Ces journaux nous servent à garder le site en marche et
		sécuritaire. Voir la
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
		de travail ni d’utilisation. À partir de la version 0.8.0, le
		gestionnaire de paquets de votre système vérifie les mises à jour des paquets
		Linux <code>.deb</code> et <code>.rpm</code>, par noura.app et GitHub. Les deux
		reçoivent votre adresse IP et des détails de base sur la requête. GitHub traite ces renseignements selon sa
		<a
			href="https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement"
			>déclaration de confidentialité</a
		>
		(en anglais). Nous ne transmettons à GitHub aucun renseignement personnel sur
		nos utilisateurs. Si vous ouvrez un signalement (<em>issue</em>) sur GitHub,
		il est public et régi par les conditions de GitHub.
	</p>
	<p>
		Certaines fonctions téléchargent des fichiers à la première utilisation.
		Projets, Graphe, Dictée, Transcription, Chat et Orbs proviennent des versions
		de Noura publiées sur GitHub quand vous les ajoutez, quand un espace que vous
		ouvrez en utilise une absente de votre ordinateur et après une mise à jour de
		Noura. Les
		modèles vocaux proviennent de
		<a href="https://huggingface.co/privacy">Hugging Face</a>, Chrome for
		Testing provient de l’espace de stockage Chrome for Testing de Google, et
		Python, uv, Node et le compilateur d’extensions
		<code>componentize-qjs</code> (téléchargé uniquement lorsque l’IA bâtit une
		extension) proviennent de leurs éditeurs sur GitHub Releases et nodejs.org.
		Ces hôtes reçoivent votre adresse IP et des détails de base sur la requête.
		L’application récupère sa liste d’outils signée sur GitHub à son démarrage
		et environ une fois par jour, et vérifie chaque téléchargement par rapport à
		cette liste ou à l’empreinte fixée dans l’application.
	</p>
	<p>
		Lorsqu’une extension qui utilise l’IA est activée et que vous avez connecté
		un fournisseur d’IA, l’application télécharge environ une fois par jour la
		liste publique des modèles d’IA de
		<a href="https://models.dev">models.dev</a>. La requête n’indique ni qui vous
		êtes, ni les fournisseurs ou les modèles que vous utilisez, ni quoi que ce
		soit sur votre espace de travail. models.dev reçoit votre adresse IP et des
		détails de base sur la requête.
	</p>
	<p>
		Sur iPhone et iPad, Apple distribue l’application et ses mises à jour, et
		toutes les extensions de Noura y sont déjà intégrées. L’application
		télécharge la liste publique des modèles d’IA de models.dev environ une fois
		par jour lorsqu’un fournisseur est connecté.
	</p>

	<h3>Quand vous utilisez l’application</h3>
	<p>
		Votre espace de travail est un dossier sur votre appareil. À moins que vous
		n’activiez la synchronisation, nous n’en recevons pas le contenu. Noura
		conserve aussi ses réglages locaux et d’autres données d’application sur
		votre appareil. L’application ne nous envoie aucune donnée d’utilisation ni
		aucun rapport de plantage. Si vous testez Noura par TestFlight, Apple
		recueille des rapports de plantage, des données d’utilisation et les
		commentaires que vous envoyez, et les partage avec nous. La dictée, la
		transcription, le navigateur des Orbs, la connexion ChatGPT et les serveurs
		MCP ne sont offerts que sur ordinateur.
	</p>
	<ul>
		<li>
			<strong>Clavardage avec l’IA et Orbs.</strong> L’IA reste désactivée
			jusqu’à ce que vous connectiez le fournisseur d’IA de votre choix, avec
			votre propre clé ou un forfait ChatGPT Plus ou Pro. Quand vous clavardez
			ou qu’un Orb s’exécute, Noura envoie vos messages à ce fournisseur, de
			votre appareil, avec le contexte utilisé par l’exécution&nbsp;: les
			fichiers
			<code>AGENTS.md</code> qu’elle charge, les Agent Skills que vous avez activées,
			les instructions et la mémoire d’un Orb, le plan de la conversation, ainsi que
			ce que les outils de l’IA lisent ou retournent, comme vos notes, tâches, fichiers,
			sorties de commandes, pages Web et résultats de recherche. Les clavardages,
			les plans, les fiches d’exécution, les fichiers d’Orb et les autorisations sont
			conservés dans votre espace de travail ou les données de l’application et sont
			synchronisés avec l’espace de travail si vous activez la synchronisation; seul
			ce qu’une exécution envoie parvient au fournisseur. La politique de confidentialité
			du fournisseur s’applique. Nous ne recevons rien de tout cela.
		</li>
		<li>
			<strong>Clavardage et Orbs sur iPhone et iPad.</strong> Chat envoie vos
			messages et les notes qu’il lit au fournisseur d’IA que vous connectez,
			avec votre propre clé. L’écran où vous le connectez nomme cette
			entreprise, et rien ne lui est envoyé avant que vous appuyiez sur Connect.
			Disconnect retire la clé de l’appareil et arrête une réponse en cours. Les
			Orbs ne s’exécutent pas sur iPhone ni sur iPad. Un message que vous
			envoyez à un Orb depuis l’appareil passe par la synchronisation chiffrée
			jusqu’à un ordinateur qui l’exécute, et cet ordinateur l’envoie à son
			propre fournisseur d’IA. Dans un espace de travail partagé, il peut s’agir
			de l’ordinateur et du fournisseur d’un autre membre.
		</li>
		<li>
			<strong>Approbations, modes et exécutions.</strong> Les nouveaux Orbs et les
			clavardages ordinaires démarrent en mode Auto&nbsp;: les lectures et les modifications
			réversibles s’exécutent, et Noura demande avant toute action conséquente comme
			supprimer des fichiers, lire ou écrire à l’extérieur des dossiers d’un Orb,
			contacter un hôte ou un site non autorisé, modifier un fichier d’instructions
			ou dépenser de l’argent. Le mode Ask demande aussi avant les modifications réversibles.
			L’accès complet (Full access) s’exécute sans demander, sauf pour les paiements
			ou les achats&nbsp;; ses commandes s’exécutent avec les permissions de votre
			compte d’utilisateur, hors du bac à sable et de l’espace de travail, et échappent
			à Undo run. Sur un ordinateur où Noura ne peut pas isoler les commandes dans
			un bac à sable, chaque commande demande d’abord votre accord dans tous les modes
			sauf l’accès complet. Les exécutions qui attendent une approbation, une question,
			ou que vous vous connectiez ou payiez, apparaissent dans Waiting for you. Les
			Orbs peuvent aussi démarrer selon un horaire ou un événement pendant que Noura
			est ouvert; après 7 jours sans vous, Noura suspend leurs déclencheurs jusqu’à
			votre réponse. Chaque exécution a des limites sur le nombre de réponses, le
			temps, les jetons et les refus, et s’arrête pour vous quand elle en atteint
			une. Quand une conversation dépasse la fenêtre de contexte du modèle, Noura
			résume les messages plus anciens et envoie ce résumé à leur place; les messages
			d’origine restent dans vos fichiers de conversation. Noura tient un journal
			d’activité pour chaque exécution et conserve les copies d’Undo run uniquement
			sur cet appareil; elle supprime les copies d’annulation après 30 jours, ou plus
			tôt quand elles dépassent 500 Mo.
		</li>
		<li>
			<strong>Navigateur et pages Web.</strong> Un Orb dont le navigateur est activé,
			et un clavardage ordinaire qui utilise les outils de navigateur, obtient son
			propre profil Chrome for Testing sur votre appareil, avec ses propres témoins
			et données de sites. Les sites que vous visitez reçoivent votre adresse IP et
			les requêtes de page de votre appareil, comme depuis un navigateur. Noura masque
			les champs de mot de passe, de carte de paiement et de code à usage unique à
			l’IA, les noircit dans les captures d’écran et met l’exécution en pause pour
			que vous vous connectiez ou payiez vous-même. Les politiques de confidentialité
			et les conditions des sites s’appliquent. Nous ne recevons rien de tout cela.
		</li>
		<li>
			<strong>Recherche sur le Web.</strong> Sur un ordinateur, la recherche sur
			le Web reste activée jusqu’à ce que vous la désactiviez dans les réglages
			de l’IA. Sur iPhone et iPad, Chat peut effectuer des recherches sur le Web
			lorsqu’un fournisseur est connecté. Quand une conversation ou un Orb fait
			une recherche sur le Web, Noura envoie la requête, de votre appareil, au
			fournisseur d’IA de cette conversation si ce fournisseur fait lui-même ses
			recherches&nbsp;: OpenAI, y compris votre forfait ChatGPT, Anthropic,
			DeepSeek, xAI ou OpenRouter. Avec tout autre fournisseur, Noura envoie la
			requête à
			<a href="https://exa.ai/privacy-policy">Exa</a>,
			<a href="https://parallel.ai/privacy-policy">Parallel</a> ou
			<a href="https://www.tavily.com/privacy">Tavily</a>, qui n’exigent aucun
			compte. Sur un ordinateur, elle le fait aussi si la recherche du
			fournisseur échoue. Sur iPhone et iPad, elle ne le fait pas et la
			recherche échoue à la place. Chacun reçoit la requête et votre adresse IP,
			et les traite selon sa propre politique de confidentialité (en anglais).
			Quand l’IA lit une page Web, ce site reçoit votre adresse IP, comme il la
			recevrait de votre navigateur, et le texte de la page est envoyé au
			fournisseur d’IA quand l’IA le lit. Nous ne recevons rien de tout cela.
		</li>
		<li>
			<strong>Dictée et transcription.</strong> La dictée et la transcription enregistrent
			votre microphone, et la transcription peut aussi enregistrer le son produit
			par d’autres applications. Noura transcrit la parole sur votre appareil avec
			un modèle que vous téléchargez. L’audio, les enregistrements en cours, la dernière
			dictée et vos réglages vocaux restent dans les données de l’application sur
			votre appareil et ne se synchronisent pas; une transcription et ses notes sont
			enregistrées dans votre espace de travail, qui se synchronise si vous activez
			la synchronisation. Quand vous résumez une réunion, Noura envoie la transcription,
			vos notes et les détails de la réunion au fournisseur d’IA de votre choix.
		</li>
		<li>
			<strong>Clés d’API.</strong> Noura conserve les clés des fournisseurs et votre
			connexion ChatGPT dans le gestionnaire d’identifiants de votre système d’exploitation.
			Elle conserve l’adresse courriel de votre compte ChatGPT et l’enregistrement
			du client dans les données de l’application. Elles ne nous parviennent jamais.
			Si vous continuez avec ChatGPT, c’est OpenAI qui gère cette connexion.
		</li>
		<li>
			<strong>Outils d’IA externes et serveurs MCP.</strong> Si vous connectez un
			assistant d’IA externe à Noura par le Model Context Protocol (MCP), cet assistant
			peut lire et modifier votre espace de travail sur votre appareil sans demande
			d’accord, selon sa propre politique de confidentialité. Si vous configurez
			des serveurs MCP sortants pour le Chat ou les Orbs, Noura conserve leurs
			identifiants dans le gestionnaire d’identifiants de votre système
			d’exploitation et communique directement de votre appareil avec les
			serveurs que vous configurez; nous ne recevons jamais ces échanges.
		</li>
		<li>
			<strong>Widgets et partage sur iPhone et iPad.</strong> Les widgets lisent
			un bref résumé des tâches du jour et le titre de votre dernière note. Ce
			que vous partagez vers Noura depuis une autre application attend sur
			l’appareil jusqu’à ce que vous ouvriez Noura.
		</li>
	</ul>

	<h3 id="sync">Quand vous utilisez la synchronisation</h3>
	<p>
		Vos appareils chiffrent votre espace de travail avant de le téléverser.
		Seuls vos appareils, ceux des personnes que vous invitez et toute trousse de
		récupération que vous exportez en détiennent les clés&nbsp;: nous ne pouvons
		donc pas lire vos notes, vos noms de fichiers ni vos pièces jointes. Vos
		clés d’accès restent sur votre appareil ou votre authentificateur; nous ne
		conservons que leurs clés publiques. Pour faire fonctionner la
		synchronisation, notre serveur conserve&nbsp;:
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
					confirmation de l’adresse, les clés publiques de vos clés d’accès et
					l’historique signé des appareils et de l’identité de récupération
					ajoutés à votre compte ou retirés de celui-ci
				</td>
			</tr>
			<tr>
				<td>Appareils</td>
				<td>
					L’identifiant et les clés publiques de chaque appareil, la liste
					signée des appareils de votre compte, les appareils qui ont une
					session et une empreinte du jeton de connexion de chaque appareil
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
					membres et leurs rôles, les changements de membres et les invitations,
					l’appareil qui a modifié chaque identifiant d’objet aléatoire et
					combien de fois, si un objet a été supprimé, les tailles complétées,
					le moment où vous avez téléversé chaque pièce jointe, les liens de
					partage (empreinte du jeton, expiration et instantané chiffré) et le
					profil chiffré de l’espace de travail
				</td>
			</tr>
			<tr>
				<td>Baux d’exécution</td>
				<td>
					Dans un espace de travail synchronisé, un identifiant aléatoire opaque
					pour le bail d’une exécution d’Orb, l’appareil qui le détient, et le
					moment où elle a commencé, été déplacée, renouvelée ou terminée
				</td>
			</tr>
			<tr>
				<td>Utilisation</td>
				<td>
					Le stockage utilisé par chaque espace de travail, le nombre de vos
					espaces de travail et de vos membres, et vos transferts quotidiens,
					pour appliquer les limites de votre forfait
				</td>
			</tr>
			<tr>
				<td>Forfait</td>
				<td>
					Votre forfait, l’état et la période de facturation de votre
					abonnement, le prix et la devise, le pays et la région de facturation,
					ainsi que vos identifiants de client et d’abonnement chez {processor}
				</td>
			</tr>
			<tr>
				<td>Consentements</td>
				<td>
					Vos réponses au paiement acceptant le forfait, le renouvellement et le
					début immédiat, avec l’heure, le forfait et la version du texte
				</td>
			</tr>
			<tr>
				<td>Activité</td>
				<td>
					Le dernier mois où votre compte a utilisé la synchronisation, le
					nombre d’avis d’inactivité reçus et la langue de vos pages de compte
				</td>
			</tr>
		</tbody>
	</table>
	<p>
		{legal.syncHost} ({legal.syncHostEntity}) exploite le serveur de
		synchronisation dans son centre de données de {legal.syncRegionFr}. Tout ce
		que présente ce tableau est donc conservé aux États-Unis. Cloudflare se
		place devant le serveur et conserve nos sauvegardes chiffrées dans
		Cloudflare R2, qui chiffre les données stockées au repos. Cloudflare voit
		votre adresse IP et les requêtes chiffrées de vos appareils. Nous conservons
		les sauvegardes chiffrées pendant au plus 30 jours, puis elles expirent.
	</p>
	<p>
		Dans Paramètres > Synchronisation (Settings > Sync), vous pouvez supprimer
		une copie synchronisée d’un espace de travail avec
		<strong>Delete synced copy</strong>. Cela retire l’espace de travail de nos
		serveurs et arrête sa synchronisation sur tous les appareils; les fichiers
		sur vos appareils restent. La copie active sur nos serveurs devient
		immédiatement inaccessible, et notre entretien courant récupère les objets
		chiffrés stockés peu après, généralement en quelques minutes; l’entretien
		passe toutes les 60 secondes. Nous conservons un identifiant aléatoire
		opaque pour l’espace de travail fermé afin d’empêcher sa réutilisation; il
		n’est plus lié à votre compte après la fermeture. Des copies peuvent
		subsister dans les sauvegardes chiffrées pendant au plus 30 jours. Nous ne
		prévoyons pas restaurer une copie supprimée à partir des sauvegardes, sauf
		dans le cadre d’une reprise après sinistre.
	</p>
	<p>
		Dans Paramètres > Compte (Settings > Account), ou Settings > Sync &amp;
		account sur iPhone et iPad, vous pouvez supprimer tout votre compte de
		synchronisation avec <strong>Delete account</strong>, ou nous écrire si vous
		ne pouvez pas ouvrir l’application. Si vous avez un
		abonnement payant actif, nous l’annulons auprès de {processor} avant toute
		suppression; si l’annulation échoue, le compte reste ouvert pour que vous ne
		continuiez pas à payer pour un compte supprimé. La suppression de votre
		compte efface de nos serveurs votre adresse courriel, vos clés d’accès, vos
		appareils, vos sessions actives, les données de votre compte, votre
		appartenance aux espaces partagés et chaque espace de travail que vous
		possédez, avec ses données chiffrées et ses pièces jointes. La
		synchronisation s’arrête, et vos fichiers locaux restent intacts. Les
		espaces de travail partagés qui appartiennent à d’autres personnes restent
		ouverts pour elles sans vous; si un espace appartenant à quelqu’un d’autre
		mentionne encore votre compte dans son historique signé des membres, notre
		serveur conserve uniquement les enregistrements de clés cryptographiques
		nécessaires pour vérifier cet historique. Des copies peuvent subsister dans
		les sauvegardes chiffrées pendant au plus 30&nbsp;jours, jusqu’à leur
		expiration.
	</p>
	<p>
		Si vous exportez une trousse de récupération, nous ne recevons jamais le
		fichier de la trousse ni son secret. Le serveur conserve la clé publique de
		votre identité de récupération dans l’historique de votre compte et des
		copies chiffrées des clés d’espaces de travail pour elle. Quiconque détient
		à la fois le fichier de la trousse et son secret peut déchiffrer vos données
		synchronisées et récupérer un appareil dans votre compte; gardez-les
		séparés.
	</p>
	<p>
		Le serveur conserve aussi certaines données brièvement&nbsp;: les liens,
		codes, autorisations d’appareil et défis de connexion pendant au plus
		10&nbsp;minutes, supprimés dès leur utilisation; les compteurs de requêtes
		et de transferts servant à prévenir les abus, qui contiennent un identifiant
		d’appareil, un identifiant de compte ou une empreinte chiffrée de votre
		adresse IP, les comptes par minute étant supprimés dans la minute suivant
		chaque période de comptage et les comptes de transferts quotidiens
		réinitialisés chaque jour UTC; et les journaux du serveur pendant au plus
		14&nbsp;jours. Les journaux indiquent des gabarits de route, des
		identifiants de requête et des codes de statut; ils ne contiennent ni
		identifiant de compte, ni contenu d’enregistrement, ni jeton, ni donnée
		d’espace de travail. Les baux d’exécution sont supprimés 24&nbsp;heures
		après la fin de l’exécution. L’instantané chiffré d’un lien de partage est
		supprimé quand le lien expire ou est révoqué. Une invitation expire après
		7&nbsp;jours; après son approbation ou sa révocation, nous n’en conservons
		que l’identifiant jusqu’à cette expiration.
	</p>
	<p>
		Les pages de compte à sync.noura.app utilisent un témoin de session
		essentiel pour vous garder connecté, un témoin de langue pour retenir votre
		choix et un témoin de courte durée pour transporter un choix de forfait.
		Elles n’enregistrent aucun témoin d’analyse. La visionneuse de partage
		conserve dans le stockage local de votre navigateur le numéro de version le
		plus élevé d’une note partagée qu’elle a affiché. La
		<a href={resolve('/fr/cookies/')}>politique relative aux témoins</a> les décrit.
	</p>
	<p>
		Nous vous envoyons par courriel des liens de connexion et des avis sur votre
		compte, par exemple quand un espace de travail atteint sa limite de stockage
		ou dépasse votre forfait, ou quand nous sommes sur le point de vider un
		compte inactif.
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
			sécuritaires, à compter les visites du site et les clics de téléchargement,
			à prévenir les abus et à répondre à vos messages;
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
					{legal.websiteHost} héberge le site, se place devant le serveur de synchronisation
					pour le protéger et conserve nos sauvegardes chiffrées dans Cloudflare R2.
					Il voit votre adresse IP, les requêtes chiffrées de vos appareils et nos
					sauvegardes chiffrées.
				</li>
				<li>
					{legal.analyticsProvider} compte les visites et les clics de
					téléchargement sur noura.app pour nous. Il reçoit les données de pages
					vues et de clics de téléchargement décrites ci-dessus et les stocke aux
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
				<td>
					Le site, le trafic vers le serveur de synchronisation et les
					sauvegardes chiffrées dans Cloudflare R2
				</td>
				<td>Entreprise américaine, serveurs partout dans le monde</td>
			</tr>
			<tr>
				<td>{legal.analyticsProvider}</td>
				<td>Comptes de pages vues et de clics de téléchargement sans témoins</td>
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
					Le code, les versions publiées, les extensions de Noura, le manifeste d’outils, les fichiers de
					version de Python, d’uv et de <code>componentize-qjs</code>, et les
					mises à jour. Il reçoit votre adresse IP de votre appareil.
				</td>
				<td>États-Unis</td>
			</tr>
			<tr>
				<td>Google, Hugging Face, Node.js et models.dev</td>
				<td>
					Les téléchargements de Chrome for Testing, de modèles vocaux, de Node
					et de la liste des modèles d’IA. Ils reçoivent votre adresse IP de votre appareil.
				</td>
				<td>États-Unis et ailleurs</td>
			</tr>
		</tbody>
	</table>
	<p>
		{legal.websiteHost}, {legal.analyticsProvider}, {legal.syncHost}, {legal.emailProvider}
		et {processor} traitent chacun vos renseignements selon une entente écrite, leurs
		conditions de traitement des données, qui les limite à nous fournir leur service,
		exige des mesures de sécurité et les oblige à nous signaler tout incident. Nous
		n’avons pas d’entente de ce type avec GitHub, Google, Hugging Face, Node.js ou
		models.dev,
		qui n’agissent pas pour notre compte. Ils reçoivent votre adresse IP de votre
		appareil quand vous téléchargez Noura, une mise à jour, une extension de
		Noura, un outil, un modèle vocal ou la liste des modèles d’IA, et la traitent
		selon leur propre déclaration de confidentialité. {processor}
		suit aussi sa propre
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
			Événements de pages vues et de clics de téléchargement dans
			{legal.analyticsProvider}&nbsp;: jusqu’à
			7&nbsp;ans, la période de conservation des événements actuellement
			applicable à notre projet. {legal.analyticsProvider} supprime les événements
			expirés lors d’un nettoyage mensuel, de sorte qu’ils peuvent rester jusqu’à
			environ deux mois de plus, et ses sauvegardes d’événements expirent en environ
			deux semaines.
		</li>
		<li>Journaux du serveur de synchronisation&nbsp;: au plus 14&nbsp;jours</li>
		<li>
			Liens et codes de connexion&nbsp;: au plus 10&nbsp;minutes; compteurs de
			requêtes&nbsp;: comptes par minute supprimés dans la minute suivant chaque
			période, et comptes de transferts quotidiens réinitialisés chaque jour UTC
		</li>
		<li>Baux d’exécution&nbsp;: 24&nbsp;heures après la fin de l’exécution</li>
		<li>
			Invitations et liens de partage&nbsp;: les invitations expirent en
			7&nbsp;jours; les liens de partage expirent en 1 à 30&nbsp;jours ou sont
			révoqués, et nous supprimons l’instantané à ce moment
		</li>
		<li>
			Votre compte de synchronisation et vos appareils&nbsp;: tant que votre
			compte est ouvert. Vous pouvez retirer des appareils ou supprimer tout
			votre compte de synchronisation dans Paramètres > Compte (Settings >
			Account), ou nous écrire pour le demander. Si un espace partagé appartenant
			à quelqu’un d’autre mentionne encore votre compte dans son historique signé
			des membres, nous conservons uniquement les enregistrements de clés
			cryptographiques nécessaires pour vérifier cet historique.
		</li>
		<li>
			Données chiffrées des espaces de travail&nbsp;: jusqu’à ce que vous
			supprimiez une copie synchronisée dans Paramètres > Synchronisation
			(Settings > Sync), supprimiez votre compte dans Paramètres > Compte
			(Settings > Account), nous demandiez de le fermer, ou qu’un espace de
			travail se ferme selon les conditions du forfait. Vous pouvez aussi
			désactiver la synchronisation d’un dossier et quitter un espace de travail
			dans l’application.
		</li>
		<li>
			Sauvegardes chiffrées&nbsp;: conservées pendant au plus 30&nbsp;jours,
			puis elles expirent; nous ne prévoyons pas restaurer une copie supprimée à
			partir des sauvegardes, sauf dans le cadre d’une reprise après sinistre
		</li>
		<li>
			Comptes Gratuits inactifs&nbsp;: si un compte Gratuit et toutes les
			personnes des espaces de travail qu’il possède passent 10&nbsp;mois sans
			utiliser la synchronisation, nous envoyons un premier avis par courriel,
			puis un deuxième à 11&nbsp;mois. À 13&nbsp;mois, nous fermons les espaces
			de travail que le compte possède et supprimons leurs données
			synchronisées, au moins 60&nbsp;jours après le premier avis. Ouvrir Noura
			ou vous connecter à sync.noura.app avant cette date rend le compte actif
			et annule la suppression, et passer à un forfait payant les garde aussi.
			Les fichiers sur vos appareils ne sont pas touchés.
		</li>
		<li>
			Registres de forfait et de facturation&nbsp;: tant que vous avez un
			compte, puis aussi longtemps que l’exigent les lois fiscales et comptables
		</li>
		<li>
			Registres de consentement pour les forfaits payants&nbsp;: 3&nbsp;ans
		</li>
		<li>
			Identifiants d’événements de facturation de notre fournisseur de
			paiement&nbsp;: 100&nbsp;jours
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
			de supprimer vos renseignements, de supprimer une copie synchronisée dans
			Paramètres > Synchronisation, ou de supprimer votre compte de
			synchronisation dans Paramètres > Compte;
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
		Vous pouvez supprimer une copie synchronisée dans Paramètres >
		Synchronisation ou supprimer tout votre compte de synchronisation dans
		Paramètres > Compte en tout temps. Pour toute autre demande, écrivez à
		<a href={`mailto:${email}`}>{email}</a>. Nous répondons dans les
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
