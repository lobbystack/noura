---
title: Clavardage IA et fournisseurs
navLabel: Clavardage IA et fournisseurs
description: Activez l’extension Chat, connectez plus de 300 fournisseurs infonuagiques, ChatGPT Plus ou Pro, ou Ollama, configurez la recherche web et gérez les modes d’approbation.
tab: guide
group: IA et Orbs
order: 9
contentType: How-to
---

Les extensions **Chat** et **Orbs** ajoutent le clavardage d’espace de travail et les Orbs à Noura. Comme tout votre second cerveau personnel ou l’espace de votre entreprise vit en Markdown ordinaire dans un seul dossier, l’IA travaille dans le format qu’elle maîtrise le mieux. Dans ce dossier, elle peut créer et assigner des tâches, rédiger et mettre à jour de la documentation, organiser des projets, retenir des faits et vous aider à personnaliser Noura avec de nouvelles extensions.

Branchez une clé API parmi plus de 300 fournisseurs texte intégrés depuis `models.dev`, connectez-vous avec un forfait ChatGPT Plus ou Pro, ou lancez des modèles locaux hors ligne via Ollama ou un serveur compatible OpenAI. Vos clés API restent dans le trousseau de votre système d’exploitation, et le cœur de Noura vérifie chaque appel d’outil hors du bac à sable de l’extension.

## Activer l’extension Chat

Les nouveaux espaces gardent les extensions **Chat** et **Orbs** désactivées afin que Noura n’envoie jamais le contenu de votre dossier à un fournisseur avant que vous n’en configuriez un.

1. Ouvrez **Réglages > Extensions**.
2. Activez **Chat** pour l’espace courant.
3. Sélectionnez **Chat** dans **Réglages > Extensions** pour configurer fournisseurs, modèles actifs et recherche web. Les compétences et les contrôles des Orbs sont sous **Orbs**.

Tous les réglages d’IA vivent sous **Réglages > Extensions > Chat** et **Réglages > Extensions > Orbs**.

## Connecter un fournisseur d’IA

### Utiliser une clé de fournisseur infonuagique

Noura intègre le catalogue `models.dev` avec 303 fournisseurs texte. Onze fournisseurs natifs apparaissent en tête : **Anthropic**, **Cohere**, **DeepSeek**, **Fireworks AI**, **Google Gemini**, **Groq**, **Mistral**, **OpenAI**, **OpenRouter**, **Together AI** et **xAI**.

1. Ouvrez **Réglages > Extensions > Chat**.
2. Tapez un nom dans **Rechercher des fournisseurs** (ou choisissez une ligne vedette), puis cliquez sur la ligne pour la déplier.
3. Collez votre clé (par exemple `your_api_key_here`) dans **Clé API** et cliquez sur **Enregistrer la clé**.
4. Descendez jusqu’à **Modèles**, dépliez votre fournisseur et activez les modèles voulus dans les sélecteurs. Cliquez sur le bouton **Plus** d’une ligne pour choisir **Tout activer** ou **Tout désactiver**.

Noura enregistre vos clés directement dans le trousseau ou gestionnaire d’identifiants de votre système d’exploitation. Elles n’apparaissent jamais dans vos fichiers Markdown, index SQLite, journaux ou instantanés de synchronisation.

### Continuer avec ChatGPT Plus ou Pro

Si vous avez déjà un abonnement ChatGPT Plus ou Pro, vous pouvez l’utiliser à la place d’une clé API OpenAI.

1. Ouvrez **Réglages > Extensions > Chat** et dépliez **OpenAI**.
2. Cliquez sur **Se connecter avec ChatGPT**.
3. Terminez la connexion dans votre navigateur. Noura affiche **Forfait ChatGPT** sur la ligne et vous indique une fois que les requêtes sont décomptées de votre forfait.

Utilisez **Gérer l’utilisation** ou **Se déconnecter** dans la ligne **OpenAI** à tout moment.

### Utiliser Ollama ou un serveur personnalisé

Pour l’inférence hors ligne ou un point d’accès auto-hébergé, connectez Ollama ou n’importe quel serveur compatible OpenAI.

1. Ouvrez **Réglages > Extensions > Chat** et dépliez **Local ou personnalisé**.
2. Choisissez **Ollama** ou **Compatible OpenAI**.
3. Saisissez **Adresse** (laissez vide pour qu’Ollama utilise `http://localhost:11434/v1/`), entrez le nom **Modèle** et ajoutez éventuellement une **Clé API** pour un serveur personnalisé.
4. Cliquez sur **Enregistrer le fournisseur**.

Avec Ollama, le contexte de votre espace ne quitte jamais votre ordinateur.

## Configurer la recherche web

La recherche web est activée par défaut dans les clavardages et ne demande aucune clé API distincte. Si votre fournisseur offre une recherche intégrée, Noura l’utilise ; sinon elle passe par un bassin de recherche sans clé et cite les sources de chaque réponse. Désactivez **Recherche web** sous **Réglages > Extensions > Chat** pour couper l’accès web.

## Clavarder avec votre espace de travail

Ouvrez la page **Chat** dans le rail de navigation pour commencer un clavardage. Les clavardages ordinaires appartiennent à l’Orb par défaut et s’enregistrent en Markdown sous `Chats/<slug>--<short-id>/chat.md`, avec les messages sous `messages/YYYY-MM-DD/chat-message_<ulid>.md`.

Choisissez le niveau d’accès, le modèle et son effort de raisonnement dans la zone de message. Pour renommer un clavardage ou le faire supprimer après 30 jours (`retention: ephemeral`), ouvrez son menu dans la barre latérale.

## Modes d’approbation dans le clavardage

Le cœur de Noura vérifie chaque appel d’outil avant son exécution à partir de ce que l’outil déclare et de ce que l’appel touche, plutôt que du texte écrit par le modèle.

| Type d’appel | Auto (défaut) | Demander d’abord | Accès complet |
| --- | --- | --- | --- |
| **Lecture** | Exécuté | Exécuté | Exécuté |
| **Modification réversible** | Exécuté | Demande | Exécuté |
| **Lourd de conséquences** (suppression, hors périmètre, nouvel hôte, surface d’instructions, externe, non déclaré, dépense) | Demande | Demande | Exécuté, sauf **dépense**, qui demande |

Lorsqu’une action exige une confirmation, la fiche d’approbation (ou la liste **En attente** sur les pages **Chat** et **Orbs** et sur la page d’accueil **Fichiers**) place d’abord le focus sur **Refuser**. Cliquez sur **Autoriser** pour autoriser une fois, ou ouvrez son menu pour choisir **Autoriser pour cette exécution**, **Autoriser pendant 1 heure**, **Autoriser aujourd’hui** ou **Toujours autoriser** (quand un fichier Orb peut enregistrer le site ou l’autorisation).

## Étapes suivantes

Automatisez des tâches récurrentes avec des Orbs définis en fichiers, ou branchez des clients d’IA externes.

- Créez des routines planifiées ou déclenchées par événement dans [Orbs](/fr/docs/guide/orbs/).
- Connectez des assistants externes via stdio avec [Serveur MCP](/fr/docs/guide/mcp-server/).
- Lisez les limites de sécurité liées aux fournisseurs dans [Architecture et sécurité](/fr/docs/reference/architecture-and-security/).
