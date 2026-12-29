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

Comme chaque note, tâche, projet et enregistrement d’extension d’un dossier Noura est en Markdown ordinaire, les Orbs peuvent gérer directement votre second cerveau personnel ou votre espace d’entreprise. Lancez des Orbs selon un horaire, sur événement ou à la demande pour créer et assigner des tâches, rédiger et mettre à jour de la documentation, organiser des projets et enregistrer des faits dans `Memory.md`. En plus de ces routines, les Orbs peuvent vous aider à personnaliser Noura en créant de nouvelles extensions pour votre espace. En mode **Auto**, une extension que vous demandez dans un message s’installe sans confirmation. **Défaire les modifications** la retire, et **Réglages > Extensions** liste ses permissions. Choisissez **Demander d’abord** pour approuver chaque installation (voir [Créer une extension](/fr/docs/plugins/build/)).

## Créer et lancer un Orb

Activez l’extension **Orbs** dans **Réglages > Extensions** et configurez au moins un fournisseur avant de lancer des Orbs (voir [Clavardage IA et fournisseurs](/fr/docs/guide/ai-chat/)). Exécutez n’importe quel Orb manuellement avec **Exécuter** dans son menu, selon un horaire cron ou lorsqu’une extension émet un événement comme `transcription.finished`.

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

Vous pouvez aussi enregistrer des consignes réutilisables sous forme de compétences dans `.agents/skills/<nom>/` avec un fichier `SKILL.md` déclarant `name` et `description`. Activez ou désactivez chaque compétence sous **Réglages > Extensions > Orbs > Compétences**. Noura calcule l’empreinte BLAKE3 de chaque dossier et signale un frontmatter manquant, un nom de dossier différent, un lien symbolique, plus de 500 fichiers ou plus de `20 MiB` avant de charger la compétence. Toute modification locale ou synchronisée désactive la compétence jusqu’à votre révision et réactivation.

Chaque fichier Orb porte une autorisation de capacité signée par l’un de vos appareils sous `.noura/grants/`. Si une modification ou une extension élargit ce que l’Orb demande, Noura met l’Orb en pause et affiche chaque ajout (`+`) et retrait (`-`) jusqu’à ce que vous cliquiez sur **Approuver** ou **Garder en pause**.

> [!TIP] Chaque fichier créé, modifié ou supprimé par un Orb est sauvegardé sous `.noura/undo`, qui reste local et ne se synchronise jamais (nettoyé après 30 jours ou au-delà de `500 MB`). Pour restaurer les fichiers non modifiés depuis, ouvrez l’exécution depuis l’**Activité** de l’Orb et cliquez sur **Défaire les modifications**.

## Modes d’approbation : bac à sable ou Accès complet

Le cœur de Noura évalue chaque appel d’outil hors du bac à sable de l’extension selon le mode d’approbation de l’Orb et l’effet déclaré par l’outil.

- **Auto (défaut)** : les lectures et modifications réversibles approuvées s’exécutent automatiquement ; les actions lourdes de conséquences (suppressions, écritures hors périmètre, nouveaux hôtes, surfaces d’instructions, appels externes, outils non déclarés et dépenses) demandent confirmation.
- **Demander d’abord** : les lectures s’exécutent automatiquement, tandis que chaque modification et chaque action lourde de conséquences attendent votre approbation.
- **Accès complet** : exécute les lectures, modifications réversibles et actions lourdes de conséquences sans demander, sauf **dépense**, qui demande toujours.

Lorsqu’un Orb exécute des commandes shell, Noura applique un bac à sable système (Seatbelt sous macOS, bubblewrap sous Linux ou conteneurs Windows) sur des dossiers temporaires en copie sur écriture, ainsi qu’un mandataire sortant local qui vérifie hôtes et adresses IP. Les commandes lancées avec **Accès complet** contournent ce bac à sable système : n’accordez donc **Accès complet** qu’aux Orbs de confiance.

Lorsqu’une action demande confirmation, la fiche d’approbation (et la liste **En attente** sur les pages **Chat** et **Orbs** et sur **Fichiers**) place d’abord le focus sur **Refuser**. Choisissez **Autoriser** pour autoriser une fois, ou ouvrez son menu pour **Autoriser pour cette exécution**, **Autoriser pendant 1 heure**, **Autoriser aujourd’hui** ou **Toujours autoriser**.

## Exécutions contaminées et règle de deux

Un agent crée un risque d’exfiltration lorsqu’il combine des données privées de votre espace, un contenu externe non fiable et une communication sortante. Noura suit des étiquettes de contamination pour qu’une exécution ayant lu une entrée non fiable demande confirmation avant d’envoyer du texte de votre espace ailleurs.

Noura étiquette chaque résultat non fiable selon sa source :

- `web` : recherches web et pages récupérées
- `member` : fichiers modifiés en dernier par un autre compte dans un espace partagé (ou d’auteur inconnu lorsqu’il existe d’autres membres)
- `plugin` et `mcp` : sorties d’outils d’extensions et de MCP
- `command` : commandes ayant accédé au réseau, tourné sans bac à sable ou avec **Accès complet**, ou préparé un fichier étiqueté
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

> [!IMPORTANT] Le suivi de contamination de la règle de deux réduit le risque d’exfiltration sans constituer une barrière absolue. Une exécution n’ayant pas encore lu de contenu non fiable pourrait être détournée par du texte hostile dans vos propres notes, et la détection heuristique peut manquer des secrets découpés en très petits morceaux. Gardez le mode **Demander d’abord** pour les espaces sensibles.

## Budgets, déclencheurs et arrêt d’urgence

Des garde-fous encadrent les exécutions planifiées ou emballées :

- **Budgets par exécution** : une exécution se met en pause après 50 réponses, 30 minutes de travail (2 heures sur déclencheur), 2 000 000 de jetons lus, 200 000 jetons écrits ou 3 refus consécutifs. Cliquez sur **Continuer** pour accorder un nouveau cycle.
- **Limites de déclenchement** : les déclencheurs lancent au plus 20 exécutions par Orb et par heure. Après 7 jours d’inactivité, Noura met tous les déclencheurs en pause jusqu’à votre réponse.
- **Arrêt d’urgence** : cliquez sur **Arrêter tous les Orbs** sous **Réglages > Extensions > Orbs** pour révoquer d’un coup toutes les autorisations d’Orbs.

Les horaires et les événements lancent les Orbs pendant que Noura est ouvert sur votre ordinateur. Si des exécutions étaient prévues pendant que Noura était fermé, l’Orb les rattrape en une seule fois à la réouverture.

## Étapes suivantes

Branchez des fournisseurs, déclenchez des Orbs après vos réunions ou consultez le modèle de menaces.

- Configurez fournisseurs et clavardages dans [Clavardage IA et fournisseurs](/fr/docs/guide/ai-chat/).
- Déclenchez des Orbs sur `transcription.finished` dans [Transcription de réunions](/fr/docs/guide/meeting-transcription/).
- Consultez les règles de capacités dans [Aperçu des extensions](/fr/docs/plugins/overview/) et [Architecture et sécurité](/fr/docs/reference/architecture-and-security/).
