---
title: Calendrier
navLabel: Calendrier
description: Activez Calendrier, basculez entre les vues Mois, Semaine et Jour, créez des calendriers colorés et des événements, et affichez vos tâches datées.
tab: guide
group: Tâches et planification
order: 6
contentType: How-to
---

L’extension **Calendrier** analyse votre espace de travail hors ligne et affiche chaque objet muni d’une propriété `due`, `date` ou `start` dans les vues **Mois**, **Semaine** et **Jour**. Vos calendriers et événements vivent en fichiers Markdown ordinaires sous `Calendars/` et `Events/`, tandis que les tâches datées et les autres objets d’extensions apparaissent automatiquement dans des calendriers intégrés.

## Activer Calendrier pour un espace de travail

Les nouveaux espaces activent Calendrier par défaut dans `.noura/workspace.yaml`. Pour le gérer par dossier :

1. Ouvrez **Réglages > Extensions**.
2. Activez **Calendrier** pour l’espace courant.
3. Fermez les paramètres pour ouvrir la page **Calendrier** depuis le rail de navigation gauche.

## Basculer entre Mois, Semaine et Jour

Utilisez le sélecteur de vue dans l’en-tête du calendrier pour choisir la période affichée :

- **Mois** : grille de six semaines du dimanche au samedi autour du mois affiché.
- **Semaine** : sept jours du dimanche au samedi.
- **Jour** : une seule journée ciblée.

Utilisez **Mois précédent** et **Mois suivant** (ou leurs équivalents pour la semaine et le jour) pour reculer ou avancer, et cliquez sur **Aujourd’hui** pour revenir aussitôt à la date courante dans le fuseau horaire de votre appareil. Chaque vue affiche jusqu’à 5 000 entrées.

## Créer et gérer des calendriers

Vos calendriers personnalisés sont des fichiers Markdown rangés sous `Calendars/`. La barre latérale du calendrier liste d’abord vos calendriers, puis les calendriers intégrés pour les autres types d’objets datés, comme **Tâches**.

- Chaque entrée reprend la couleur de son calendrier : `red`, `orange`, `yellow`, `green`, `blue`, `purple`, `brown` ou `gray` (`blue` par défaut).
- Décochez n’importe quel calendrier dans la barre latérale pour masquer ses entrées dans les vues Mois, Semaine et Jour. Vos préférences de visibilité s’enregistrent sous `.noura/settings/calendar.yaml` et se synchronisent avec l’espace.

## Créer, consulter et modifier des événements

Les événements sont des fichiers Markdown rangés sous `Events/`, liés à leur calendrier parent par identifiant stable.

- Cliquez sur une entrée de la grille pour ouvrir une fenêtre contextuelle juste à côté.
- Les éléments personnalisés de type **event** se modifient sur place et s’enregistrent directement dans leur fichier Markdown.
- Les autres éléments datés, comme les tâches, affichent leur titre et leur horaire avec un bouton **Ouvrir** menant au fichier ou à la vue d’extension correspondante.

Définissez `start` avec une date (`YYYY-MM-DD`) pour un événement sur la journée entière, ou un horodatage RFC 3339 avec décalage horaire explicite pour un événement à heure fixe. Ajoutez un `end` facultatif au même format pour les événements sur plusieurs jours ou plages horaires.

## Déplacer un événement

- **Faites glisser** un événement vers un autre jour ou, dans les vues Semaine et Jour, vers une autre heure. L’heure change par pas de 15 minutes.
- **Faites glisser son bord inférieur** dans les vues Semaine et Jour pour changer l’heure de fin.
- **Au clavier** : sélectionnez un événement, puis appuyez sur une flèche en maintenant <kbd>⌥</kbd> sous macOS ou <kbd>Ctrl</kbd> sous Windows et Linux. Ajoutez <kbd>⇧</kbd> (<kbd>Shift</kbd>) pour ne déplacer que la fin.

Appuyez sur <kbd>Escape</kbd> pendant le glissement pour l’annuler. Après un déplacement, choisissez **Annuler** dans la notification ou appuyez sur <kbd>⌘Z</kbd> (<kbd>Ctrl+Z</kbd>).

Les tâches et les réunions restent en place, car Calendrier ne peut pas modifier leurs fichiers. Un événement qui a une règle de répétition, comme une propriété `rrule` venue d’une autre application, reste aussi en place. Vous pouvez toujours changer son heure dans sa fenêtre contextuelle.

## Afficher les tâches datées avec vos événements

Calendrier fonctionne entre extensions sans dupliquer de fichiers. Tout objet de l’espace portant `due`, `date` ou `start` apparaît automatiquement sur la grille, y compris les tâches créées avec **Tâches**.

- Les tâches apparaissent sous un calendrier intégré **Tâches** dans la barre latérale pour que vous puissiez les afficher ou les masquer séparément de vos événements.
- Calendrier écrit uniquement dans ses propres fichiers `calendar` et `event`, ainsi que dans `.noura/settings/calendar.yaml`. Modifier ou supprimer une tâche se fait dans le fichier de cette tâche.

## Format de fichier Markdown d’un calendrier et d’un événement

Un fichier de calendrier utilise son nom de fichier comme nom affiché et stocke sa couleur dans le frontmatter :

```markdown
---
id: calendar_01k00000000000000000000000
type: calendar
color: blue
created: 2026-08-27T18:00:00Z
updated: 2026-08-27T18:00:00Z
---
```

Un fichier d’événement pointe vers son calendrier grâce à l’`id` stable de celui-ci :

```markdown
---
id: event_01k00000000000000000000000
type: event
calendar: calendar_01k00000000000000000000000
start: 2026-09-04T14:00:00-04:00
end: 2026-09-04T15:00:00-04:00
created: 2026-08-27T18:00:00Z
updated: 2026-08-27T18:00:00Z
---

Passer en revue les jalons de la version et les bogues ouverts.
```

| Type | Propriété | Valeurs autorisées | Valeur par défaut |
| --- | --- | --- | --- |
| `calendar` | `color` | `red`, `orange`, `yellow`, `green`, `blue`, `purple`, `brown`, `gray` | `blue` |
| `event` | `calendar` | `id` stable d’un fichier `calendar` | Obligatoire |
| `event` | `start` | `YYYY-MM-DD` (journée entière) ou horodatage RFC 3339 avec décalage | Obligatoire |
| `event` | `end` | `YYYY-MM-DD` ou horodatage RFC 3339 avec décalage | Vide |

## Étapes suivantes

Associez Calendrier aux tâches, aux projets et aux paramètres d’extensions.

- Gérez échéances et sous-tâches dans [Tâches](/fr/docs/guide/tasks/).
- Suivez vos jalons dans les dossiers de projet avec [Projets](/fr/docs/guide/projects/).
- Consultez les règles communes de dates et de frontmatter dans [Format de l’espace de travail](/fr/docs/reference/workspace-format/).
