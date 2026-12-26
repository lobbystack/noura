---
title: Écrire des notes et du Markdown
navLabel: Notes et Markdown
description: Utilisez l’éditeur Markdown en direct, la barre de mise en forme, les liens, intégrations, encadrés, tableaux, rechercher et remplacer et la gestion des conflits.
tab: guide
group: Notes et fichiers
order: 1
contentType: How-to
---

Noura ouvre les fichiers Markdown dans un éditeur avec aperçu en direct qui masque les marqueurs de mise en forme jusqu’à ce que votre curseur, votre sélection ou une occurrence de recherche active les touche. Les fichiers restent du Markdown standard sur le disque, et ouvrir puis fermer une note sans la modifier laisse le fichier identique octet par octet.

## Mettre en forme avec la barre d’outils ou les raccourcis

La barre de mise en forme s’affiche au-dessus de chaque note Markdown modifiable, et une barre plus compacte flotte au-dessus du texte sélectionné. Chaque bouton correspond à un raccourci répertorié dans [Raccourcis clavier](/fr/docs/guide/keyboard-shortcuts/).

Utilisez la barre pour changer de style de paragraphe (**Texte**, **Titre 1**, **Titre 2**, **Titre 3**) et activer **Gras** (`**texte**`), **Italique** (`*texte*`), **Souligné** (`<u>texte</u>`) ou **Barré** (`~~texte~~`). Vous pouvez aussi insérer **Lien**, **Citation**, **Code en ligne**, **Liste à puces**, **Liste numérotée** ou **Liste de contrôle**, et utiliser **Annuler**, **Rétablir** ou **Rechercher** en bout de barre.

## Syntaxe Markdown prise en charge

En plus des paragraphes, titres (ATX `#` et setext `===` ou `---`), emphases, listes, citations et blocs de code clôturés, l’éditeur affiche directement les éléments suivants.

| Élément | Exemple | Comportement |
| --- | --- | --- |
| Listes de tâches | `- [ ] Brouillon` / `- [x] Publier` | Cochez d’un clic ou avec <kbd>⌘↩</kbd> / <kbd>Ctrl+Enter</kbd>. Imbriquez avec <kbd>⇥</kbd> / <kbd>Tab</kbd>. |
| Surlignage | `==important==` | Affiché en surbrillance. |
| Commentaire en ligne | `%%note brouillon%%` | Masqué tant que le curseur est ailleurs. |
| Encadré | `> [!tip] Titre` | Affiché avec l’étiquette de son type et sa couleur. Ajoutez `+` ou `-` après le crochet fermant pour un marqueur de pliage. |
| Tableau | Tableau GitHub Flavored Markdown | Affiché en grille tant que le curseur est à l’extérieur du tableau. |
| Formule mathématique | `$x + 1$` ou `$$…$$` | Affichée en source mise en forme. |
| Étiquette | `#planification` | Mise en forme dans le texte de la note. |
| Identifiant de bloc | `Arroser à l’aube. ^tip` | Affiché avec style en fin de ligne ou sur la ligne suivant un bloc. |
| Frontmatter (fichiers non gérés) | Bloc YAML en tête de fichier | Affiché en texte brut sur les fichiers Markdown sans `id`. |

Les couleurs d’encadrés intégrées couvrent `note`, `tip`, `success`, `question`, `warning`, `danger`, `example` et `quote`. Les alias pointent vers ces familles : `hint`, `important`, `check`, `done`, `help`, `faq`, `caution`, `attention`, `failure`, `fail`, `missing`, `error`, `bug` et `cite`. Tout nom de type personnalisé s’affiche tout de même avec son étiquette munie d’une majuscule initiale.

## Ajouter des liens et des intégrations

Tapez `[[` dans une note Markdown pour ouvrir les suggestions de liens sous le curseur. Déplacez-vous avec les flèches, appuyez sur <kbd>↩</kbd> / <kbd>Enter</kbd> ou <kbd>⇥</kbd> / <kbd>Tab</kbd> pour insérer, et sur <kbd>⎋</kbd> / <kbd>Escape</kbd> pour fermer la liste.

- **Notes et chemins** : liez par titre (`[[Jardin]]`) ou par chemin relatif sans `.md` lorsque deux fichiers portent le même nom (`[[Projects/Jardin/Jardin]]`).
- **Titres et blocs** : ajoutez `#` après la cible (`[[Jardin#Massifs]]`, `[[Jardin#Printemps#Tâches]]` ou `[[Jardin#^tip]]`). Tapez `#` dans `[[…]]` pour obtenir des suggestions de titres. Laissez le nom vide (`[[#Massifs]]`) pour sauter à une section de la note courante.
- **Libellés** : ajoutez `|` suivi du texte affiché (`[[Jardin|les massifs]]`). Dans une cellule de tableau, échappez la barre (`[[Jardin\|les massifs]]`) pour ne pas couper la cellule.
- **Suivre un lien** : cliquez sur un lien ou appuyez sur <kbd>⌥↩</kbd> / <kbd>Alt+Enter</kbd> au curseur. <kbd>⌘</kbd>+clic, <kbd>Ctrl</kbd>+clic ou clic du milieu ouvre la cible dans un nouvel onglet. Les liens vers une note Markdown inexistante proposent de créer le fichier, et les liens `http`, `https` et `www.` s’ouvrent dans votre navigateur.
- **Intégrations de notes** : placez `![[Jardin]]` ou `![[Jardin#Massifs]]` seul sur une ligne pour afficher un bloc d’aperçu avec le titre et le texte de la note.
- **Intégrations d’images** : utilisez `![[schema.png|300]]` ou `![Schéma|300x200](schema.png)` pour fixer la largeur ou la largeur et la hauteur en points logiques. Noura affiche les images `png`, `jpg`, `jpeg`, `gif`, `webp`, `svg`, `bmp` et `avif` de l’espace jusqu’à `20 MB`. Les SVG compressés en gzip et les références à des fichiers externes dans un SVG ne s’affichent pas ; les URL de données intégrées fonctionnent. Les images distantes attendent que vous cliquiez sur **Charger l’image**.
- **Intégrations de PDF** : utilisez `![[Rapport.pdf#page=2]]` pour afficher une page précise en ligne avec un bouton **Ouvrir dans un onglet**. Les PDF verrouillés demandent d’être ouverts dans un onglet pour saisir le mot de passe.

## Renommer une note et modifier des fichiers source

Le titre d’une note est toujours son nom de fichier sans `.md`. Un titre de niveau 1 identique à ce nom masque le champ de titre distinct afin d’éviter la répétition. Appuyez sur <kbd>F2</kbd> dans la note pour afficher et activer le champ de nom.

- **Notes gérées** (frontmatter `id` et `type` valide) : seul le corps de la note s’affiche. Si une extension propose une action unique comme **Ouvrir le projet** ou **Ouvrir la tâche**, elle apparaît dans l’en-tête. Une extension qui a plus à montrer, comme Transcription, place ses commandes en haut de la note.
- **Fichiers Markdown non gérés** (sans `id`) : tout le fichier s’affiche, y compris son bloc de frontmatter.
- **Frontmatter invalide** : si les propriétés en tête d’un fichier Markdown sont illisibles, Noura ouvre le fichier complet en mode source et affiche un bandeau **Propriétés illisibles** pour que vous puissiez le corriger.
- **Fichiers texte brut et code** : Noura ouvre `.txt`, `.json`, `.jsonc`, `.ts`, `.tsx`, `.js`, `.jsx`, `.mjs`, `.cjs`, `.svelte`, `.rs`, `.toml`, `.yaml`, `.yml`, `.css`, `.scss`, `.html`, `.htm`, `.xml`, `.csv`, `.sql`, `.py`, `.sh`, `.mdx`, `.c`, `.cpp`, `.h`, `.go`, `.java`, `.rb`, `.php`, `.swift`, `.kt`, `.ini`, `.conf`, `.log`, `.vue`, ainsi que `Makefile`, `Dockerfile`, `LICENSE` et `NOTICE` directement en source sans rendu Markdown.

## Rechercher et remplacer dans une note

Appuyez sur <kbd>⌘F</kbd> ou <kbd>Ctrl+F</kbd> (ou cliquez sur la loupe dans la barre d’outils) pour ouvrir la barre de recherche au-dessus de la note.

1. Tapez votre recherche. Noura surligne chaque occurrence et marque l’occurrence active d’une teinte plus vive.
2. Appuyez sur <kbd>↩</kbd> / <kbd>Enter</kbd> (ou sur le bouton vers le bas) pour l’occurrence suivante, et sur <kbd>⇧↩</kbd> / <kbd>Shift+Enter</kbd> (ou le bouton vers le haut) pour la précédente.
3. Saisissez le texte dans **Remplacer par**, puis cliquez sur **Remplacer** ou **Tout remplacer**.
4. Appuyez sur <kbd>⎋</kbd> / <kbd>Escape</kbd> pour fermer la barre.

## Enregistrement automatique et conflits

L’enregistrement automatique démarre `300 ms` après une pause de frappe, ou toutes les 2 secondes si vous tapez sans arrêt. Appuyez sur <kbd>⌘S</kbd> ou <kbd>Ctrl+S</kbd> pour enregistrer immédiatement. Noura conserve les fins de ligne existantes, un éventuel BOM et le saut de ligne final.

Lorsqu’une autre application modifie le fichier pendant qu’il est ouvert dans Noura :

- **Sections différentes modifiées** : l’enregistrement automatique fusionne le changement externe dans votre note ouverte.
- **Même section modifiée** : l’enregistrement automatique se met en pause et ouvre **Choisir une version**, présentant **Ma version** et **Version du fichier** côte à côte. Choisissez **Continuer l’édition**, **Utiliser celle du fichier** ou **Utiliser la mienne**. Avant de remplacer l’une ou l’autre version, Noura enregistre une sauvegarde dans `.noura/history/`.
- **Fichier déplacé ou supprimé hors de Noura** : l’enregistrement automatique se met en pause et conserve votre texte non enregistré jusqu’à la restauration du fichier ou votre décision.

## Personnaliser les réglages de lecture

Ouvrez `Réglages > Éditeur` sous **Cet ordinateur** pour ajuster l’affichage des notes sur cet appareil. Ces préférences vivent dans votre dossier de données d’application, jamais dans l’espace de travail.

- **Taille du texte** : choisissez **Petite** (15 pt), **Par défaut** (16 pt) ou **Grande** (18 pt).
- **Largeur des lignes** : choisissez **Étroite** (640 pt), **Par défaut** (768 pt) ou **Pleine largeur**.
- **Vérifier l’orthographe** : activez ou désactivez la vérification orthographique du système lorsqu’elle est disponible.
