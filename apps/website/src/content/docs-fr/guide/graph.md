---
title: Graphe
navLabel: Graphe
description: Voyez chaque fichier comme un point et chaque lien comme une ligne, trouvez une note sur la carte et choisissez les types de fichiers affichés.
tab: guide
group: Notes et fichiers
order: 3.5
contentType: How-to
---

L’extension **Graphe** ajoute une page qui montre votre espace de travail comme une carte. Chaque fichier est un point, et chaque lien entre deux fichiers est une ligne. Plus un fichier a de liens, plus son point est gros.

## Activer Graphe dans un espace de travail

Graphe est actif dans les nouveaux espaces. Pour l’ajouter à un espace que vous utilisez déjà :

1. Ouvrez **Settings > Plugins**.
2. Activez **Graphe**.
3. Fermez les réglages et choisissez **Graphe** dans la barre de navigation à gauche.

## Ce que montrent les points et les lignes

Chaque fichier Markdown a un point, tout comme les autres fichiers liés depuis une note, par exemple une image. Un lien `[[…]]` trace une ligne, et une propriété qui désigne un autre objet aussi, comme le projet d’une tâche. Les tâches, projets, événements et réunions ont les couleurs que Calendrier leur donne.

Un anneau représente un lien vers une note que personne n’a encore créée. Cliquez dessus, et Noura propose de la créer.

Les clavardages, les Orbs et les fichiers ignorés n’apparaissent pas dans le graphe.

## Se déplacer sur la carte

- **Zoomer** : tournez la molette de la souris ou pincez le pavé tactile.
- **Se déplacer** : faites glisser le fond ou défilez à deux doigts.
- **Voir les liens d’un fichier** : pointez son point. Le reste de la carte s’estompe.
- **Ouvrir un fichier** : cliquez sur son point. Maintenez <kbd>⌘</kbd> sur macOS ou <kbd>Ctrl</kbd> sur Windows et Linux pour l’ouvrir dans son propre onglet.
- **Tirer un point** : faites-le glisser, et les points voisins suivent. Il reprend sa place à la prochaine ouverture de la page.
- **Tout voir** : double-cliquez sur le fond.

## Trouver un fichier et choisir ce qui s’affiche

Écrivez dans **Rechercher** pour éclairer les fichiers dont le nom correspond. Appuyez sur <kbd>Entrée</kbd> pour aller au résultat qui a le plus de liens.

La légende, en bas, nomme chaque type de fichier. Cliquez sur un type pour le masquer, et cliquez de nouveau pour le ramener. **Sans lien** masque les fichiers que rien ne relie. Vos choix sont enregistrés dans l’espace de travail.

## Utiliser le clavier

Appuyez sur <kbd>Tab</kbd> jusqu’à ce que la carte soit sélectionnée, puis :

| Touche | Action |
| --- | --- |
| Flèches | Aller au fichier lié de ce côté, ou au plus proche |
| <kbd>Entrée</kbd> | Ouvrir le fichier |
| <kbd>+</kbd> et <kbd>-</kbd> | Zoomer et dézoomer |
| <kbd>0</kbd> | Tout afficher |
| <kbd>Échap</kbd> | Quitter le fichier |

Un lecteur d’écran reçoit la même carte sous forme de liste de fichiers, chacun avec ceux auxquels il est lié.
