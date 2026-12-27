---
title: Fichiers et recherche
navLabel: Fichiers et recherche
description: Trouvez vos notes par nom ou texte intégral, filtrez les résultats, gérez fichiers et onglets, ignorez des dossiers et consultez PDF et images.
tab: guide
group: Notes et fichiers
order: 2
contentType: How-to
---

Une seule fenêtre cherche dans les noms de fichiers, le contenu et les commandes. La fenêtre de l’espace de travail propose une arborescence pilotable au clavier, un panneau latéral ancré, des exclusions `.gitignore` et des visionneuses intégrées pour les PDF et les images.

## Rechercher des fichiers, du contenu et des commandes

Appuyez sur <kbd>⌘K</kbd> sur macOS ou <kbd>Ctrl+K</kbd> sur Windows et Linux pour ouvrir la recherche. Pendant la frappe, les résultats se regroupent sous **Fichiers**, **Contenu** et **Commandes**.

- Passez directement aux noms de fichiers avec <kbd>⌘O</kbd> ou <kbd>Ctrl+O</kbd> (puce de filtre **Noms**).
- Passez directement à la recherche plein texte avec <kbd>⇧⌘F</kbd> ou <kbd>Ctrl+Shift+F</kbd> (puce de filtre **Contenu**).
- Cliquez sur la croix d’une puce de filtre, ou appuyez sur <kbd>⌫</kbd> / <kbd>Backspace</kbd> lorsque le champ est vide, pour élargir à nouveau à tout l’espace.
- Sans filtre actif, sélectionnez la ligne **Tout afficher** d’un groupe pour basculer dans ce groupe et afficher toutes les occurrences.

La recherche par nom fait correspondre les lettres de chaque mot saisi dans l’ordre, sans tenir compte de la casse ni des accents. Les noms exacts apparaissent en premier, suivis des préfixes, des autres correspondances dans le nom, puis des chemins (dossiers et extensions compris).

La recherche plein texte traite votre saisie comme du texte brut plutôt qu’une syntaxe de requête. Chaque mot doit correspondre, les mots partiels correspondent au début d’un mot et les accents sont ignorés. Les résultats se chargent par tranches de 50, avec les titres avant les correspondances uniquement dans le corps.

## Filtrer les recherches de contenu

Lorsque la puce de filtre **Contenu** est active, trois filtres s’affichent sous le champ de recherche pour affiner les résultats dans les grands espaces.

- **Type** : choisissez **Toutes** ou tout type d’objet géré présent dans l’index (par exemple `Note`, `Task` ou `Project`).
- **Dossier** : saisissez un chemin relatif (comme `Notes/Idées`) pour cibler les fichiers de ce dossier et de ses sous-dossiers.
- **Étiquette** : saisissez un nom d’étiquette pour cibler les fichiers dont la propriété `tags` du frontmatter la contient, sans tenir compte de la casse ni d’un `#` initial.

## Gérer les fichiers dans la barre latérale

Faites un clic droit sur un fichier ou un dossier (ou appuyez sur <kbd>⇧F10</kbd> / <kbd>Menu</kbd> lorsque l’arborescence a le focus) pour ouvrir son menu.

- **Ouvrir dans un nouvel onglet** ou **Ouvrir dans le panneau latéral** : affichez un document à côté de votre travail en cours.
- **Nouvelle note** et **Nouveau dossier** : créez des éléments directement dans le dossier sélectionné.
- **Renommer** et **Dupliquer** : renommez sur place ou copiez tout fichier téléchargé.
- **Afficher dans le Finder** (macOS), **Afficher dans l’Explorateur** (Windows) ou **Afficher dans les fichiers** (Linux), ainsi que **Copier le chemin**.
- **Mettre à la corbeille** : envoie l’élément vers la corbeille du système (avec confirmation préalable pour les dossiers), ou vers `.noura/trash/` en l’absence de corbeille système.

Glissez fichiers et dossiers pour les déplacer dans l’espace, ou tapez des lettres lorsque l’arborescence a le focus pour sauter au nom correspondant.

> [!IMPORTANT] Les fichiers que Noura n’ouvre pas dans un onglet sont confiés à l’application par défaut du système, sauf les exécutables, scripts, installateurs et raccourcis (comme `.exe`, `.app`, `.sh`, `.bat`, `.dmg`, `.msi`, `.py`, `.js`, `.url` ou les fichiers Unix marqués exécutables). Noura bloque leur lancement afin qu’un espace non fiable ne puisse pas exécuter de code.

## Onglets, pages et panneau latéral

Ouvrez le **panneau latéral** ancré à droite avec <kbd>⌥⌘\\</kbd> ou <kbd>Ctrl+Alt+\\</kbd> pour garder une note de référence, un PDF ou une vue d’extension à côté de votre onglet principal.

- Réorganisez les pages du rail gauche par glisser-déposer ou avec <kbd>⌥↑</kbd>/<kbd>⌥↓</kbd> (<kbd>Alt+Up</kbd>/<kbd>Alt+Down</kbd>) lorsqu’une page du rail a le focus.
- Activez **Fichiers dans les barres d’extensions** dans `Réglages > Général` si vous souhaitez garder l’arborescence visible sous la barre latérale d’une extension.
- Rouvrez un onglet fermé avec <kbd>⇧⌘T</kbd> / <kbd>Ctrl+Shift+T</kbd>, passez d’un onglet à l’autre avec <kbd>⌘1</kbd> à <kbd>⌘8</kbd> ou <kbd>Ctrl+1</kbd> à <kbd>Ctrl+8</kbd> (<kbd>9</kbd> pour le dernier onglet) et naviguez dans l’historique des onglets avec <kbd>⌘[</kbd>/<kbd>⌘]</kbd> ou <kbd>Alt+Left</kbd>/<kbd>Alt+Right</kbd>.

## Ignorer des fichiers et des dossiers

Noura exclut toujours `.noura/`, `.git/`, les autres entrées commençant par un point, ainsi que les dossiers `node_modules/` et `target/` à la racine. Les fichiers fictifs du nuage comme `.Note.md.icloud` restent visibles comme fichiers non téléchargés.

Pour exclure d’autres dossiers ou motifs :

1. Ouvrez `Réglages > Espace de travail`.
2. Sous **Fichiers ignorés**, saisissez un motif `.gitignore` comme `drafts/` et cliquez sur **Ajouter** (ou appuyez sur <kbd>↩</kbd> / <kbd>Enter</kbd>).
3. Cliquez sur le bouton de fermeture à côté d’un motif pour cesser de l’ignorer.

Les motifs sont enregistrés sous `ignore` dans `.noura/workspace.yaml`, et Noura réindexe aussitôt votre espace dès que la liste change.

## Consulter des PDF

Ouvrez n’importe quel `.pdf` jusqu’à `512 MB` directement dans un onglet. Les pages s’affichent en tuiles hors du fil d’interface afin que le défilement et le zoom restent fluides même sur de longs documents.

- **Panneaux** : activez **Vignettes** pour les vignettes ou **Sommaire** lorsque le PDF contient une table des matières.
- **Navigation et zoom** : parcourez les pages, appuyez sur <kbd>⌥⌘G</kbd> / <kbd>Ctrl+Alt+G</kbd> pour sauter à une page, pincez ou maintenez Commande/Ctrl en défilant pour zoomer au pointeur, ou utilisez les boutons de zoom entre `25%` et `400%` ainsi que **Ajuster à la largeur**.
- **Recherche et copie** : appuyez sur <kbd>⌘F</kbd> / <kbd>Ctrl+F</kbd> pour chercher dans le PDF (<kbd>↩</kbd> / <kbd>Enter</kbd> et <kbd>⇧↩</kbd> / <kbd>Shift+Enter</kbd> parcourent les résultats), sélectionnez du texte à la souris, appuyez sur <kbd>⌘C</kbd> / <kbd>Ctrl+C</kbd> ou clic droit **Copier**, et cliquez sur les liens des pages.
- **PDF verrouillés** : saisissez le mot de passe (jusqu’à 127 caractères) dans la fenêtre demandée. Noura efface sa copie du mot de passe après usage et ne l’enregistre ni ne le journalise jamais.

## Consulter des images

Ouvrez les fichiers `.png`, `.jpg`, `.jpeg`, `.gif`, `.webp`, `.svg`, `.bmp` et `.avif` jusqu’à `20 MB` dans un onglet.

- Les images s’ouvrent ajustées à l’onglet sans dépasser leur taille d’origine. Zoomez de `5%` à `1600%` avec <kbd>⌘+</kbd>/<kbd>⌘-</kbd>/<kbd>⌘0</kbd> (ou les équivalents `Ctrl`), le pincement ou Commande/Ctrl + molette. Le zoom d’interface ne change pas la taille à l’écran d’une image.
- Appuyez sur <kbd>⌘C</kbd> / <kbd>Ctrl+C</kbd> lorsque l’image a le focus, ou clic droit **Copier l’image**, pour copier les pixels décodés. Le menu contextuel offre aussi **Copier le chemin** et la commande d’affichage du dossier dans votre système.

Si Noura repère des problèmes comme des identifiants en double ou des fichiers illisibles, il les liste sur la page d’accueil **Fichiers** sous **À vérifier**. Consultez [Dépannage](/fr/docs/reference/troubleshooting/) si un fichier refuse de s’ouvrir ou de s’indexer.
