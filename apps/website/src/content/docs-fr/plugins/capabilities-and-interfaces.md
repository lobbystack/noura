---
title: Capacités et interfaces
navLabel: Capacités et interfaces
description: Référence des capacités d’extension, limites d’exécution, interfaces WIT, effets d’outils et règles d’approbation.
tab: plugins
group: Extensions
order: 3
contentType: Reference
---

Chaque extension Noura déclare ses permissions sous forme de tables `[[capabilities]]` dans `plugin.toml`. L’utilisateur approuve chaque capacité, hôte réseau, cible de commande et outil en lecture seule sur chaque appareil avant l’exécution du code, et `crates/plugin-host` vérifie ces autorisations à chaque appel entrant ou sortant. Les interfaces `buttons`, `clock`, `config`, `config-events`, `errors`, `locale`, `types` et `ui` n’exigent aucune capacité.

## Référence des capacités

Ajoutez une entrée `[[capabilities]]` par capacité appelée ou exportée par votre extension. Tout appel sans autorisation déclarée ou approuvée échoue avec `capability-not-declared`.

| Capacité | Champs supplémentaires du manifeste | Droits accordés | Interfaces |
| --- | --- | --- | --- |
| `workspace-read` | aucun | Lire fichiers, dossiers et objets gérés. | `workspace`, `links` |
| `object-types` | aucun | Déclarer des types d’objets avec panneaux de propriétés et gérer leurs fichiers. | `object-types`, `objects` |
| `views` | aucun | Ajouter des pages au rail et ouvrir des pages ou objets après une action utilisateur. | `view`, `navigation`, `graph` |
| `network` | `hosts` | Envoyer des requêtes HTTPS aux hôtes approuvés. | `network` |
| `commands` | `targets` (facultatif) | Offrir des commandes de palette et appeler les commandes listées d’autres extensions. | `commands`, `command-calls` |
| `inbox-sections` | aucun | Ajouter des sections via l’interface `inbox`. | `inbox` |
| `settings` | aucun | Ajouter une page sous **Réglages > Extensions**. | `settings` |
| `tools` | `read-only`, `words` (facultatifs) | Exposer des outils aux clavardages IA de Noura et aux clients MCP connectés. | `tools` |
| `ai` | aucun | Clavarder via les fournisseurs configurés, exécuter des invites ponctuelles et gérer les Orbs. | `ai` |
| `speech` | aucun | Capter le micro ou l’audio système et transcrire localement la parole. | `speech`, `recording-signals`, `kernel-events` |
| `global-shortcuts` | `shortcuts` | Répondre aux raccourcis globaux listés dans n’importe quelle application. | `global-shortcuts`, `kernel-events` |
| `paste` | aucun | Coller du texte dans l’application active et copier dans le presse-papiers. | `paste` |
| `menu-bar-items` | aucun | Ajouter des éléments à la barre des menus ou à la zone de notification. | `menu-bar`, `kernel-events` |
| `notifications` | aucun | Afficher des notifications OS avec actions interactives. | `notifications`, `kernel-events` |
| `events` | `events` | Émettre des événements nommés qui déclenchent les Orbs correspondants. | `events` |

## Imports, exports et interfaces de types

Chaque interface de `noura:plugin@0.1.1` dispose d’une page de référence et d’un exemple vérifié en CI dans le dépôt.

### Imports hôtes

Les extensions appellent ces modules pour lire l’état ou invoquer des services du cœur :

- [ai](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/ai.md) : fournisseurs d’IA configurés, clavardages d’espace, invites ponctuelles et Orbs.
- [buttons](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/buttons.md) : donner leurs icônes aux boutons de votre extension, et un drapeau ou un point à ses sélecteurs (aucune capacité requise).
- [clock](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/clock.md) : instant courant et fuseau horaire de l’appareil (aucune capacité requise).
- [command-calls](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/command-calls.md) : appeler les commandes exportées par d’autres extensions.
- [config](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/config.md) : charger et enregistrer des réglages YAML propres à l’extension (aucune capacité requise).
- [errors](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/errors.md) : dire à Noura pourquoi un appel a échoué (aucune capacité requise).
- [events](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/events.md) : émettre des événements déclarés pour déclencher des Orbs.
- [global-shortcuts](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/global-shortcuts.md) : enregistrer des raccourcis clavier système.
- [graph](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/graph.md) : remplir une page de points et des liens qui les relient.
- [links](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/links.md) : lister les fichiers de l’espace et les liens entre eux.
- [locale](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/locale.md) : la langue qu’affiche Noura (aucune capacité requise).
- [menu-bar](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/menu-bar.md) : ajouter des éléments à la barre des menus ou zone de notification.
- [navigation](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/navigation.md) : ouvrir pages, objets et réglages après une action utilisateur (`trashObject` exige aussi `object-types`).
- [network](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/network.md) : requêtes HTTPS vers les hôtes approuvés (aucune adresse locale ou privée, jusqu’à 3 redirections vers des hôtes approuvés).
- [notifications](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/notifications.md) : afficher des notifications OS avec actions.
- [objects](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/objects.md) : créer, lire, mettre à jour, déplacer et supprimer les objets des types enregistrés.
- [paste](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/paste.md) : coller du texte dans l’application active ou copier dans le presse-papiers.
- [recording-signals](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/recording-signals.md) : afficher l’indicateur d’enregistrement et jouer ses sons.
- [speech](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/speech.md) : enregistrer de l’audio et exécuter des modèles vocaux locaux.
- [workspace](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/workspace.md) : lire fichiers, dossiers et objets de l’espace de travail.

### Exports d’extension

Les extensions exportent ces objets pour permettre à Noura d’afficher leur interface ou d’appeler leurs fonctions de rappel :

- [calendar-changes](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/calendar-changes.md) : entrées d’une grille de calendrier que vous déplacez ou redimensionnez (exige `views`).
- [commands](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/commands.md) : commandes de palette et actions inter-extensions.
- [config-events](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/config-events.md) : notifications de changements externes aux paramètres (aucune capacité requise).
- [inbox](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/inbox.md) : sections déclarées par les extensions munies de la capacité `inbox-sections`.
- [kernel-events](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/kernel-events.md) : raccourcis, clics de barre des menus, actions de notification et événements microphone.
- [object-types](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/object-types.md) : schémas d’objets et panneaux de propriétés.
- [settings](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/settings.md) : page de l’extension sous **Réglages > Extensions**.
- [tools](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/tools.md) : outils IA et MCP validés par schéma JSON.
- [view](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/view.md) : pages du rail et sections de barre latérale.

### Types partagés

Importez les structures de données depuis ces interfaces sans déclarer de capacité :

- [types](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/types.md) : valeurs structurées `error` renvoyées par les appels refusés ou échoués.
- [ui](https://github.com/lobbystack/noura/blob/main/docs/plugins/interfaces/ui.md) : arbres de nœuds d’interface et événements d’interaction.

Consultez la spécification WIT complète générée dans [docs/plugins/reference/noura-plugin-0.1.1.md](https://github.com/lobbystack/noura/blob/main/docs/plugins/reference/noura-plugin-0.1.1.md).

## Effets d’outils, libellés et idempotence

Chaque outil déclare un champ `effect` qui détermine quand une exécution d’IA demande confirmation en mode Auto ou Demander d’abord. Un Orb en mode Accès complet contourne les confirmations pour tous les effets sauf `spend`.

| Effet | Classe d’approbation | Auto | Demander d’abord |
| --- | --- | --- | --- |
| `read` (approuvé sous `read-only`) | Lecture | Exécuté | Exécuté |
| `change` (ou `read` non approuvé) | Modification réversible | Exécuté | Demande |
| `external` | Lourd de conséquences | Demande | Demande |
| `spend` | Lourd de conséquences | Demande | Demande |
| omis | Lourd de conséquences | Demande | Demande |

Sous la table `[[capabilities]]` de `tools`, vous pouvez aussi déclarer des libellés d’affichage dans `words` avec les lignes `ask`, `doing` et `done` (de 1 à 60 caractères, sur une seule ligne, avec variables `{field}` facultatives tirées des arguments chaîne de premier niveau). Noura refuse tout manifeste contenant des lignes plus longues, des retours à la ligne, des noms d’outils inconnus ou `words` rattaché à une autre capacité.

Pour les actions externes compatibles avec une nouvelle tentative sans effet secondaire, définissez `idempotency: 'key'` sur l’outil. Noura fournit alors une clé BLAKE3 de 64 chiffres hexadécimaux dérivée de l’identifiant d’exécution, de l’étape et de l’appel afin qu’un appel repris ne s’exécute qu’une fois. Sans `idempotency: 'key'`, une exécution interrompue après le lancement avertit le modèle que l’appel a peut-être abouti et demande confirmation avant de réessayer.

## Limites du bac à sable et erreurs

Chaque appel d’extension tourne sur son propre fil sous des limites strictes :

- Temps d’exécution : `1s` de travail CPU par appel et `120s` au total en incluant les attentes hôtes ou réseau.
- Mémoire : `256 MiB` au maximum par instance d’extension.
- Arbres d’interface : au plus 10 000 nœuds et 64 niveaux d’imbrication par rendu.
- Isolation : les imports WASI déclenchent une erreur, empêchant tout accès direct au système de fichiers, aux sockets ou à l’horloge hors de `noura:plugin`.
- Chemins protégés : `objects` ne peut pas écrire sous `.noura`, `.git`, `node_modules` ou `target`, ni créer ou modifier des fichiers `orb`, `orb-run`, `chat` ou `chat-message`.
- Récupération sur panne : un appel qui plante ou expire réinitialise l’instance ; trois pannes en une minute arrêtent l’extension jusqu’à ce que l’utilisateur clique sur **Réessayer** dans **Réglages > Extensions**.

## Paramètres d’extension et gestion de versions des interfaces

Enregistrez vos réglages via `config` plutôt que de créer des fichiers parmi les notes. Les réglages d’espace vivent à `.noura/settings/<plugin-id>.yaml` et se synchronisent ; les réglages d’appareil vivent à `plugin-settings/<plugin-id>.yaml` dans les données locales et ne quittent jamais l’appareil. Chaque fichier est limité à `1 MiB`, trie ses clés de façon déterministe et utilise des écritures atomiques vérifiées par révision pour renvoyer `settings-changed` au lieu d’écraser silencieusement une modification concurrente.

La version d’interface apparaît dans chaque nom de module, comme `noura:plugin/workspace@0.1.1`, et correspond à `interface-version` dans `plugin.toml`. Noura 0.8.0 ajoute la version `0.1.1`, Noura 0.8.2 la version `0.1.2`, et les deux exécutent toujours les extensions compilées contre les versions précédentes. Les versions futures garderont aussi les anciennes actives.

Pour comprendre comment Noura gère extensions et autorisations, lisez [Aperçu des extensions](/fr/docs/plugins/overview/). Pour bâtir votre première extension en TypeScript ou en Rust, suivez [Créer une extension](/fr/docs/plugins/build/).
