---
title: Dépannage
navLabel: Dépannage
description: Réglez les conflits de synchronisation, reconstruisez les index de recherche, recueillez des journaux caviardés, lancez les vérifications de paquet et corrigez les erreurs d’extensions ou de voix.
tab: reference
group: Référence et aide
order: 3
contentType: Troubleshooting
---

Si Noura rencontre un problème, vos fichiers d’espace de travail restent intacts sur le disque. Voici comment résoudre les conflits de synchronisation, reconstruire un index obsolète, recueillir des journaux caviardés, lancer `--smoke` et corriger les problèmes courants liés aux extensions, à l’IA ou à la voix.

## Résoudre les conflits de synchronisation et avis de récupération

Noura n’écrase jamais silencieusement des modifications divergentes. Ouvrez **Réglages > Synchronisation**. Ce qui attend votre décision est en haut, et Noura pose une seule question à la fois pour chaque fichier :

- **Conflits** : lorsque deux appareils modifient le même fichier non texte ou champ de frontmatter, Noura affiche une ligne par version, avec le texte propre à cette version et un bouton **Garder**. Si le fichier a été supprimé d’un côté, sa ligne a plutôt un bouton **Supprimer**.
- **Versions à vérifier** : si un fichier local diffère de la copie synchronisée lors de la connexion d’un dossier, choisissez **Garder synchronisée**, **Garder locale** ou **Garder les deux**.
- **Notes en attente** : si la modification d’un collaborateur empêche la fusion d’une note texte, ou si un renommage la sort d’un dossier restreint, cliquez sur **Garder la bonne version**.
- **Supprimés sur un autre appareil pendant votre absence** : choisissez **Supprimer** pour accepter la suppression ou **Garder** pour restaurer le fichier.
- **Espace plein / Plan limit** : supprimez des fichiers ou libérez de l’espace quand **Espace plein** s’affiche, ou cliquez sur **Gérer la facturation** dans **Réglages > Compte** après un échec de paiement.
- **Synchronisation arrêtée / Chain mismatch** : si un serveur a été restauré depuis une sauvegarde antérieure, utilisez **Réinitialiser les appareils** dans **Réglages > Compte** ou **Reconfigurer la synchronisation** dans **Réglages > Synchronisation**. Confirmer **Reconfigurer la synchronisation** ferme l’espace sur le serveur pour tous les membres tout en laissant les fichiers sur chaque ordinateur ; vous réinvitez ensuite les membres.

> [!IMPORTANT] Si vous perdez votre trousse de récupération et voyez **Cette trousse ne peut pas récupérer votre compte**, une restauration serveur précède les appareils de cette trousse. Lancez **Réinitialiser les appareils** et faites vérifier votre nouveau code auprès d’un propriétaire ou administrateur dans chaque espace partagé.

## Reconstruire un index de recherche obsolète ou manquant

Comme `index.sqlite` est un cache dérivé, vous pouvez le supprimer en toute sécurité dès que les résultats semblent périmés ou désynchronisés avec le disque.

1. Quittez Noura (et arrêtez tout serveur MCP externe pointant vers cet espace).
2. Localisez le fichier `index.sqlite` de l’espace (ainsi que tout `index.sqlite-wal` ou `index.sqlite-shm` voisin) dans le dossier de données locales de votre appareil :
   - **macOS** : `~/Library/Application Support/org.noura.Noura/`
   - **Windows** : `%LOCALAPPDATA%\noura\Noura\data\`
   - **Linux** : `~/.local/share/noura/`
3. Supprimez `index.sqlite` et ses fichiers `-wal` / `-shm`.
4. Rouvrez Noura et ouvrez l’espace de travail.

Noura reconstruit l’intégralité de l’index depuis vos fichiers Markdown dans `index.sqlite.next`, puis l’échange atomiquement une fois prêt. Vos notes, tâches et paramètres ne changent jamais pendant la reconstruction.

Si un fichier repose dans un dossier infonuagique qui remplace des fichiers locaux par des coquilles en ligne uniquement, Noura garde sa ligne d’index existante et le marque comme non téléchargé au lieu de bloquer sur une lecture réseau. Téléchargez ces fichiers localement afin que Noura puisse les lire et les indexer.

## Recueillir des journaux de diagnostic caviardés

Noura écrit des journaux locaux structurés dans `logs/noura.log` au sein de votre dossier de données d’application, avec rotation à 1 MB et conservation de 3 fichiers pivotés (`noura.log.1` à `noura.log.3`).

Pour envoyer un rapport de bogue sans exposer vos titres de notes ni vos chemins :

1. Ouvrez **Réglages > À propos de Noura**.
2. Cliquez sur **Copier le diagnostic**.
3. Collez le rapport dans votre message d’assistance ou billet.

Le rapport copié inclut votre version de Noura, votre OS et architecture, le nombre de fichiers indexés, le décompte des problèmes par type et les 200 dernières lignes du journal. Avant la copie, Noura caviarde les noms d’espaces connus et récents, les chemins, les noms de fichiers avec extension, les champs nommés (`path=`, `name=`, `title=` et `query=`) et les textes entre guillemets.

> [!TIP] Pour augmenter temporairement la verbosité lors d’un diagnostic de démarrage depuis un terminal, lancez Noura avec `RUST_LOG=debug`. Ne publiez jamais de fichier `noura.log` non caviardé, car il peut contenir des chemins locaux.

## Exécuter les vérifications rapides de paquet (`--smoke`)

Les versions empaquetées incluent un drapeau `--smoke` qui vérifie le démarrage de chaque extension intégrée dans Wasmtime, confirme le fonctionnement du bac à sable de collaboration et ouvre une fenêtre jusqu’au premier rendu. Lancez-le depuis un terminal si une nouvelle installation refuse de s’ouvrir ou si Tâches ou Calendrier est absente :

```bash
# macOS
/Applications/Noura.app/Contents/MacOS/Noura --smoke

# Linux
noura --smoke

# Windows (PowerShell)
& "C:\Program Files\Noura\Noura.exe" --smoke
```

La commande affiche quelles extensions intégrées ont démarré et si le bac à sable de collaboration a réussi, puis quitte avec le code `0` (ou affiche une erreur et quitte dans les 120s si aucune fenêtre ne s’affiche).

## Corriger les problèmes d’extensions et de surveillance

Lorsqu’une extension échoue ou que des modifications externes cessent d’apparaître aussitôt, vérifiez ces causes :

- **Extension arrêtée après des pannes** : si une extension plante, dépasse 256 MiB de mémoire ou expire trois fois en une minute, Noura l’arrête jusqu’à ce que vous ouvriez sa page sous **Réglages > Extensions** et cliquiez sur **Réessayer**, ou redémarriez Noura.
- **Non installée sur cet ordinateur** : le fichier `.noura/workspace.yaml` de l’espace liste une extension non installée sur cette machine. Installez-la sur cet appareil ou désactivez-la pour cet espace.
- **Capacité refusée (`capability-not-declared`)** : ouvrez la page de l’extension dans **Réglages > Extensions** et cliquez sur **Modifier** à côté de **Autorisations**. Réactivez ensuite l’autorisation.
- **Surveillant de fichiers Linux arrêté** : si Linux atteint sa limite de surveillance `inotify`, Noura passe à des analyses périodiques. Augmentez `fs.inotify.max_user_watches` dans votre configuration système pour retrouver des rechargements immédiats.
- **Dossier ou fichier illisible** : vérifiez les permissions OS sur le chemin concerné. Noura continue son exécution et journalise `unreadable_folder` ou `unreadable_file` dans les diagnostics.

## Corriger les problèmes de voix, raccourcis et collage

Les soucis de voix et de raccourcis globaux viennent le plus souvent de modèles manquants, d’autorisations OS ou de règles du compositeur Wayland :

- **La dictée ne démarre pas** : ouvrez **Réglages > Extensions > Dictée** et vérifiez qu’au moins un modèle est sélectionné sous **Sur cet ordinateur**.
- **Raccourci refusé ou ignoré** : dans **Réglages > Extensions > Dictée**, repérez **Ces touches n’ont pas pu être enregistrées. Choisissez-en d’autres.** et choisissez une combinaison libre dans votre OS.
- **Raccourcis sous Wayland** : confirmez l’invite du portail GlobalShortcuts du bureau, ou associez `noura --toggle-dictation` (ou `noura --shortcut transcription/transcription`) dans les réglages de votre environnement de bureau.
- **Le texte ne se colle pas dans une autre application** : sur macOS, activez l’autorisation **Accessibility** pour Noura dans Réglages Système. Sous Linux Wayland, installez `wtype`, `dotool` ou `ydotool`. Pour les applications qui refusent le collage par presse-papiers, passez la méthode de collage de Dictée sur **Saisie**.
- **Aucun audio système sous Linux** : vérifiez que votre serveur de son expose une source moniteur par défaut pour la capture en boucle locale.

## Corriger les erreurs de fournisseur d’IA et MCP

Vérifiez vos identifiants et la configuration locale lorsque le clavardage IA ou les outils externes ne se connectent pas :

- **Erreur d’authentification ou de facturation** : les erreurs de fournisseur s’affichent en une phrase claire, avec le code d’erreur dans les journaux locaux. Réenregistrez votre clé dans **Réglages > Extensions > Chat**, ou vérifiez votre solde de crédits et l’état de votre forfait ChatGPT Plus/Pro.
- **Ollama injoignable** : confirmez qu’Ollama tourne en local et répond à `http://localhost:11434/v1/` (ou mettez à jour **Adresse** sous **Local ou personnalisé**).
- **Orb en pause** : modifier les outils ou déclencheurs d’un Orb hors des contrôles de Noura le met en pause jusqu’à validation des changements dans le dialogue de révision.
- **Échec de connexion MCP** : ouvrez **Réglages > Outils externes** et cliquez sur **Tester la connexion** pour vérifier le chemin du binaire `noura mcp` et l’argument `--workspace`.

## Étapes suivantes

- Découvrez comment les espaces séparent fichiers canoniques et index locaux dans [Fonctionnement des espaces de travail](/fr/docs/getting-started/how-workspaces-work/).
- Consultez les contrôles d’autorisations des extensions dans [Aperçu des extensions](/fr/docs/plugins/overview/).
- Gérez trousses de récupération et appareils dans [Synchronisation chiffrée](/fr/docs/guide/encrypted-sync/) et [Partage et autorisations](/fr/docs/guide/sharing-and-permissions/).
