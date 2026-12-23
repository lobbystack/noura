---
title: Orbs
navLabel: Orbs
description: Définissez en Markdown des routines d’IA planifiées ou déclenchées par événement, révisez les autorisations signées, comprenez le suivi de contamination et gérez budgets et bacs à sable.
tab: guide
group: IA et Orbs
order: 10
contentType: How-to
---

Un **Orb** est une routine d’IA décrite dans un fichier Markdown de votre espace de travail. Il déclare les outils qu’il peut appeler, un mode d’approbation et, en option, des déclencheurs horaires ou événementiels. Les Orbs vivent sous `Orbs/<titre>/<titre>.md` (`type: orb`) à côté de `Memory.md`, `Heartbeat.md` et des journaux d’exécution sous `Runs/YYYY-MM-DD/orb-run_<ulid>.md`.

Comme chaque note, tâche, projet et enregistrement d’extension d’un dossier Noura est en Markdown ordinaire, les Orbs peuvent gérer directement votre second cerveau personnel ou votre espace d’entreprise. Lancez des Orbs selon un horaire, sur événement ou à la demande pour créer et assigner des tâches, rédiger et mettre à jour de la documentation, organiser des projets et enregistrer des faits dans `Memory.md`. En plus de ces routines, les Orbs peuvent vous aider à personnaliser Noura en créant de nouvelles extensions pour votre espace. Installez et vérifiez toute extension générée dans **Settings > Plugins** (voir [Créer une extension](/fr/docs/plugins/build/)).

## Créer et lancer un Orb

Activez l’extension **AI** dans **Settings > Plugins** et configurez au moins un fournisseur avant de lancer des Orbs (voir [Clavardage IA et fournisseurs](/fr/docs/guide/ai-chat/)). Exécutez n’importe quel Orb manuellement depuis le champ de commande de **AI > Home**, selon un horaire cron ou lorsqu’une extension émet un événement comme `transcription.finished`.

```yaml
---
id: orb_01jd8x3k9q2m7v4c6b1n0p5r8t
type: orb
tools:
  - tasks__list
  - tasks__create
approval: auto
triggers:
  - schedule 30 8 * * 1-5
  - event transcription.finished
---
Transformer les réunions en suivis. À la fin d’une transcription, créer une tâche pour chaque engagement.
```

Vous pouvez aussi enregistrer des consignes réutilisables sous forme de compétences dans `.agents/skills/<nom>/` avec un fichier `SKILL.md` déclarant `name` et `description`. Activez ou désactivez chaque compétence sous **Settings > Plugins > AI > Skills**. Noura calcule l’empreinte BLAKE3 de chaque dossier et signale un frontmatter manquant, un nom de dossier différent, un lien symbolique, plus de 500 fichiers ou plus de `20 MiB` avant de charger la compétence. Toute modification locale ou synchronisée désactive la compétence jusqu’à votre révision et réactivation.

Chaque fichier Orb porte une autorisation de capacité signée par l’un de vos appareils sous `.noura/grants/`. Si une modification ou une extension élargit ce que l’Orb demande, Noura met l’Orb en pause et affiche chaque ajout (`+`) et retrait (`-`) jusqu’à ce que vous cliquiez sur **Approve** ou **Keep paused**.

> [!TIP] Chaque fichier créé, modifié ou supprimé par un Orb est sauvegardé sous `.noura/undo`, qui reste local et ne se synchronise jamais (nettoyé après 30 jours ou au-delà de `500 MB`). Cliquez sur **Undo run** sur une exécution terminée pour restaurer les fichiers non modifiés depuis.

## Modes d’approbation : bac à sable vs Full access

Le cœur de Noura évalue chaque appel d’outil hors du bac à sable de l’extension selon le mode d’approbation de l’Orb et l’effet déclaré par l’outil.

- **Auto (défaut)** : les lectures et modifications réversibles approuvées s’exécutent automatiquement ; les actions lourdes de conséquences (suppressions, écritures hors périmètre, nouveaux hôtes, surfaces d’instructions, appels externes, outils non déclarés et dépenses) demandent confirmation.
- **Ask** : les lectures s’exécutent automatiquement, tandis que chaque modification et chaque action lourde de conséquences attendent votre approbation.
- **Full access** : exécute les lectures, modifications réversibles et actions lourdes de conséquences sans demander, sauf **dépense**, qui demande toujours.

Lorsqu’un Orb exécute des commandes shell, Noura applique un bac à sable système (Seatbelt sous macOS, bubblewrap sous Linux ou conteneurs Windows) sur des dossiers temporaires en copie sur écriture, ainsi qu’un mandataire sortant local qui vérifie hôtes et adresses IP. Les commandes lancées avec **Full access** contournent ce bac à sable système : n’accordez donc Full access qu’aux Orbs de confiance.

Lorsqu’une action demande confirmation, la fiche d’approbation (et la liste **Waiting for you** sur **AI > Home** et sur **Files**) place d’abord le focus sur **Deny**. Choisissez **Allow** pour autoriser une fois, ou ouvrez son menu pour **Allow for this run**, **Allow for 1 hour**, **Allow today** ou **Always allow**.

Un Orb qui exécute des commandes peut aussi créer une extension et l’installer avec `install_plugin`. En mode Auto, il installe sans question une extension que vous demandez dans un message, et son fil dit ce qu’elle peut faire. Quand un horaire ou un événement lance l’Orb, il demande d’abord si l’extension veut le réseau, vos fournisseurs d’IA, le micro, d’autres applications ou les commandes d’autres extensions, et de nouveau quand il met à jour une telle extension. Un Orb limité à certains fichiers demande alors aussi avant une extension qui atteindrait les autres.

## Exécutions contaminées et règle de deux

Un agent crée un risque d’exfiltration lorsqu’il combine des données privées de votre espace, un contenu externe non fiable et une communication sortante. Noura suit des étiquettes de contamination pour qu’une exécution ayant lu une entrée non fiable demande confirmation avant d’envoyer du texte de votre espace ailleurs.

Noura étiquette chaque résultat non fiable selon sa source :

- `web` : recherches web et pages récupérées
- `member` : fichiers modifiés en dernier par un autre compte dans un espace partagé (ou d’auteur inconnu lorsqu’il existe d’autres membres)
- `plugin` et `mcp` : sorties d’outils d’extensions et de MCP
- `command` : commandes ayant accédé au réseau, tourné sans bac à sable ou avec Full access, ou préparé un fichier étiqueté
- `download` : fichiers téléchargés par une commande réseau ou le navigateur
- `browser` : instantanés, captures et textes de pages du navigateur

Dès qu’une exécution est contaminée, Noura marque une pause et demande confirmation avant de :

- Ouvrir une URL inédite ou une URL contenant du texte de l’espace
- Lancer une recherche web dont la requête contient du texte de l’espace
- Saisir, remplir ou téléverser du texte de l’espace dans un navigateur
- Appeler une extension réseau ou un outil MCP avec du texte de l’espace
- Connecter une commande à un nouvel hôte
- Écrire en mémoire hors du dossier de l’Orb
- Copier du texte dans un fichier visible par davantage de membres

La fiche d’approbation surligne les passages correspondants de 12 caractères normalisés ou plus, indique le fichier privé source et nomme ce qui a contaminé l’exécution.

> [!IMPORTANT] Le suivi de contamination de la règle de deux réduit le risque d’exfiltration sans constituer une barrière absolue. Une exécution n’ayant pas encore lu de contenu non fiable pourrait être détournée par du texte hostile dans vos propres notes, et la détection heuristique peut manquer des secrets découpés en très petits morceaux. Gardez le mode **Ask** pour les espaces sensibles.

## Budgets, déclencheurs et arrêt d’urgence

Des garde-fous encadrent les exécutions planifiées ou emballées :

- **Budgets par exécution** : une exécution se met en pause après 50 réponses, 30 minutes de travail (2 heures sur déclencheur), 2 000 000 de jetons lus, 200 000 jetons écrits ou 3 refus consécutifs. Cliquez sur **Continue** pour accorder un nouveau cycle.
- **Limites de déclenchement** : les déclencheurs lancent au plus 20 exécutions par Orb et par heure. Après 7 jours d’inactivité, Noura met tous les déclencheurs en pause jusqu’à votre réponse.
- **Arrêt d’urgence** : cliquez sur **Stop all Orbs** sous **Settings > Plugins > AI** pour révoquer d’un coup toutes les autorisations d’Orbs.

Si votre ordinateur s’éteint la nuit, les forfaits de synchronisation payants proposent **Keep Orbs running** sous **Settings > Plugins > AI > Keep running** (exécution sur les serveurs de Noura via des baux opaques de 45 secondes pendant que vos ordinateurs sont éteints), ou vous pouvez jumeler un ordinateur toujours allumé avec **Add runner** en comparant son code de jumelage à 8 chiffres.

## Étapes suivantes

Branchez des fournisseurs, déclenchez des Orbs après vos réunions ou consultez le modèle de menaces.

- Configurez fournisseurs et clavardages dans [Clavardage IA et fournisseurs](/fr/docs/guide/ai-chat/).
- Déclenchez des Orbs sur `transcription.finished` dans [Transcription de réunions](/fr/docs/guide/meeting-transcription/).
- Consultez les règles de capacités dans [Aperçu des extensions](/fr/docs/plugins/overview/) et [Architecture et sécurité](/fr/docs/reference/architecture-and-security/).
