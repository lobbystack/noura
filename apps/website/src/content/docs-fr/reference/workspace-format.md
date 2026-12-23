---
title: Format de l’espace de travail
navLabel: Format de l’espace
description: Aperçu de la structure v1 basée sur des fichiers, du Markdown géré, des dossiers de métadonnées et du protocole de synchronisation v2.
tab: reference
group: Référence et aide
order: 1
contentType: Reference
---

Un espace de travail Noura est un dossier ordinaire contenant `.noura/workspace.yaml`. Les fichiers Markdown munis d’un frontmatter géré valide deviennent des objets typés de l’espace ; tous les autres fichiers restent normaux et modifiables librement par d’autres éditeurs, Git ou des scripts. `crates/workspace-format` constitue l’unique analyseur et sérialiseur de ce format, validé contre des fichiers de référence partagés.

## Manifeste de l’espace de travail

`.noura/workspace.yaml` conserve l’identité de l’espace et les modules actifs afin que la racine reste réservée à vos fichiers.

```yaml
id: workspace_01k00000000000000000000000
format_version: 1
created: 2026-08-27T18:00:00Z
updated: 2026-08-27T18:00:00Z
enabled_plugins:
  - calendar
  - dictation
  - graph
  - projects
  - tasks
  - transcription
ignore: []
```

Un espace tire son nom d’affichage du nom de son dossier : renommer le dossier renomme l’espace. `enabled_plugins` contient des identifiants en minuscules triés et dédoublonnés (64 caractères maximum). Les identifiants inconnus sont conservés pour compatibilité future. Les identifiants `folders`, `notes` et `sync` sont réservés aux composants intégrés de Noura ; `sync` active la synchronisation chiffrée sur ce réplica, et aucune extension ne peut déclarer l’un de ces trois noms.

## Markdown géré et enveloppe d’objet

Tout fichier Markdown portant des clés `id` et `type` valides dans son frontmatter est classé comme objet géré. Les identifiants associent le préfixe de type en minuscules, `_` et un ULID en minuscules. Les horodatages suivent RFC 3339 en UTC ; les dates utilisent `YYYY-MM-DD` pour les journées entières ou RFC 3339 avec décalage horaire explicite pour les événements à heure fixe.

```markdown
---
id: task_01k00000000000000000000000
type: task
status: todo
priority: medium
project: '[[Release 0.3]]'
due: 2026-09-04
created: 2026-08-27T18:00:00Z
updated: 2026-08-27T18:00:00Z
---

Résumer les changements visibles pour les utilisateurs.
```

Le titre d’un objet est son nom de fichier sans `.md`, sauf pour les clavardages, qui gardent une clé `title` dans le frontmatter. Sans `id`, un fichier reste non géré jusqu’à adoption. Les fichiers au frontmatter mal formé restent intacts et consultables en texte brut ; les identifiants en double restent intacts et bloquent les mutations par identifiant avec `identity_conflict` jusqu’à résolution.

Lors d’un enregistrement sur un fichier existant, Noura ne réécrit que ce qui a changé. Le frontmatter inchangé garde exactement ses octets et commentaires, et le corps inchangé garde ses octets et fins de ligne. Les BOM et sauts de ligne finaux absents restent inchangés. Quand les propriétés d’un type enregistré changent, le frontmatter est sérialisé dans l’ordre du schéma suivi des clés inconnues triées alphabétiquement.

Les nouveaux objets vont par défaut dans des dossiers au pluriel avec majuscule initiale comme `Notes/Titre.md` ou `Tasks/Titre.md` (les projets utilisent `Projects/Titre/Titre.md`). La normalisation retire séparateurs de chemin, caractères de contrôle, points en début ou fin et caractères interdits sur macOS ou Windows, limite les noms à 200 caractères et ajoute `_` aux noms de périphériques Windows comme `CON` ou `NUL`.

## Liens, révisions et métadonnées

Les liens wiki suivent les formes `[[Titre]]`, `[[Dossier/Titre]]`, `[[Titre#Section|libellé]]`, `[[Titre#^bloc]]` et les intégrations `![[Titre]]`, aussi bien dans le corps que dans les valeurs de propriétés. Déplacer ou renommer un objet met à jour les liens entrants selon son identifiant stable, même en cas de renommage hors de Noura. Les rétroliens viennent uniquement de l’index SQLite dérivé ; les mentions non liées lisent au plus 1 000 fichiers et renvoient au plus 200 correspondances.

Chaque mutation vérifie l’empreinte BLAKE3 des octets actuels du fichier comme révision attendue afin de ne jamais écraser silencieusement une modification externe.

| Chemin | Synchronisé | Rôle |
| --- | --- | --- |
| `.noura/workspace.yaml` | Local | Identifiant d’espace, version du format, `enabled_plugins` et `ignore`. |
| `.noura/settings/<plugin-id>.yaml` | Oui | Réglages d’extension liés à l’espace (et `noura.yaml` du cœur). |
| `.noura/grants/` et `.noura/approvals/` | Oui | Autorisations signées d’Orbs et approbations par appel. |
| `.noura/history/` | Non | Instantanés Markdown et éditeur brut déplacés lors de la récupération de conflits. |
| `.noura/chat-mutations/` | Non | Intentions d’écriture atomique en deux fichiers pour les mises à jour de clavardage. |
| `.noura/undo/<run-id>/` | Non | Copies locales d’annulation nettoyées après 30 jours ou au-delà de `500 MB`. |
| `.noura/sync/<device-id>/` | Non | État du journal de synchronisation par appareil. |
| `.noura/trash/` | Non | Corbeille de secours si la corbeille du système n’est pas disponible. |
| `.agents/skills/<name>/` | Oui | Dossiers de compétences d’agent validés par `SKILL.md` et empreintes BLAKE3. |
| `.noura-domain` | Oui | Marqueur déclarant la racine d’un domaine de synchronisation restreint. |

Les index de recherche SQLite, verrous, réglages de fournisseurs et identifiants OS ne vivent jamais dans le dossier d’espace de travail.

## Clavardages, compétences et Orbs

Les clavardages vivent à `Chats/<slug>--<short-id>/chat.md`, avec les messages sous `messages/YYYY-MM-DD/chat-message_<ulid>.md`. Les clavardages éphémères portent `retention: ephemeral` et `retention_days: 30` puis partent à la corbeille une fois inchangés et expirés ; les clavardages permanents fixent `retention: permanent`.

Les compétences vivent dans `.agents/skills/<nom>/` avec un `SKILL.md` déclarant `name` et `description`. Chaque dossier est haché avec BLAKE3 (hors `.DS_Store`, `Thumbs.db` et `desktop.ini` ; liens symboliques, plus de 500 fichiers ou plus de `20 MiB` sont bloqués) et suivi dans `.noura/settings/noura.yaml`. Tout changement local ou synchronisé désactive la compétence jusqu’à révision et réactivation.

Les Orbs vivent sous `Orbs/<titre>/<titre>.md` (`type: orb`) à côté de `Memory.md`, `Heartbeat.md` et `Runs/YYYY-MM-DD/orb-run_<ulid>.md`.

## Protocole de synchronisation chiffrée v2

Le protocole de synchronisation v2 a été validé le 2026-10-21 et remplace l’ancien protocole v1 non pris en charge sans chemin de migration. Chaque corps de requête ou de réponse reste à `1 MiB` ou moins, et les textes chiffrés utilisent le remplissage Padmé pour masquer les tailles exactes en clair.

| Usage | Primitive | Crate |
| --- | --- | --- |
| Signatures | Ed25519 (`verify_strict`) | `ed25519-dalek` |
| Enveloppement de clés | HPKE mode base avec X-Wing (ML-KEM-768 + X25519), HKDF-SHA256, ChaCha20Poly1305 | `hpke` |
| Chiffrement des enregistrements | XChaCha20-Poly1305 (nonce aléatoire de 24 octets) | `chacha20poly1305` |
| Chiffrement des pièces jointes | STREAM (`StreamBE32`) sur XChaCha20-Poly1305 | `aead-stream` |
| Hachage et KDF | BLAKE3 (`hash`, `keyed_hash`, `derive_key`) | `blake3` |
| Corps texte en direct | Format de mise à jour `yrs` v1 (avec correctif de paires de substituts) | `yrs` |

Le serveur conserve le texte chiffré, des identifiants aléatoires `rid`, des drapeaux de suppression en clair, des longueurs rembourrées, les changements de politique des membres et des métadonnées de routage. Il ne conserve jamais les types d’objets, noms de fichiers ni contenus en clair. Les clients détectent les entrées supprimées, réordonnées, rejouées ou divergentes ainsi que les retours arrière.

Lisez les spécifications complètes dans [docs/workspace-format/v1.md](https://github.com/lobbystack/noura/blob/main/docs/workspace-format/v1.md) et [docs/workspace-format/sync-v2.md](https://github.com/lobbystack/noura/blob/main/docs/workspace-format/sync-v2.md), ainsi que les vecteurs de test partagés dans [docs/workspace-format/fixtures/](https://github.com/lobbystack/noura/tree/main/docs/workspace-format/fixtures).
