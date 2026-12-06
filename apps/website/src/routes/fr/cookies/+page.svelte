<script lang="ts">
	import { resolve } from '$app/paths';
	import LegalPage from '$lib/components/LegalPage.svelte';
	import { openCookieSettings } from '$lib/cookie-consent.svelte';
	import { siteConfig } from '$lib/site-config';

	const legal = siteConfig.legal;
</script>

<LegalPage
	locale="fr"
	title="Politique relative aux témoins"
	description="Comment noura.app utilise le stockage essentiel du navigateur, pourquoi nous n’utilisons aucun témoin publicitaire ou analytique, et vos réglages."
	path="fr/cookies/"
>
	<p class="note">
		noura.app n’utilise aucun témoin de suivi, publicitaire ni d’analyse.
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
		Nous conservons un seul élément, et seulement dans votre propre
		navigateur&nbsp;:
	</p>
	<table>
		<thead>
			<tr><th>Nom</th><th>Type</th><th>Utilité</th><th>Durée</th></tr>
		</thead>
		<tbody>
			<tr>
				<td><code>noura-cookie-consent</code></td>
				<td>Stockage local, essentiel</td>
				<td>
					Retient votre choix relatif aux témoins pour que le bandeau ne
					réapparaisse pas
				</td>
				<td>Jusqu’à ce que vous effaciez les données de votre navigateur</td>
			</tr>
		</tbody>
	</table>
	{#if siteConfig.optionalCookies.length > 0}
		<p>Avec votre consentement, nous utilisons aussi&nbsp;:</p>
		<ul>
			{#each siteConfig.optionalCookies as category (category.id)}
				<li><strong>{category.label}&nbsp;:</strong> {category.purpose}</li>
			{/each}
		</ul>
	{/if}

	<h2>Autres sites</h2>
	<p>
		Les liens vers GitHub et d’autres sites mènent à des services qui ont leur
		propre politique sur les témoins. GitHub peut enregistrer des témoins quand
		vous téléchargez Noura ou visitez notre dépôt.
	</p>

	<h2>Vos choix</h2>
	<p>
		<button type="button" class="link" onclick={openCookieSettings}
			>Ouvrez les paramètres des témoins</button
		> pour revoir votre choix. Vous pouvez aussi bloquer ou supprimer les témoins
		et le stockage local dans les réglages de votre navigateur. Si vous bloquez le
		stockage local, le site vous redemande votre choix à chaque visite.
	</p>

	<h2>Questions</h2>
	<p>
		Écrivez à <a href={`mailto:${legal.contactEmail}`}>{legal.contactEmail}</a>.
		La <a href={resolve('/fr/privacy/')}>politique de confidentialité</a> explique
		comment nous traitons les renseignements personnels.
	</p>
</LegalPage>

<style>
	.link {
		padding: 0;
		border: 0;
		background: none;
		color: #4f4cc4;
		font: inherit;
		text-decoration: underline;
		cursor: pointer;
	}
	code {
		font-size: 14px;
	}
</style>
