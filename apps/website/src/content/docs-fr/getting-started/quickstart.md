---
title: Installer Noura et créer votre premier espace de travail
navLabel: Installer et démarrer
description: Téléchargez Noura pour macOS, Windows ou Linux, ouvrez un dossier comme espace de travail et écrivez votre première note.
tab: getting-started
group: Premiers pas
order: 3
contentType: Tutorial
---

Installez Noura, choisissez n’importe quel dossier sur votre ordinateur et commencez aussitôt à écrire en Markdown. Vous n’avez besoin d’aucun compte ni de connexion Internet pour travailler en local.

> [!NOTE] Noura est en version alpha préliminaire. Gardez des sauvegardes régulières de vos dossiers d’espace de travail importants.

## Télécharger et installer

Téléchargez le programme d’installation correspondant à votre système d’exploitation. Chaque lien pointe vers la dernière version publiée, et les versions antérieures se trouvent sur la [page des versions](https://github.com/lobbystack/noura/releases).

| Plateforme | Détails | Installateur |
| --- | --- | --- |
| macOS | Apple Silicon et Intel | [Noura-macOS.dmg](https://github.com/lobbystack/noura/releases/latest/download/Noura-macOS.dmg) |
| Windows | Windows 10 et 11 | [Noura-Windows.msi](https://github.com/lobbystack/noura/releases/latest/download/Noura-Windows.msi) |
| Linux | AppImage `x86_64` | [Noura-Linux.AppImage](https://github.com/lobbystack/noura/releases/latest/download/Noura-Linux.AppImage) |
| Linux | `.deb` Debian/Ubuntu | [Noura-Linux.deb](https://github.com/lobbystack/noura/releases/latest/download/Noura-Linux.deb) |
| Linux | `.rpm` Fedora/openSUSE | [Noura-Linux.rpm](https://github.com/lobbystack/noura/releases/latest/download/Noura-Linux.rpm) |

Lancez l’installateur pour votre plateforme :

1. Sur macOS, ouvrez `Noura-macOS.dmg` et glissez Noura dans **Applications**. Si vous testez une compilation non signée ou ad hoc et que macOS bloque la première ouverture, ouvrez **Réglages Système** > **Confidentialité et sécurité**, puis cliquez sur **Ouvrir quand même**.
2. Sur Windows, exécutez `Noura-Windows.msi`. Si Windows SmartScreen affiche un avertissement, cliquez sur **Informations complémentaires**, puis **Exécuter quand même**.
3. Sur Linux, installez `Noura-Linux.deb` ou `Noura-Linux.rpm`, ou rendez `Noura-Linux.AppImage` exécutable et lancez-le.

### Installer sur Fedora

```sh
sudo dnf install https://github.com/lobbystack/noura/releases/latest/download/Noura-Linux.rpm
```

### Installer sur openSUSE

Ajoutez la clé de Noura, puis installez :

```sh
sudo rpm --import https://noura.app/linux/rpm/repodata/repomd.xml.key
sudo zypper install ./Noura-Linux.rpm
```

L’empreinte de la clé est `{{linux-key-fingerprint}}`. Pour la vérifier avant d’ajouter la clé, exécutez `curl -fsSL https://noura.app/linux/rpm/repodata/repomd.xml.key | gpg --show-keys`.

### Installer sur Arch Linux

Ajoutez le dépôt de Noura, puis installez :

```sh
curl -fsSL https://noura.app/linux/arch/noura.asc | sudo pacman-key --add -
sudo pacman-key --lsign-key {{linux-key-fingerprint}}
printf '\n[noura]\nSigLevel = Required\nServer = https://noura.app/linux/arch\n' | sudo tee -a /etc/pacman.conf
sudo pacman -Syu noura
```

## Ouvrir ou créer un espace de travail

Au premier lancement, Noura vous propose de créer un espace de travail ou d’ouvrir un dossier que vous avez déjà. Vos fichiers restent à leur place, et Noura ajoute un dossier `.noura/` pour les métadonnées de l’espace de travail.

1. Choisissez **Nouvel espace**, entrez un nom et cliquez sur **Continuer**. Noura crée un dossier à ce nom dans Documents, sauf si vous choisissez un autre emplacement sous **Emplacement**. Renommer le dossier plus tard renomme l’espace.
2. Ou choisissez **Ouvrir un dossier** pour utiliser un dossier existant de fichiers Markdown. Un dossier contenant déjà `.noura/workspace.yaml` s’ouvre tout de suite.
3. Activez les extensions que vous voulez, puis cliquez sur **Créer l’espace de travail** ou **Ouvrir le dossier**.
4. Plus tard, cliquez sur le nom de l’espace en haut à gauche de la barre de titre pour passer d’un espace récent à l’autre (jusqu’à 20), en ouvrir ou en créer un autre, ou choisir **Retirer des récents** dans le menu d’un élément. Retirer un espace des récents laisse son dossier intact sur le disque.

Lorsque Noura ouvre un espace sans onglet ouvert, la page d’accueil **Fichiers** affiche **Récents**, ainsi que **En attente** et **À vérifier** dès qu’un élément demande une action.

## Vérifier vos extensions activées

Les nouveaux espaces activent `calendar` et `tasks` par défaut. Les autres se téléchargent quand vous les ajoutez. Aucune donnée ne part vers un fournisseur d’IA avant que vous n’en choisissiez un.

Ouvrez **Réglages** (<kbd>⌘,</kbd> sur macOS, <kbd>Ctrl+,</kbd> sur Windows et Linux) et rendez-vous dans **Extensions** pour activer ou désactiver les extensions du dossier courant. Désactiver une extension masque ses vues et laisse ses fichiers Markdown sur le disque. Consultez [Aperçu des extensions](/fr/docs/plugins/overview/) pour les détails.

## Écrire votre première note

Créez une note pour vérifier que l’enregistrement et la recherche fonctionnent dans votre dossier.

1. Appuyez sur <kbd>⌘N</kbd> sur macOS ou <kbd>Ctrl+N</kbd> sur Windows et Linux. Vous pouvez aussi faire un clic droit dans l’arborescence et choisir **Nouvelle note**.
2. Saisissez un nom dans le champ de titre au-dessus de l’éditeur, ou commencez par un titre `#` identique au nom du fichier.
3. Écrivez quelques lignes de Markdown, par exemple une case à cocher (`- [ ] Essayer la recherche`) ou un lien (`[[Deuxième note]]`).
4. Faites une courte pause. Noura enregistre après `300 ms` d’inactivité, ou toutes les 2 secondes pendant la frappe. Appuyez sur <kbd>⌘S</kbd> ou <kbd>Ctrl+S</kbd> pour enregistrer immédiatement.
5. Ouvrez la recherche avec <kbd>⌘K</kbd> ou <kbd>Ctrl+K</kbd> et tapez un mot de votre note pour y revenir aussitôt.

## Compiler depuis les sources (facultatif)

Pour exécuter Noura à partir d’un dépôt Git, installez d’abord `rustup`. Sur un ordinateur Intel ou AMD, installez également NASM 2.14 ou plus récent dans votre `PATH` pour compiler le décodeur d’images AVIF. Sur Windows, installez Git Bash pour exécuter les scripts du dépôt.

```sh
git clone https://github.com/lobbystack/noura.git
cd noura
rustup toolchain install
rustup target add wasm32-wasip2
scripts/build-shipped-plugins.sh
cargo run -p desktop
```

`scripts/build-shipped-plugins.sh` compile les extensions WebAssembly intégrées dans `apps/desktop/packaging/plugins`, et `cargo run -p desktop` les charge depuis ce dossier.

## Étapes suivantes

- [Fonctionnement des espaces de travail](/fr/docs/getting-started/how-workspaces-work/) : ce que contient `.noura/`, où vont les index locaux et comment les conflits sont réglés.
- [Notes et Markdown](/fr/docs/guide/notes-and-markdown/) : liens, intégrations, encadrés, tableaux et préférences de l’éditeur.
- [Raccourcis clavier](/fr/docs/guide/keyboard-shortcuts/) : raccourcis par défaut sur macOS, Windows et Linux.
