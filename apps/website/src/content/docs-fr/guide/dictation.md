---
title: Dictée
navLabel: Dictée
description: Téléchargez des modèles vocaux locaux sous licence commerciale, configurez le raccourci global de dictée, ajoutez des mots personnalisés et collez du texte hors ligne dans n’importe quelle application.
tab: guide
group: Voix
order: 7
contentType: How-to
---

L’extension **Dictation** transcrit la voix de votre micro grâce au moteur vocal natif de Noura (`crates/speech`) et insère le texte dans l’application active. L’audio brut ne quitte jamais votre ordinateur, et la dictée fonctionne entièrement hors ligne une fois un modèle téléchargé. Les modèles vocaux et les préférences de dictée restent dans le dossier de données d’application de votre appareil (`plugin-settings/dictation.yaml`), s’appliquent à tous vos espaces de travail et ne se synchronisent jamais.

## Télécharger un modèle vocal local

Noura propose un catalogue de 64 modèles de reconnaissance vocale sous licence commerciale (`mit`, `apache-2.0`, `cc-by-4.0` et `cc-by-sa-4.0`), plus `silero-vad-v6.2` pour détecter l’activité vocale sur les modèles non continus. Les modèles téléchargés pour la dictée sont partagés avec **Transcription de réunions**.

1. Ouvrez **Settings > Plugins** et sélectionnez **Dictation**. Elle est désactivée dans les nouveaux espaces : activez-la.
2. Sous **Models**, choisissez votre langue dans le menu déroulant en haut à droite pour afficher les notes de précision (de A à F) pour cette langue.
3. Utilisez **Search models**, **Live preview** ou **Translates** pour filtrer le catalogue.
4. Cliquez sur le bouton de téléchargement à côté d’un modèle, puis sélectionnez-le dès qu’il apparaît sous **On this computer**.

| Modèle | Licence | Taille | Attente (30s d’audio sur CPU) | Points forts |
| --- | --- | --- | --- | --- |
| **Parakeet Ultra** | `cc-by-4.0` | 740 MB | 2.3s | Défaut recommandé ; 25 langues, note A en anglais |
| **Parakeet Unified English 0.6B** | `cc-by-4.0` | 731 MB | 2.1s | Anglais seulement ; prend en charge le flux **Live preview** |
| **Parakeet TDT-CTC 110M** | `cc-by-4.0` | 135 MB | 0.6s | Anglais seulement ; léger et rapide sur portable |
| **Moonshine Streaming Tiny** | `mit` | 50 MB | 0.5s | Anglais seulement ; flux **Live preview** |
| **Canary 180M Flash** | `cc-by-4.0` | 218 MB | 1.4s | 4 langues ; prend en charge la traduction |
| **Canary 1B v2** | `cc-by-4.0` | 1.1 GB | 3.6s | 25 langues ; prend en charge la traduction |
| **Whisper Small** | `apache-2.0` | 270 MB | 5.1s | 99 langues ; prend en charge la traduction |
| **Whisper Medium** | `apache-2.0` | 832 MB | 15.6s | 99 langues ; prend en charge la traduction |
| **Whisper Large v3 Turbo** | `apache-2.0` | 886 MB | 21.0s | 100 langues ; large couverture multilingue |
| **Qwen3-ASR 0.6B** | `apache-2.0` | 850 MB | 5.7s | 30 langues |

Chaque ligne affiche les notes par langue, une jauge de vitesse CPU à quatre barres et l’espace disque requis. Pour libérer de l’espace plus tard, cliquez sur l’icône de corbeille d’un modèle téléchargé et confirmez **Delete**.

## Configurer le raccourci global et le mode d’activation

Appuyez sur le raccourci global de dictée depuis n’importe quelle application pour commencer à parler :

- **macOS** : <kbd>Alt+Space</kbd> (Option+Espace)
- **Windows et Linux** : <kbd>Ctrl+Space</kbd>

Pour changer le raccourci, ouvrez **Settings > Plugins > Dictation > Shortcuts**, cliquez sur la combinaison actuelle et appuyez sur la nouvelle. Appuyez sur <kbd>Esc</kbd> pour garder l’ancien raccourci, ou cliquez sur **Reset** pour rétablir la valeur par défaut.

Choisissez comment le raccourci pilote l’enregistrement :

- **Hold or tap** (par défaut) : maintenez au moins 300 ms puis relâchez pour arrêter, ou appuyez brièvement pour continuer jusqu’au prochain appui.
- **Hold** : enregistre uniquement tant que le raccourci reste enfoncé.
- **Toggle** : un premier appui démarre l’enregistrement et un second l’arrête.

## Choisir l’indicateur et les sons

Pendant que vous dictez, un petit indicateur s’affiche au-dessus de toutes les applications, même en plein écran. Son ruban bouge avec votre voix, puis devient un anneau pendant que Noura écrit votre texte. Des sons doux marquent le début, la fin et un enregistrement où Noura n’a rien entendu.

Changez les deux dans **Settings > Plugins > Dictation** :

- **Indicator** : affichez-le en haut (**Top**, par défaut) ou en bas (**Bottom**) de l’écran où vous travaillez, ou désactivez-le (**Off**).
- **Sounds** : activés par défaut.

Sur quelques bureaux Wayland, les applications ne peuvent pas afficher de fenêtre au-dessus des autres. La dictée n’a alors que ses sons, et sa page de réglages l’indique.

## Ajouter des mots personnalisés et choisir le collage

Ajoutez des termes métiers, acronymes ou noms propres à votre liste de mots personnalisés dans **Settings > Plugins > Dictation** pour améliorer l’orthographe du texte transcrit.

Choisissez entre deux méthodes de collage :

- **Clipboard** (par défaut) : insère le texte par le presse-papiers puis rétablit son contenu précédent. Sur Linux, Noura restaure le presse-papiers après 500 ms.
- **Typing** : simule directement les frappes clavier pour les applications qui bloquent le collage.

L’icône de la barre des menus offre **Copy Last Dictation** ainsi que des sous-menus de modèle et de langue pour recopier un texte récent ou changer de modèle sans ouvrir les paramètres.

## Autorisations système et notes Linux Wayland

La capture audio native, les raccourcis globaux et le collage dans d’autres applications dépendent des autorisations du système.

- **macOS** : autorisez l’accès au **Microphone** pour enregistrer et à **Accessibility** pour coller ou saisir du texte dans d’autres applications. Noura affiche la demande lors de la première utilisation.
- **Linux X11 et Wayland** : sous Wayland, les applications ne peuvent pas écouter directement les touches globales. Noura enregistre les raccourcis via le portail GlobalShortcuts du bureau (qui demande une confirmation unique). Sans ce portail, associez `noura --toggle-dictation` dans les réglages de raccourcis de votre bureau. Chaque exécution envoie un appui suivi d’un relâchement.
- **Collage sous Linux Wayland** : installez `wtype`, `dotool` ou `ydotool` afin que Noura puisse envoyer les touches de collage aux autres applications sous Wayland.

## Étapes suivantes

Enregistrez des réunions complètes avec audio système, consultez les raccourcis ou corrigez un problème d’autorisation.

- Captez micro et audio système dans [Transcription de réunions](/fr/docs/guide/meeting-transcription/).
- Consultez les raccourcis par défaut dans [Raccourcis clavier](/fr/docs/guide/keyboard-shortcuts/).
- Voyez les solutions liées au micro, aux raccourcis et au collage dans [Dépannage](/fr/docs/reference/troubleshooting/).
