---
title: Projets
navLabel: Projets
description: Créez des projets, utilisez les vues Tableau, Liste et Fichiers, regroupez vos tâches existantes sans les dupliquer et consultez le format Markdown d’un projet.
tab: guide
group: Tâches et planification
order: 5
contentType: How-to
---

L’extension **Projects** regroupe les tâches liées, une note d’aperçu et les fichiers de référence dans un seul dossier de votre espace de travail. Déplacer une carte sur un tableau appelle la commande `update` de l’extension **Tasks** et met directement à jour le fichier Markdown de la tâche sur le disque.

## Activer Projets pour un espace de travail

Choisissez Projets à la création d’un espace, ou ajoutez l’extension plus tard :

1. Ouvrez **Settings > Plugins**.
2. Cliquez sur **Add** à côté de **Projects**. Si l’extension est déjà sur cet ordinateur, activez son interrupteur.
3. Fermez les paramètres pour ouvrir la page **Projects** depuis le rail de navigation gauche.

Projets fonctionne seul si vous n’avez besoin que de dossiers et d’un suivi de statut. Activez **Tasks** en parallèle pour afficher et déplacer les tâches du projet dans les vues **Board** et **List**. Si Tasks est désactivée, ces sections vous proposent de l’activer dans les paramètres.

## Créer un projet

Cliquez sur **New project** dans l’en-tête de la page Projects, ou appuyez sur <kbd>⌘K</kbd> sur macOS (<kbd>Ctrl+K</kbd> sur Windows et Linux) et lancez **New project**. Saisissez un nom et confirmez pour créer le dossier du projet et sa note d’aperçu sous `Projects/<nom>/<nom>.md` par défaut (ou dans un dossier `projects/` en minuscules existant).

Choisissez le statut du projet dans le sélecteur en haut de la page :

- **Planned** (par défaut pour les nouveaux projets)
- **Active**
- **On hold**
- **Completed**
- **Cancelled**

Chaque statut porte une couleur de badge fixe dans la barre latérale : `Active` est bleu, `On hold` orange, `Completed` vert, `Cancelled` rouge et `Planned` gris.

## Passer de Board à List et Files

Sélectionnez un projet dans la barre latérale pour ouvrir son espace pleine page, puis basculez entre les trois vues en haut de la page.

| Vue | Ce qu’elle affiche |
| --- | --- |
| **Board** | Tâches du projet disposées en colonnes de statut (`To do`, `In progress`, `Done`, `Cancelled`) avec glisser-déposer enregistré dans la propriété `kanban_order` de chaque tâche. |
| **List** | Toutes les tâches liées au projet, avec statut, priorité, assignation et échéance. |
| **Files** | Toutes les notes, PDF, images et pièces jointes présents dans le dossier du projet. |

Pour ajouter une tâche depuis un projet, cliquez sur son bouton de tâche afin d’ouvrir **New task name**. Noura lie automatiquement le nouveau fichier de tâche à ce projet.

Lorsque vous ouvrez le fichier `.md` d’aperçu d’un projet dans l’éditeur Markdown, un petit panneau s’affiche à côté de la note pour consulter ou modifier son statut pendant la rédaction. Supprimer un projet demande d’abord confirmation, et chaque modification vérifie la révision BLAKE3 du fichier afin de ne pas écraser de changement externe.

## Comment Projets se relie aux tâches existantes

Tout fichier de tâche dont la propriété `project` du frontmatter référence un projet (par exemple `[[Jardin]]`) appartient automatiquement à ce projet, même si le fichier vit dans `Tasks/` ou un autre dossier.

- Glisser une carte d’une colonne à l’autre dans **Board** met à jour `status` et `kanban_order` directement dans le fichier `.md` de la tâche.
- Renommer ou déplacer un dossier de projet préserve son `id` stable, et Noura met à jour les liens entrants `[[...]]` pour garder les tâches attachées.
- Comme l’onglet **Files** reflète le vrai dossier sur le disque, toute note de réunion, tout PDF ou toute ressource enregistrée sous `Projects/<nom>/` y apparaît automatiquement.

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

Lorsque le clavardage IA ou le serveur MCP est actif, les assistants peuvent aussi lister, créer et mettre à jour des projets grâce aux outils de l’extension Projects. Désactiver Projects masque sa page tout en laissant intactes les dossiers de projet, notes d’aperçu et tâches liées.

## Étapes suivantes

Reliez vos projets à vos listes de tâches, à votre calendrier et aux réglages d’extensions.

- Gérez détails, filtres et sous-tâches dans [Tâches](/fr/docs/guide/tasks/).
- Placez échéances et jalons sur un horaire dans [Calendrier](/fr/docs/guide/calendar/).
- Consultez les règles générales du format dans [Format de l’espace de travail](/fr/docs/reference/workspace-format/).
