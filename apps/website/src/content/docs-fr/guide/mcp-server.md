---
title: Serveur MCP
navLabel: Serveur MCP
description: Branchez des clients d’IA de bureau externes à un espace de travail Noura via stdio grâce au serveur Model Context Protocol intégré.
tab: guide
group: IA et Orbs
order: 11
contentType: How-to
---

Noura intègre un serveur Model Context Protocol (MCP) sur stdio pour un espace de travail à la fois. Le binaire de bureau (`noura mcp`) et le binaire autonome `noura-mcp` partagent la même implémentation dans `crates/mcp-server`, exposant 7 outils du cœur ainsi que les outils approuvés de chaque extension active. Chaque écriture passe par `app-core` et écrit de façon durable sur le disque avant de répondre.

## Commande et options

Indiquez le dossier cible avec `--workspace` et, si besoin, remplacez le dossier de profil local avec `--app-data`.

```sh
noura mcp --workspace /path/to/your_workspace
noura-mcp --workspace /path/to/your_workspace --app-data /path/to/your_app_data
```

La sortie standard (`stdout`) transporte exclusivement les trames du protocole MCP ; les avertissements, erreurs et diagnostics `RUST_LOG` (`warn` par défaut) vont sur `stderr` afin que les clients les consignent dans leurs journaux.

Vérifiez le chemin binaire que vous donnez aux clients :

- macOS : déplacez Noura dans `/Applications` avant de configurer un client MCP. Lancer l’application depuis une image disque téléchargée déclenche `AppTranslocation`, dont le chemin temporaire change à chaque lancement.
- Linux : avec une AppImage, pointez vers le fichier `.AppImage` lui-même plutôt que le dossier temporaire `/tmp/.mount_...`. Les paquets installent `/usr/bin/noura`.
- Windows : pointez vers le chemin de votre exécutable `noura.exe` installé.

## Configurer un client MCP

Ouvrez **Settings > External tools** dans Noura pour copier une configuration préremplie pour votre exécutable et lancer **Test connection**. Le test exécute la commande exactement comme un client MCP et affiche le nom ainsi que la version du serveur.

Pour les clients comme Claude Desktop ou Cursor qui lisent un objet JSON `mcpServers`, ajoutez une entrée similaire :

```json
{
	"mcpServers": {
		"noura": {
			"command": "/Applications/Noura.app/Contents/MacOS/noura",
			"args": ["mcp", "--workspace", "/path/to/your_workspace"]
		}
	}
}
```

## Outils du cœur

Le serveur enregistre aussitôt ces 7 outils du cœur, avant même la fin du démarrage des extensions actives.

| Outil | Paramètres | Lecture seule | Comportement |
| --- | --- | --- | --- |
| `workspace.search` | `query`, et en option `type`, `folder`, `tag` | Non | Cherche notes et fichiers ; chaque mot correspond en texte brut avec préfixe partiel. |
| `workspace.read` | `id` ou `path` | Non | Lit une note, tâche, projet ou fichier Markdown avec propriétés, corps et `revision`. |
| `notes.create` | `title`, et en option `body`, `folder` | Non | Crée une note Markdown dont le nom de fichier dérive de `title` (doit être libre). |
| `notes.update` | `id`, `expected_revision`, et en option `title`, `body`, `properties` | Non | Met à jour titre, corps ou propriétés (`null` retire une clé) si le fichier correspond à `expected_revision`. |
| `links.backlinks` | `id` ou `path` | Oui | Liste les notes pointant vers un fichier, avec contexte (`before`, `highlight`, `after`) ou nom de propriété. |
| `links.outgoing` | `id` ou `path` | Oui | Liste dans l’ordre les liens d’une note, y compris les cibles non résolues. |
| `links.unlinked` | `id` ou `path` | Oui | Liste jusqu’à 200 notes mentionnant le titre ou les alias d’un fichier sans lien, avec un drapeau `complete`. |

Fournissez toujours soit `id`, soit `path` à `workspace.read` et aux trois outils `links.*`. Omettre les deux ou fournir les deux renvoie `id_or_path_required`.

## Outils des extensions

Les outils exportés par les extensions actives apparaissent sous `<plugin_id>.<tool_name>`, par exemple `tasks.list`, avec le schéma JSON de l’extension et les capacités approuvées sur cet appareil. Les outils d’une extension créée par l’IA ne fonctionnent que dans Noura : le serveur ne les propose pas. Le serveur répond à l’initialisation MCP `initialize` avant la fin du chargement des extensions : les outils du cœur répondent aussitôt, tandis que le premier `list_tools` ou appel d’outil d’extension attend leur démarrage.

Si une extension déclare un outil portant le même nom complet qu’un outil du cœur, l’outil du cœur l’emporte et celui de l’extension est ignoré. Lorsqu’une extension est désactivée ou désinstallée après le démarrage, appeler son outil renvoie `plugin_disabled` ou `plugin_not_installed`, retire ses outils du routeur et envoie `notifications/tools/list_changed` au client.

## Révisions, erreurs et sécurité

`notes.update` vérifie `expected_revision` (l’empreinte BLAKE3 renvoyée par `workspace.read`). Si une autre application a modifié la note entre-temps, la mise à jour échoue au lieu d’écraser ces changements.

> [!WARNING] Connecter un client MCP externe autorise aussitôt cette application à lire et modifier l’espace de travail sans confirmation par appel. Ne connectez que des applications de confiance.

Les écritures MCP respectent les mêmes règles de chemin que l’application de bureau et refusent `.noura`, les traversées de répertoires, les liens symboliques dans les cibles de modification et les noms réservés comme `AGENTS.md`. Les erreurs renvoient du JSON muni de champs `code` et `message` stables, dont `tool_stopped` si un processus s’arrête avant de répondre.

Découvrez comment les outils d’extension déclarent leurs schémas et effets dans [Capacités et interfaces](/fr/docs/plugins/capabilities-and-interfaces/), et consultez les frontières de sécurité dans [Architecture et sécurité](/fr/docs/reference/architecture-and-security/).
