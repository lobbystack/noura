---
title: Qu’est-ce que Noura
navLabel: Qu’est-ce que Noura
description: Découvrez comment Noura rassemble notes, tâches, projets, calendrier, voix et IA dans un dossier ordinaire qui vous appartient, où tout est une extension.
tab: getting-started
group: Premiers pas
order: 2
contentType: Conceptual
---

Noura est un espace de travail de bureau libre, sous licence MIT, conçu pour les humains et l’IA. Ouvrez n’importe quel dossier sur votre ordinateur et commencez aussitôt à écrire en Markdown. Les espaces fermés aux formats propriétaires enferment votre second cerveau personnel ou les connaissances de votre entreprise dans des nuages et des bases de données privées. Noura garde tout en fichiers Markdown ordinaires dans un dossier qui vous appartient.

Tout hors fichiers et éditeur est une extension. Noura intègre huit extensions dès le départ : Tâches, Projets, Calendrier, Graphe, Dictée, Transcription de réunions, Chat et Orbs. Activez-les par dossier, installez des extensions de la communauté ou ajoutez les vôtres pour qu’une seule application couvre les besoins de votre quotidien ou de votre entreprise, comme un minuteur Pomodoro, un clavardage d’équipe, des appels, un CRM ou des outils internes. Chaque extension enregistre ses données en Markdown ordinaire dans le même dossier.

Comme tout est en Markdown et que l’IA lit et écrit ce format avec précision, l’IA peut gérer tout votre second cerveau personnel ou votre entreprise directement dans un seul dossier. Elle peut créer et assigner des tâches, rédiger et mettre à jour de la documentation, organiser des projets, retenir ce que vous voulez sauvegarder et aider à bâtir de nouvelles extensions pour votre espace de travail.

> [!NOTE] Pour essayer Noura, suivez [Installer et démarrer](/fr/docs/getting-started/quickstart/) afin d’ouvrir votre premier dossier. Pour le détail de l’arborescence et de `.noura/`, consultez [Fonctionnement des espaces de travail](/fr/docs/getting-started/how-workspaces-work/).

## Un dossier, des fichiers à vous

Votre second cerveau personnel ou l’espace de votre entreprise vit sur votre disque sous forme de fichiers ordinaires lisibles hors de Noura. Chaque note, tâche, projet, événement, transcription, clavardage et enregistrement d’extension réside dans le même dossier. Aucun compte ni connexion Internet n’est requis pour travailler en local, et vous pouvez sauvegarder, versionner dans Git ou modifier ces fichiers dans n’importe quelle autre application.

Un enregistrement ne se termine qu’une fois les octets mis à jour écrits sur le disque. Les index de recherche locaux restent hors de votre dossier : si vous les supprimez, Noura les reconstruit à partir de vos fichiers à l’ouverture suivante. Des identifiants stables gardent les liens valides après les déplacements et renommages. Le [Format de l’espace de travail](/fr/docs/reference/workspace-format/) détaille l’organisation et les règles du dossier.

## Bâti sur des extensions

Noura garde un petit cœur pour les fichiers et l’éditeur Markdown. Tout le reste est une extension WebAssembly soumise aux mêmes limites de capacités. Huit extensions intégrées sont fournies aujourd’hui (Tâches, Projets, Calendrier, Graphe, Dictée, Transcription de réunions, Chat et Orbs), chacune facultative et remplaçable par espace de travail.

Parce que chaque fonction hors fichiers et éditeur vit dans une extension, Noura s’adapte à votre façon de travailler ou à celle de votre équipe. Installez des extensions de la communauté, écrivez les vôtres en TypeScript ou en Rust, ou demandez à un Orb de bâtir une nouvelle extension pour votre espace. Les extensions peuvent ajouter un minuteur Pomodoro, un clavardage d’équipe, des appels, un CRM ou des outils internes. Toutes enregistrent leur état durable en Markdown dans le même dossier.

Vous pouvez changer les extensions actives par dossier dans **Settings > Plugins** sans ouvrir de terminal. Activer une extension ajoute ses vues à l’application et rend ses outils accessibles à l’IA selon vos règles d’approbation. La liste active est enregistrée sous `enabled_plugins` dans `.noura/workspace.yaml`. Les nouveaux espaces activent `calendar`, `dictation`, `graph`, `projects`, `tasks` et `transcription` par défaut, tandis que `chat` et `orbs` restent désactivées jusqu’à ce que vous les activiez.

Les approbations de permissions restent dans le dossier de données d’application de votre appareil, jamais dans l’espace lui-même, afin qu’une autre personne modifiant un dossier synchronisé ne puisse pas accorder de droits sur votre ordinateur. Désactiver une extension masque ses vues et arrête ses outils tout en laissant ses fichiers sur le disque. Consultez [Aperçu des extensions](/fr/docs/plugins/overview/) pour gérer ou installer des extensions, ou [Créer une extension](/fr/docs/plugins/build/) pour en bâtir une en TypeScript ou en Rust.

## Humains et IA dans le même dossier

Les modèles d’IA lisent, modifient et écrivent le Markdown ordinaire de façon fiable. Comme chaque note, tâche, projet, document, transcription et extension de Noura stocke son état en Markdown dans un seul dossier, l’IA peut gérer directement tout votre espace personnel ou d’entreprise. En clavardage ou via des routines automatisées, l’IA peut :

- Créer, mettre à jour et assigner des tâches à côté de vos notes et transcriptions de réunions
- Rédiger et mettre à jour de la documentation et organiser des projets entre dossiers
- Enregistrer les faits, décisions et préférences à retenir dans des fichiers Markdown ordinaires
- Personnaliser Noura en aidant à bâtir de nouvelles extensions pour votre espace de travail

L’extension **Chat** ajoute le clavardage d’espace de travail, et l’extension **Orbs** ajoute les Orbs. Les Orbs sont des routines d’IA enregistrées en Markdown avec leurs outils déclarés, un mode d’approbation et, en option, des déclencheurs horaires ou événementiels comme `transcription.finished`. En plus d’exécuter des routines récurrentes dans votre dossier, les Orbs peuvent vous aider à créer des extensions adaptées à votre espace.

Vous pouvez ajouter des clés API pour l’un des 303 fournisseurs texte intégrés à partir de `models.dev`, vous connecter avec un forfait ChatGPT Plus ou Pro, ou lancer des modèles locaux hors ligne via Ollama ou un serveur compatible OpenAI. Les clés API restent dans le trousseau de votre système d’exploitation, jamais dans les fichiers de l’espace, les index, les journaux ou les instantanés de synchronisation.

Le cœur de Noura vérifie chaque appel d’outil hors du bac à sable de l’extension. Les clavardages démarrent en mode **Auto**, qui exécute les lectures et modifications réversibles puis marque une pause pour les actions lourdes de conséquences. Passez en mode **Ask** si vous voulez une confirmation avant chaque changement. Le suivi de contamination marque les résultats non fiables provenant de sources comme `web`, `member`, `plugin`, `mcp`, `command`, `download` et `browser`, et met l’action en pause avant tout appel sortant contenant du texte de l’espace de travail.

Pour les clients d’IA externes, Noura intègre un serveur Model Context Protocol (MCP) sur stdio (`noura mcp` et `noura-mcp`). Il expose 7 outils du cœur ainsi que les outils approuvés des extensions actives pour un espace à la fois. Les clients MCP externes agissent sans demande de confirmation par appel ; ne connectez donc que des applications de confiance. Consultez [Clavardage IA et fournisseurs](/fr/docs/guide/ai-chat/), [Orbs](/fr/docs/guide/orbs/) et [Serveur MCP](/fr/docs/guide/mcp-server/) pour les détails.

## Synchronisation chiffrée facultative

Les espaces locaux n’exigent aucun compte et n’imposent aucune limite d’espace ou de taille de fichier. Pour synchroniser vos appareils ou collaborer, activez la synchronisation chiffrée de bout en bout via le service hébergé de Noura (`https://sync.noura.app`) ou votre propre instance du serveur sous licence MIT.

Les appareils chiffrent chaque fichier avant l’envoi et détiennent toutes les clés de déchiffrement. Le serveur ne conserve que du texte chiffré et des métadonnées de routage. Les forfaits hébergés offrent un nombre illimité d’appareils par compte, jusqu’à 4 membres par espace sur Gratuit et jusqu’à 20 membres sur Standard et Plus. L’auto-hébergement fonctionne avec SQLite ou PostgreSQL sans les limites des forfaits hébergés. Les propriétaires et administrateurs peuvent attribuer des rôles (Owner, Admin, Editor, Viewer), restreindre l’accès à des sous-dossiers précis et partager des liens de notes temporaires en lecture seule. Consultez [Synchronisation chiffrée](/fr/docs/guide/encrypted-sync/) et [Aperçu de l’auto-hébergement](/fr/docs/self-hosting/overview/).

## Pour aller plus loin

- [Installer et démarrer](/fr/docs/getting-started/quickstart/) : téléchargez Noura, ouvrez un dossier et écrivez votre première note.
- [Fonctionnement des espaces de travail](/fr/docs/getting-started/how-workspaces-work/) : découvrez ce que contient `.noura/`, comment les identifiants survivent aux déplacements et comment Noura gère les modifications externes.
- [Tâches](/fr/docs/guide/tasks/), [Projets](/fr/docs/guide/projects/) et [Calendrier](/fr/docs/guide/calendar/) : gérez tâches, tableaux de projet et événements en Markdown ordinaire.
- [Synchronisation chiffrée](/fr/docs/guide/encrypted-sync/) : comparez les forfaits hébergés, configurez vos appareils et gérez vos trousses de récupération.
- [Créer une extension](/fr/docs/plugins/build/) : écrivez et testez votre propre extension WebAssembly.
