---
title: Documentation de Noura
navLabel: Aperçu
description: Installez Noura, organisez un espace de travail en fichiers ordinaires, activez des extensions, synchronisez vos appareils et enrichissez l’application.
tab: getting-started
group: Aperçu
order: 1
contentType: Landing
---

Noura est l’espace de travail de bureau ouvert, sous licence MIT, conçu pour les humains et l’IA. Gardez votre second cerveau personnel ou les connaissances de votre entreprise en fichiers Markdown ordinaires dans un dossier qui vous appartient. Comme tout est en Markdown, l’IA peut gérer ce dossier directement pour créer et assigner des tâches, rédiger de la documentation, organiser des projets et enregistrer ce qu’elle doit retenir.

Tout hors fichiers et éditeur est une extension. Noura intègre sept extensions dès le départ (Tâches, Projets, Calendrier, Graphe, Dictée, Transcription de réunions et IA) et s’enrichit grâce à des extensions communautaires, maison ou créées avec des Orbs pour des outils comme un minuteur Pomodoro, un clavardage d’équipe, des appels ou un CRM.

## Premiers pas

Commencez ici pour installer Noura et comprendre le fonctionnement d’un dossier d’espace de travail.

- [Qu’est-ce que Noura](/fr/docs/getting-started/what-is-noura/) : comment un dossier Markdown ordinaire, un petit cœur en Rust, des extensions WebAssembly, une IA native en Markdown et une synchronisation chiffrée forment un cerveau ouvert pour votre vie ou votre entreprise.
- [Installer et démarrer](/fr/docs/getting-started/quickstart/) : téléchargez Noura pour macOS, Windows ou Linux, ouvrez un dossier et écrivez votre première note.
- [Fonctionnement des espaces de travail](/fr/docs/getting-started/how-workspaces-work/) : ce qui vit dans `.noura/`, ce qui reste sur votre appareil et comment Noura gère les déplacements et les modifications externes.

## Utiliser Noura

Guides pour les notes, les fichiers, la planification, la voix, l’IA, les Orbs, MCP, la synchronisation et le partage.

- [Notes et Markdown](/fr/docs/guide/notes-and-markdown/) : mettez du texte en forme dans l’éditeur avec aperçu en direct, ajoutez des liens et des intégrations, utilisez des encadrés et réglez les conflits de modification.
- [Fichiers et recherche](/fr/docs/guide/files-and-search/) : cherchez par nom de fichier ou texte intégral, filtrez les résultats, ignorez des dossiers et consultez des PDF et des images.
- [Raccourcis clavier](/fr/docs/guide/keyboard-shortcuts/) : combinaisons de touches par défaut pour macOS, Windows et Linux.
- [Graphe](/fr/docs/guide/graph/) : voyez comment vos fichiers sont liés, cherchez sur la carte et choisissez les types de fichiers affichés.
- [Tâches](/fr/docs/guide/tasks/) : saisissez des tâches, filtrez les vues, modifiez les détails et sous-tâches, et consultez le format de fichier des tâches.
- [Projets](/fr/docs/guide/projects/) : regroupez des tâches et fichiers existants en tableaux, listes et dossiers de projet.
- [Calendrier](/fr/docs/guide/calendar/) : gérez vos calendriers et événements et affichez vos tâches datées par mois, semaine ou jour.
- [Dictée](/fr/docs/guide/dictation/) : téléchargez des modèles vocaux locaux et dictez hors ligne dans Noura ou toute autre application de bureau.
- [Transcription de réunions](/fr/docs/guide/meeting-transcription/) : enregistrez localement le micro et l’audio système, puis enregistrez transcriptions et résumés en Markdown.
- [Clavardage IA et fournisseurs](/fr/docs/guide/ai-chat/) : branchez des fournisseurs infonuagiques, ChatGPT Plus ou Pro, ou Ollama pour discuter avec votre espace de travail.
- [Orbs](/fr/docs/guide/orbs/) : définissez en Markdown des routines d’IA planifiées ou déclenchées par événement pour gérer tâches, documents, mémoire et nouvelles extensions sous autorisations signées et protections de la règle de deux.
- [Serveur MCP](/fr/docs/guide/mcp-server/) : branchez des outils d’IA externes via stdio avec le protocole Model Context Protocol.
- [Synchronisation chiffrée](/fr/docs/guide/encrypted-sync/) : synchronisez vos espaces de travail avec un chiffrement de bout en bout, comparez les forfaits hébergés et gérez vos trousses de récupération.
- [Partage et autorisations](/fr/docs/guide/sharing-and-permissions/) : invitez des membres, attribuez des rôles, restreignez des sous-dossiers et partagez des liens de notes temporaires en lecture seule.

## Cœur et extensions en un coup d’œil

Les fichiers, la recherche, l’éditeur Markdown et les visionneuses PDF et image tournent toujours dans le cœur en Rust de Noura. Tout le reste est fourni sous forme d’extension WebAssembly facultative soumise aux mêmes limites de capacités que les extensions tierces.

| Couche | Fonctionnalités | Par défaut dans les nouveaux espaces |
| --- | --- | --- |
| Cœur en Rust | Arborescence, recherche plein texte et par nom, éditeur Markdown en direct, visionneuse PDF, visionneuse d’images, **Settings** | Toujours actif |
| Extensions intégrées | Tâches, Projets, Calendrier, Graphe, Dictée, Transcription | Activé |
| Extension IA | Clavardage IA, réglages des fournisseurs, Orbs | Désactivé jusqu’à activation dans `Settings > Plugins` |

## Extensions, auto-hébergement et référence

Créez des extensions WebAssembly, faites tourner votre propre serveur de synchronisation ou consultez les spécifications de format et le guide de dépannage.

- [Aperçu des extensions](/fr/docs/plugins/overview/) : comment les extensions WebAssembly intégrées, communautaires et maison enrichissent Noura en Markdown, et comment fonctionnent les autorisations par appareil.
- [Créer une extension](/fr/docs/plugins/build/) : écrivez, testez et empaquetez une extension WebAssembly en TypeScript ou en Rust, ou utilisez des Orbs pour personnaliser des extensions.
- [Capacités et interfaces](/fr/docs/plugins/capabilities-and-interfaces/) : les autorisations déclarées par les extensions et les API hôtes qu’elles appellent.
- [Aperçu de l’auto-hébergement](/fr/docs/self-hosting/overview/) : faites tourner le serveur de synchronisation sous licence MIT pour vos appareils ou votre équipe.
- [Configuration du serveur](/fr/docs/self-hosting/configuration/) : variables d’environnement, options de stockage et vérifications de déploiement.
- [Format de l’espace de travail](/fr/docs/reference/workspace-format/) : règles du manifeste, du frontmatter, des liens et des paramètres.
- [Architecture et sécurité](/fr/docs/reference/architecture-and-security/) : frontières de confiance, bacs à sable et règles de stockage.
- [Dépannage](/fr/docs/reference/troubleshooting/) : réglez les problèmes courants liés aux fichiers, à la synchronisation, à l’indexation, aux extensions, à la voix, à l’IA et au démarrage.
