---
title: Transcription de réunions
navLabel: Transcription de réunions
description: Enregistrez localement le micro et l’audio système, enregistrez transcriptions et résumés en Markdown et déclenchez des Orbs après vos réunions.
tab: guide
group: Voix
order: 8
contentType: How-to
---

L’extension **Transcription** capte localement votre micro et l’audio système via le moteur vocal natif de Noura (`crates/speech`) et écrit notes de réunion et transcriptions directement en Markdown dans votre espace de travail. Aucun bot externe ne rejoint votre appel, l’audio brut ne transite jamais par les serveurs de Noura et l’enregistrement fonctionne hors ligne dès qu’un modèle vocal est téléchargé.

## Activer Transcription et choisir un modèle

Ouvrez **Réglages > Extensions** et cliquez sur **Ajouter** à côté de **Transcription**. Ouvrez ensuite sa page pour sélectionner un modèle dans le catalogue partagé de 64 modèles (`mit`, `apache-2.0`, `cc-by-4.0` et `cc-by-sa-4.0`, plus `silero-vad-v6.2` pour détecter la voix sur les modèles non continus).

1. Sous **Modèles**, choisissez votre langue dans le menu déroulant en haut à droite pour voir les notes de précision (de A à F).
2. Filtrez avec **Rechercher des modèles**, **Aperçu en direct** ou **Traduit** si vous avez besoin de texte en continu ou de traduction.
3. Cliquez sur le bouton de téléchargement d’un modèle, puis sélectionnez-le dès qu’il apparaît sous **Sur cet ordinateur**.

Les modèles téléchargés ici sont partagés avec **Dictée**, donc chaque fichier ne se télécharge qu’une fois. Pour comparer les vitesses CPU et les points forts des modèles recommandés comme **Parakeet Ultra** (740 MB, 25 langues), **Parakeet Unified English 0.6B**, **Whisper Small** et **Whisper Large v3 Turbo**, consultez le tableau de [Dictée](/fr/docs/guide/dictation/). Pour supprimer un modèle plus tard, cliquez sur son icône de corbeille et confirmez **Supprimer**.

## Enregistrer une réunion

Lorsqu’une autre application active votre micro, Noura peut afficher une notification vous proposant de lancer un enregistrement, sans jamais démarrer automatiquement.

1. Démarrez une session depuis la barre des menus (**Démarrer la transcription**), la palette de commandes (**Nouvelle transcription**) ou le raccourci global <kbd>Ctrl+Alt+T</kbd>. Dans une note de réunion existante, cliquez sur **Démarrer** en haut. Si vous y voyez plutôt **Télécharger un modèle vocal**, cliquez dessus et téléchargez d’abord un modèle.
2. Parlez normalement pendant l’appel ou le cours. Noura capte localement votre micro et l’audio système.
3. Cliquez sur **Arrêter** en haut de la note, choisissez **Arrêter la transcription** dans la barre des menus ou appuyez de nouveau sur <kbd>Ctrl+Alt+T</kbd>.

À la fin de la session, Noura écrit la note de réunion et la transcription en Markdown dans `Meetings/<titre>/` par défaut, ou dans le dossier du projet lié selon la règle choisie.

## Configurer les réglages de transcription de l’espace

Les options propres à l’espace se trouvent sous **Réglages > Extensions > Transcription** et s’enregistrent dans `.noura/settings/transcription.yaml`, qui se synchronise avec l’espace entre vos appareils.

| Réglage | Options et comportement |
| --- | --- |
| **Dossier** | Enregistre les réunions dans le dossier du projet lié ou toujours sous `Meetings/`. |
| **Conserver l’audio** | Supprime l’enregistrement après transcription (par défaut), garde un fichier WAV dans le dossier de réunion (synchronisé avec l’espace) ou le garde dans les données locales pendant un nombre de jours donné (30 jours par défaut). |
| **Fournisseur** | Choisit quel fournisseur d’IA configuré génère le résumé de réunion et extrait les suivis. |
| **Langue** | Remplace la langue utilisée pour les résumés générés. |
| **Consigne du résumé** | Fournit des consignes personnalisées sur la structure et le niveau de détail du résumé. |

Pour générer des résumés automatiques, branchez un fournisseur sous **Réglages > Extensions > Transcription**. Les modèles vocaux restent dans votre dossier local de données d’application et ne se synchronisent jamais dans les espaces.

## Déclencher des Orbs après une réunion

À la fin d’une transcription, l’extension émet l’événement `transcription.finished`. Tout Orb déclarant `event transcription.finished` dans sa liste `triggers` peut s’exécuter aussitôt après un appel pour transformer les engagements en tâches ou rédiger un suivi.

```yaml
triggers:
  - event transcription.finished
```

Consultez [Orbs](/fr/docs/guide/orbs/) pour revoir les autorisations signées, les budgets et les règles d’approbation des exécutions déclenchées par événement.

## Autorisations système et notes Linux Wayland

L’enregistrement du micro et de l’audio système exige des autorisations OS :

- **macOS** : autorisez l’accès au **Microphone** lors de la première capture. L’enregistrement de l’audio système exige macOS 14.4 ou une version plus récente.
- **Linux X11 et Wayland** : sous Wayland, Noura enregistre les raccourcis globaux via le portail GlobalShortcuts du bureau. Sans ce portail, associez `noura --shortcut transcription/transcription` dans les réglages de raccourcis de votre bureau.
- **Audio système sous Linux** : l’enregistrement de l’audio système lit la source moniteur par défaut de votre serveur de son.

## Étapes suivantes

Ajustez la dictée vocale, automatisez vos suivis ou diagnostiquez un problème de capture audio.

- Dictez un texte court directement dans n’importe quelle application avec [Dictée](/fr/docs/guide/dictation/).
- Branchez un fournisseur de résumé dans [Clavardage IA et fournisseurs](/fr/docs/guide/ai-chat/).
- Déclenchez des Orbs automatiquement sur `transcription.finished` dans [Orbs](/fr/docs/guide/orbs/).
- Corrigez les problèmes d’audio, de raccourci ou de source moniteur dans [Dépannage](/fr/docs/reference/troubleshooting/).
