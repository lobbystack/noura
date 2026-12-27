---
title: Fonctionnement des espaces de travail Noura
navLabel: Fonctionnement des espaces
description: Comment Noura stocke les données dans des dossiers ordinaires, sépare les index locaux des fichiers, conserve les identifiants lors des déplacements et gère les modifications externes.
tab: getting-started
group: Premiers pas
order: 4
contentType: Conceptual
---

Un espace de travail Noura est un dossier ordinaire sur votre ordinateur muni d’un manifeste à `.noura/workspace.yaml`. Les fichiers sur le disque font toujours foi. Chaque index de base de données et chaque cache restent hors de l’espace de travail, ce qui permet à Noura de les reconstruire à tout moment.

## Les fichiers priment

Un enregistrement ne réussit qu’une fois les octets mis à jour écrits sur le disque, jamais lorsqu’un cache ou une ligne de base de données se met à jour d’abord. Chaque note, tâche, projet, événement, transcription et clavardage repose dans un fichier normal que vous pouvez lire, sauvegarder, versionner dans Git ou modifier dans une autre application.

Le manifeste ne stocke aucun nom d’affichage. Noura utilise le nom du dossier : renommer le dossier renomme l’espace. Si vous supprimez l’index de recherche SQLite local, Noura reconstruit exactement le même état à partir de vos fichiers à l’ouverture suivante.

## Ce que contient `.noura/`

Les métadonnées de l’espace de travail sont rangées sous `.noura/` afin de garder la racine propre pour vos propres fichiers. La plupart des entrées restent locales à votre appareil ; quelques dossiers se synchronisent entre appareils.

| Chemin | Rôle | Synchronisé |
| --- | --- | --- |
| `.noura/workspace.yaml` | Manifeste de l’espace (`id`, `format_version`, `created`, `updated`, `enabled_plugins`, `ignore`) | Local |
| `.noura/settings/` | Paramètres d’extensions liés à l’espace, comme `calendar.yaml` et `transcription.yaml`, plus `noura.yaml` | Oui |
| `.noura/grants/` et `.noura/approvals/` | Autorisations signées des Orbs et approbations d’appel unique | Oui |
| `.noura/history/<object-id>/` | Instantanés conservés lors du rapprochement de modifications externes sur des objets gérés | Non |
| `.noura/history/raw-<digest>/` | Instantanés conservés lors de la résolution de conflits de notes ou de remplacements externes | Non |
| `.noura/trash/<timestamp>/` | Corbeille de secours lorsque la corbeille du système n’est pas disponible | Non |
| `.noura/chat-mutations/` | Fichiers d’intention temporaires pour récupérer une écriture de clavardage interrompue par un plantage | Non |
| `.noura/undo/<run-id>/` | Sauvegardes permettant d’annuler les exécutions d’IA (supprimées après 30 jours, ou les plus anciennes au-delà de `500 MB`) | Non |
| `.noura/sync/` | Journaux de synchronisation par appareil | Non |
| `.noura/browser-storage/` | Journaux de stockage utilisés uniquement dans les compilations navigateur | Non |

## Ce qui reste hors de l’espace de travail

L’état propre à l’appareil et les secrets restent hors de votre dossier d’espace de travail et vont dans les répertoires standards du système d’exploitation.

Dans le dossier de données locales de la plateforme pour `org.noura.Noura`, Noura conserve `workspaces/<workspace-id>/index.sqlite`, `preferences.json` (apparence, taille du texte, largeur de ligne, zoom, vérification orthographique et état de la barre latérale), `recent-workspaces.json`, ainsi que les réglages d’extensions propres à l’appareil sous `plugin-settings/<plugin-id>.yaml` (par exemple ceux de la dictée).

Les clés API des fournisseurs et autres secrets vivent dans le trousseau ou le gestionnaire d’identifiants de votre système d’exploitation. Noura ne transmet jamais d’identifiants bruts aux extensions et ne les écrit ni dans les fichiers de l’espace, ni dans SQLite, ni dans les journaux.

## Des identifiants stables survivent aux déplacements et renommages

Le chemin d’un fichier indique uniquement où il se trouve à l’instant présent. Les fichiers Markdown gérés incluent `id` et `type` dans leur frontmatter pour que Noura continue de les reconnaître après un déplacement ou un renommage.

```markdown
---
id: task_01k...
type: task
status: todo
priority: medium
due: 2026-09-04
created: 2026-08-27T18:00:00Z
updated: 2026-08-27T18:00:00Z
---

Résumer les changements visibles pour les utilisateurs.
```

- Chaque `id` associe un préfixe de type en minuscules, `_` et un ULID en minuscules.
- Déplacez ou renommez un fichier géré dans Noura, dans votre gestionnaire de fichiers ou avec Git : son `id` reste identique. Noura met à jour les liens wiki (`[[...]]`) qui pointent vers lui et laisse le reste de chaque fichier inchangé octet par octet.
- Les fichiers Markdown ordinaires sans `id` ni `type` restent non gérés jusqu’à ce que vous les adoptiez.
- Les nouveaux objets vont par défaut dans des dossiers au pluriel avec majuscule initiale (`Notes/`, `Tasks/`, `Projects/<title>/<title>.md`, `Meetings/<title>/`, `Calendars/`, `Events/` et `Chats/`). Si un dossier en minuscules comme `notes/` existe déjà, Noura l’utilise au lieu d’en créer un double.
- Les rétroliens et mentions non liées proviennent de l’index de recherche, jamais de champs cachés dans vos notes.

> [!TIP] Désactiver une extension comme Tâches ou Calendrier laisse ses fichiers Markdown gérés entièrement valides avec toutes leurs propriétés intactes.

## Fichiers ignorés et dossiers cachés

Noura exclut par défaut les dossiers internes et de compilation de l’arborescence et de l’index de recherche. Vous pouvez exclure d’autres dossiers avec la syntaxe `.gitignore`.

- Noura ignore `.noura/`, `.git/`, tout autre fichier ou dossier commençant par un point, ainsi que les dossiers `node_modules/` et `target/` à la racine.
- Les fichiers fictifs du nuage comme `.Note.md.icloud` restent visibles en tant que fichiers non téléchargés au lieu d’être masqués comme fichiers cachés.
- La synchronisation chiffrée fait exception pour `.noura/settings/`, `.noura/grants/`, `.noura/approvals/`, `.agents/skills/` et les marqueurs `.noura-domain`. Les analyseurs excluent tout de même ces chemins des objets de l’espace.
- Ajoutez des motifs `.gitignore` supplémentaires dans `Réglages > Espace de travail` sous **Fichiers ignorés** (par exemple `drafts/`). Noura les enregistre sous `ignore` dans `.noura/workspace.yaml`.

## Modifications externes et gestion des conflits

Vous pouvez modifier vos fichiers dans une autre application pendant que Noura est ouvert. Noura surveille le dossier et vérifie les révisions de contenu (empreintes BLAKE3 des octets du fichier) afin de ne jamais écraser une modification en silence.

Lorsqu’une autre application modifie une section différente d’une note ouverte, l’enregistrement automatique fusionne le changement et préserve les fins de ligne intactes, un éventuel indicateur d’ordre des octets (BOM) et la présence ou non d’un saut de ligne final.

Lorsqu’une autre application modifie les mêmes lignes que vous, l’enregistrement automatique se met en pause et ouvre **Choisir une version**. Comparez **Ma version** et **Version du fichier**, puis choisissez **Continuer l’édition**, **Utiliser celle du fichier** ou **Utiliser la mienne**. Avant tout remplacement, Noura garde une sauvegarde de la version remplacée sous `.noura/history/`.

Si le frontmatter contient du YAML invalide ou des valeurs `id` et `type` incohérentes, Noura laisse le fichier intact sur le disque. Il reste consultable en recherche brute et s’ouvre en mode source avec un avis pour que vous puissiez le corriger.

Si deux fichiers partagent le même `id`, Noura laisse les deux intacts et bloque les actions par identifiant avec `identity_conflict` jusqu’à ce que vous régliez le doublon.

## Étapes suivantes

- [Fichiers et recherche](/fr/docs/guide/files-and-search/) : gérez vos fichiers, les motifs à ignorer et les filtres de recherche.
- [Synchronisation chiffrée](/fr/docs/guide/encrypted-sync/) : partagez vos espaces entre appareils et collaborateurs.
- [Format de l’espace de travail](/fr/docs/reference/workspace-format/) : la spécification complète du format.
