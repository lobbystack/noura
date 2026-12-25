---
title: Architecture et sécurité
navLabel: Architecture et sécurité
description: Comment Noura sépare les crates du cœur, les extensions isolées, les environnements IA et la synchronisation chiffrée, ainsi que son modèle de menaces.
tab: reference
group: Référence et aide
order: 2
contentType: Conceptual
---

Noura traite les fichiers sur le disque comme l’unique état canonique, SQLite comme un cache reconstructible, et place les fonctionnalités dans des extensions WebAssembly isolées dès que le bac à sable le permet. Les fonctions locales ne dépendent jamais du nuage, et l’interface de bureau, les extensions et le serveur MCP appellent tous des services Rust partagés.

## Frontières entre crates

Chaque crate de l’espace de travail assume une seule responsabilité afin que le code d’interface ne porte aucune logique métier et que le serveur de synchronisation ne voie jamais de texte en clair.

| Crate | Responsabilité |
| --- | --- |
| `workspace-format` | Analyse, validation et sérialisation canonique indépendantes de la plateforme, sans dépendance I/O ni base de données. |
| `local-core` | Résolution sûre des chemins, écritures atomiques, index SQLite FTS, surveillance, rapprochement, identifiants OS et mandataire sortant. |
| `app-core` | Comportement produit, service d’extensions et état de vue indépendant de l’interface. |
| `app-ui` | Écrans egui et kit de widgets affichant les arbres de vue d’extensions via `app-core`. |
| `editor-core` | Tampon Markdown, analyse et règles d’affichage découplés de l’interface ; délègue les notes texte en direct à `collab-sandbox`. |
| `speech` | Capture audio, trait vocal local, téléchargements de modèles et collage dans d’autres applications. |
| `orb-runtime` | Dossiers temporaires par exécution, politique de bac à sable, enveloppe sandbox OS et sondes d’outils pour les commandes d’Orbs. |
| `plugin-host` / `plugin-sdk` | Exécuteur Wasmtime vérifiant les capacités, plus définitions WIT et SDK auteur en Rust. |
| `collab-sandbox` | Bac à sable Wasmtime validant les mises à jour `yrs` distantes avant qu’elles n’atteignent l’éditeur ou le disque. |
| `mcp-server` | Adaptateur MCP stdio enveloppant les services de `app-core` sans dupliquer de règles métier. |
| `sync-protocol` / `sync-key-envelope` | Encodage réseau, vérification Ed25519, chaînes d’appareils et enveloppes de clés X-Wing. |
| `sync-server` / `sync-store` | API HTTP, comptes, limites de débit, téléversement de blobs, traits de stockage partagés et pilotes SQLite/PostgreSQL. |

## Cœur ou extension

Les fonctionnalités officielles (`calendar`, `chat`, `dictation`, `graph`, `orbs`, `projects`, `tasks` et `transcription` sous `crates/plugins/`) se compilent en WebAssembly contre la même frontière `noura:plugin` que les extensions tierces. Toute nouvelle fonction choisit la première voie qui convient :

1. Construire comme extension sur les interfaces `noura:plugin` existantes (`tasks`, `projects`, `calendar`).
2. Ajouter une interface WIT protégée par capacité afin que la fonction reste une extension (`events` pour `transcription`).
3. Placer uniquement le moteur privilégié dans une crate du cœur sans interface derrière une capacité (`crates/speech` au service de `dictation` et `transcription`).
4. Ajouter du code au cœur uniquement pour ce que le bac à sable ne peut fondamentalement pas fournir, avec un ADR documentant ce choix.

Six exigences imposent du code dans le cœur :

- Intégration matérielle ou bureau du système : micro, GPU, raccourcis globaux, barre des menus et notifications.
- Bibliothèques natives impossibles à compiler dans le bac à sable d’extension.
- Travail dépassant `1s` par appel ou tournant en continu entre les appels.
- Secrets et limites de sécurité qu’une extension ne doit jamais pouvoir lever elle-même.
- État propre à l’appareil devant répondre même si une extension est désactivée dans l’espace ouvert.
- Travail synchrone dans une image d’interface ou un gestionnaire de frappe.

## Durabilité locale et profils d’identifiants

Les mutations durables écrivent d’abord dans un fichier temporaire voisin, appellent `fsync` sur le fichier et son dossier parent, puis seulement mettent SQLite à jour. Les reconstructions remplissent `index.sqlite.next` et copient les pages dans `index.sqlite` dans une seule transaction via l’API de sauvegarde SQLite afin que des processus concurrents comme `noura-mcp` ne voient jamais de journal WAL incohérent. Les mises à jour de clavardage préparent des intentions en deux fichiers dans `.noura/chat-mutations/`, et les suppressions vont à la corbeille OS avec `.noura/trash/` en secours.

Chaque dossier de données d’application garde un `profile.json` contenant un identifiant de profil base32 stable de 26 caractères. `local-core` compose les noms de service d’identifiants OS sous la forme `org.noura.sync.v2.<id>` et `org.noura.ai.<id>`, isolant les profils copiés ou distincts afin qu’une déconnexion n’efface que les éléments du profil concerné.

## Frontières de confiance et modèle de menaces

Noura traite les fichiers de l’espace, le frontmatter, les résultats web, les sorties d’IA, les charges utiles d’extensions et les arguments MCP comme des entrées non fiables. Les logiciels malveillants exécutés sous votre utilisateur OS, une personne utilisant votre machine déverrouillée et l’épuisement local des ressources sortent du périmètre.

| Frontière | Contrôle livré |
| --- | --- |
| Secrets | Stockés dans le trousseau OS sous des noms de service cloisonnés par profil ; jamais transmis aux extensions, fichiers, SQLite ou journaux. |
| Fichiers de l’espace | Refuse traversées, chemins absolus, liens symboliques en mutation, écritures `.noura` par extensions ou MCP et écritures d’objets `AGENTS.md` / `.agents` ; vérifie les révisions BLAKE3 attendues. |
| Extensions | Bac à sable Wasmtime (`256 MiB`, `1s` CPU / `120s` total), blocage WASI, approbations par appareil stockées hors de l’espace, listes blanches d’hôtes HTTPS. |
| Fournisseurs d’IA | Points d’accès HTTPS (ou HTTP en boucle locale), clés injectées uniquement au moment de la requête, messages d’erreur fixes renvoyés aux extensions. |
| Accès web | HTTPS uniquement, bloque les IP privées, locales et de métadonnées à chaque résolution et redirection, plafond de `5 MiB` par réponse, sans témoins ni historique de navigateur. |
| Orbs et exécutions contaminées | Autorisations d’appareil signées épinglant les capacités des Orbs ; contenu non fiable marquant les exécutions pour demander confirmation avant exfiltration ; budgets bornant les dérives (50 réponses, 30 min ou 2 h sur déclencheur, 3 refus consécutifs). |
| Bac à sable de code | Bac à sable OS (Seatbelt, bubblewrap ou conteneurs Windows) sur dossiers temporaires en copie sur écriture, plus mandataire sortant local par commande vérifiant hôtes et IP. |
| Collaboration en direct | Les mises à jour `yrs` distantes passent par `collab-sandbox` avant de toucher l’éditeur ou le disque. |
| Mises à jour | Signées avec la clé minisign de Noura avant installation. |
| Synchronisation et baux d’exécution | Chiffrement de bout en bout avec X-Wing + XChaCha20-Poly1305 ; baux opaques expirant après `45s` sans renouvellement, et blobs d’exécution expirant 24 h après fermeture du bail. |

## Limites connues

Les versions actuelles présentent ces limites connues :

- Injection d’invite : aucun modèle de langage ne refuse de manière fiable toutes les instructions hostiles. Les classes d’approbation, contrôles d’exécutions contaminées, autorisations signées, bacs à sable et journaux d’annulation limitent les dégâts, et la détection de texte de l’espace reste heuristique sur le texte en clair.
- Courses critiques de liens symboliques locaux : les chemins de mutation vérifient les liens symboliques avant d’écrire, mais un autre processus local pourrait remplacer un dossier parent en parallèle.
- Secret Service sous Linux : copier votre dossier personnel copie les clés de synchronisation stockées dans Secret Service ; traitez toute copie comme un appareil actif et révoquez-la en cas d’exposition.
- Pages de partage servies par le navigateur : le serveur de synchronisation sert le code web des liens de partage et invitations ; un serveur compromis pourrait altérer les clés ouvertes dans le navigateur.
- Trousses de récupération : toute personne détenant une trousse de récupération et son secret peut lire les données synchronisées jusqu’à la révocation de cette identité de récupération.

Pour les notes d’architecture complètes, consultez [docs/architecture/](https://github.com/lobbystack/noura/tree/main/docs/architecture). Pour revoir toutes les frontières livrées et prévues ou signaler une vulnérabilité, consultez [docs/security/threat-model.md](https://github.com/lobbystack/noura/blob/main/docs/security/threat-model.md) et [SECURITY.md](https://github.com/lobbystack/noura/blob/main/SECURITY.md).
