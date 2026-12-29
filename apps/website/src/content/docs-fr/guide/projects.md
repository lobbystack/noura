---
title: Projets
navLabel: Projets
description: Créez des projets, utilisez les vues Tableau, Liste et Fichiers, regroupez vos tâches existantes sans les dupliquer et consultez le format Markdown d’un projet.
tab: guide
group: Tâches et planification
order: 5
contentType: How-to
---

L’extension **Projets** regroupe les tâches liées, une note d’aperçu et les fichiers de référence dans un seul dossier de votre espace de travail. Déplacer une carte sur un tableau appelle la commande `update` de l’extension **Tâches** et met directement à jour le fichier Markdown de la tâche sur le disque.

## Activer Projets pour un espace de travail

Choisissez Projets à la création d’un espace, ou ajoutez l’extension plus tard :

1. Ouvrez **Réglages > Extensions**.
2. Cliquez sur **Ajouter** à côté de **Projets**. Si l’extension est déjà sur cet ordinateur, activez son interrupteur.
3. Fermez les paramètres pour ouvrir la page **Projets** depuis le rail de navigation gauche.

Projets fonctionne seul si vous n’avez besoin que de dossiers et d’un suivi de statut. Activez **Tâches** en parallèle pour afficher et déplacer les tâches du projet dans les vues **Tableau** et **Liste**. Si Tâches est désactivée, ces sections vous proposent de l’activer dans les paramètres.

## Créer un projet

Cliquez sur **Nouveau projet** sous les projets dans la barre latérale, ou sur la page Projets quand vous n’en avez aucun. Vous pouvez aussi appuyer sur <kbd>⌘K</kbd> sur macOS (<kbd>Ctrl+K</kbd> sur Windows et Linux) et lancer **Nouveau projet**. Saisissez un nom et confirmez pour créer le dossier du projet et sa note d’aperçu sous `Projects/<nom>/<nom>.md` par défaut (ou dans un dossier `projects/` en minuscules existant).

Choisissez le statut du projet dans le sélecteur en haut de la page :

- **Planifié** (par défaut pour les nouveaux projets)
- **Actif**
- **En pause**
- **Terminé**
- **Annulé**

Chaque statut porte une couleur de badge fixe dans la barre latérale : **Actif** est bleu, **En pause** orange, **Terminé** vert, **Annulé** rouge et **Planifié** gris.

## Passer de Tableau à Liste et Fichiers

Sélectionnez un projet dans la barre latérale pour ouvrir son espace pleine page, puis basculez entre les trois vues en haut de la page.

| Vue | Ce qu’elle affiche |
| --- | --- |
| **Tableau** | Tâches du projet disposées en colonnes de statut (**À faire**, **En cours**, **Terminé**, **Annulé**) avec glisser-déposer enregistré dans la propriété `kanban_order` de chaque tâche. |
| **Liste** | Toutes les tâches liées au projet, avec statut, priorité, assignation et échéance. |
| **Fichiers** | Toutes les notes, PDF, images et pièces jointes présents dans le dossier du projet. |

Pour ajouter une tâche depuis un projet, cliquez sur son bouton de tâche afin d’ouvrir **Nom de la nouvelle tâche**. Noura lie automatiquement le nouveau fichier de tâche à ce projet.

Lorsque vous ouvrez le fichier `.md` d’aperçu d’un projet dans l’éditeur Markdown, cliquez sur **Ouvrir le projet** dans l’en-tête pour aller à sa page, où vous pouvez consulter ou modifier son statut. Supprimer un projet demande d’abord confirmation, et chaque modification vérifie la révision BLAKE3 du fichier afin de ne pas écraser de changement externe.

## Comment Projets se relie aux tâches existantes

Tout fichier de tâche dont la propriété `project` du frontmatter référence un projet (par exemple `[[Jardin]]`) appartient automatiquement à ce projet, même si le fichier vit dans `Tasks/` ou un autre dossier.

- Glisser une carte d’une colonne à l’autre dans **Tableau** met à jour `status` et `kanban_order` directement dans le fichier `.md` de la tâche.
- Renommer ou déplacer un dossier de projet préserve son `id` stable, et Noura met à jour les liens entrants `[[...]]` pour garder les tâches attachées.
- Comme l’onglet **Fichiers** reflète le vrai dossier sur le disque, toute note de réunion, tout PDF ou toute ressource enregistrée sous `Projects/<nom>/` y apparaît automatiquement.

## Format de fichier Markdown d’un projet

Le fichier d’aperçu d’un projet utilise `type: project` et une propriété `status` au-dessus de vos notes Markdown.

```markdown
---
id: project_01k00000000000000000000000
type: project
status: active
created: 2026-08-27T18:00:00Z
updated: 2026-08-27T18:00:00Z
---

Objectifs, jalons et liens vers les documents de référence de cette version.
```

| Propriété | Valeurs autorisées | Valeur par défaut |
| --- | --- | --- |
| `status` | `planned`, `active`, `on-hold`, `completed`, `cancelled` | `planned` |

Lorsque le clavardage IA ou le serveur MCP est actif, les assistants peuvent aussi lister, créer et mettre à jour des projets grâce aux outils de l’extension Projets. Désactiver Projets masque sa page tout en laissant intactes les dossiers de projet, notes d’aperçu et tâches liées.

## Étapes suivantes

Reliez vos projets à vos listes de tâches, à votre calendrier et aux réglages d’extensions.

- Gérez détails, filtres et sous-tâches dans [Tâches](/fr/docs/guide/tasks/).
- Placez échéances et jalons sur un horaire dans [Calendrier](/fr/docs/guide/calendar/).
- Consultez les règles générales du format dans [Format de l’espace de travail](/fr/docs/reference/workspace-format/).
