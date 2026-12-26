---
title: Tâches
navLabel: Tâches
description: Activez l’extension Tâches, créez et filtrez des tâches, modifiez les détails et sous-tâches dans le panneau droit et consultez le format Markdown.
tab: guide
group: Tâches et planification
order: 4
contentType: How-to
---

L’extension **Tâches** est fournie avec Noura sous forme d’extension WebAssembly intégrée et enregistre chaque tâche dans un fichier Markdown de votre espace de travail. Chaque tâche porte un `id` stable dans son frontmatter YAML afin qu’un déplacement ou un renommage ne brise aucun lien vers un projet ou une note source.

## Activer Tâches pour un espace de travail

Les nouveaux espaces activent Tâches par défaut dans `enabled_plugins` de `.noura/workspace.yaml`. Vous pouvez l’activer ou la désactiver par dossier pour garder épuré un dossier de référence personnel tout en suivant des tâches dans un dossier de travail.

1. Ouvrez **Réglages > Extensions**.
2. Activez **Tâches** pour l’espace courant.
3. Fermez les paramètres pour ouvrir la page **Tâches** depuis le rail de navigation gauche.

Désactiver Tâches masque sa page et arrête ses outils tout en laissant chaque fichier `.md` de tâche intact sur le disque.

## Créer une tâche

Cliquez sur **Nouvelle tâche** dans l’en-tête de la page Tâches, ou appuyez sur <kbd>⌘K</kbd> sur macOS (<kbd>Ctrl+K</kbd> sur Windows et Linux) et lancez **Nouvelle tâche**. Dans le champ **Nom de la nouvelle tâche**, saisissez un nom et appuyez sur <kbd>↩</kbd> / <kbd>Enter</kbd>. Noura enregistre la tâche en Markdown sous `Tasks/` (ou dans un dossier `tasks/` en minuscules s’il existe déjà).

Lorsque le clavardage IA ou le serveur MCP est actif, les assistants peuvent appeler les outils `list`, `create`, `update` et `complete` de l’extension Tâches, et d’autres extensions peuvent appeler ses commandes `create`, `update`, `complete`, `reopen` et `list`.

## Parcourir les vues et filtrer les tâches

La barre latérale de Tâches liste quatre vues intégrées ainsi qu’une vue par projet et par dossier, chacune affichant le nombre de tâches ouvertes.

- **Aujourd’hui** : tâches dues aujourd’hui ou en retard.
- **7 prochains jours** : tâches en retard et tâches dues au cours des sept prochains jours.
- **Toutes** : toutes les tâches ouvertes de l’espace de travail.
- **Terminées** : tâches terminées et annulées.
- **Projets et dossiers** : entrées dédiées pour chaque projet et chaque dossier contenant des fichiers de tâche.

Dans chaque vue, les tâches se regroupent sous **En retard**, **Aujourd’hui**, **À venir**, **Sans date** et **Terminées**. Chaque ligne propose un menu pour ouvrir, renommer, cocher ou envoyer le fichier à la corbeille.

Cliquez sur **Filtres** dans l’en-tête pour affiner la vue courante. Vous pouvez combiner les filtres par statut, projet (tous, aucun ou un projet précis), personne assignée (toutes, aucune ou un nom sans tenir compte de la casse), dossier et échéance (**Échéance au plus tard le**). Les filtres actifs restent visibles au-dessus de la liste jusqu’à leur suppression.

## Modifier les détails et sous-tâches

Sélectionnez une ligne pour ouvrir ses détails dans le panneau de droite. Chaque modification s’écrit directement dans le fichier Markdown de la tâche après vérification de sa révision. Si une autre application a modifié le fichier entre-temps, Noura vous demande d’actualiser au lieu d’écraser la version plus récente.

- **Rangée supérieure** : modifiez **Échéance**, **Statut** et **Priorité** côte à côte, ou ouvrez **Plus** pour **Ouvrir dans l’éditeur** et **Mettre à la corbeille**.
- **Titre et description** : modifiez le titre (le nom du fichier sans `.md`) et les notes du corps sur place.
- **Sous-tâches** : cochez, renommez, supprimez ou cliquez sur **Ajouter une sous-tâche** pour gérer la liste. Les sous-tâches forment le dernier bloc de lignes `- [ ]` et `- [x]` à la fin du corps Markdown, ce qui garde le fichier lisible dans n’importe quel éditeur.
- **Projet et assignation** : liez la tâche à un projet ou assignez-la à quelqu’un.

## Format de fichier Markdown d’une tâche

Les fichiers de tâche incluent `id`, `type: task`, les horodatages et ces propriétés de frontmatter :

```markdown
---
id: task_01k00000000000000000000000
type: task
status: todo
priority: medium
project: '[[Release 0.3]]'
due: 2026-09-04
created: 2026-08-27T18:00:00Z
updated: 2026-08-27T18:00:00Z
---

Résumer les changements visibles pour les utilisateurs.

- [ ] Relire les notes de version
- [x] Vérifier les liens d’installation
```

| Propriété | Valeurs autorisées | Valeur par défaut |
| --- | --- | --- |
| `status` | `todo`, `in-progress`, `done`, `cancelled` | `todo` |
| `priority` | `low`, `medium`, `high`, `urgent` | `medium` |
| `assignee` | Texte ou vide | Vide |
| `project` | Lien de référence vers un projet (par exemple `[[Jardin]]`) | Vide |
| `source` | Lien de référence vers une note, une réunion ou un fichier | Vide |
| `due` | Date (`YYYY-MM-DD`) ou horodatage RFC 3339 avec décalage horaire | Vide |
| `kanban_order` | Clé de tri utilisée par les colonnes de tableau de projet | Gérée par le tableau |

## Étapes suivantes

Regroupez vos tâches en tableaux et dossiers de projet, ou placez vos échéances à côté d’événements dans un calendrier.

- Organisez les tâches et fichiers connexes dans [Projets](/fr/docs/guide/projects/).
- Affichez les tâches datées avec vos événements dans [Calendrier](/fr/docs/guide/calendar/).
- Consultez les règles du schéma dans [Format de l’espace de travail](/fr/docs/reference/workspace-format/).
