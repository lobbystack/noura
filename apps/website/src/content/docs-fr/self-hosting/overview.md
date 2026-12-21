---
title: Aperçu de l’auto-hébergement
navLabel: Aperçu
description: Déployez le serveur de synchronisation sous licence MIT avec Docker, Dokploy ou le binaire autonome sur SQLite ou PostgreSQL.
tab: self-hosting
group: Auto-hébergement
order: 1
contentType: How-to
---

Exécutez un seul binaire `sync-server` accompagné d’un dossier de données pour héberger vous-même la synchronisation chiffrée. Sans URL de base de données, le serveur stocke son état dans SQLite au sein de ce dossier pour une instance unique. Avec une URL PostgreSQL et un compartiment compatible S3, vous pouvez lancer plusieurs instances devant la même base. Le serveur ne conserve que du texte chiffré et des métadonnées de routage, tandis que vos appareils gardent toutes les clés de contenu.

> [!NOTE] Tout client distant exige HTTPS : définissez donc `NOURA_PUBLIC_ORIGIN` pour toute adresse hors boucle locale.

## Choisir votre mode de stockage

Prenez SQLite pour un seul serveur ou PostgreSQL si vous voulez faire évoluer le service horizontalement et partager l’état entre plusieurs instances.

| Mode | Base de données | Stockage des blobs | Instances |
| --- | --- | --- | --- |
| Nœud unique | SQLite dans `NOURA_DATA_DIR` | Dossier local `blobs/` ou S3 | Une instance |
| Multinœud | PostgreSQL via `NOURA_DATABASE_URL` | Compartiment partagé compatible S3 | Plusieurs instances |

## Exécuter avec Docker

L’image de conteneur embarque le binaire statique `sync-server` et le module WebAssembly `account-web` requis pour les clés d’accès et les liens de partage. Construisez-la depuis la racine du dépôt et montez un volume persistant sur `/data`.

```sh
docker build -f crates/sync-server/Dockerfile -t noura-sync-server .
docker run -d --name noura-sync \
  -v noura-data:/data -p 8080:8080 \
  -e NOURA_PUBLIC_ORIGIN=https://sync.example.com \
  -e NOURA_ALLOWED_EMAILS=you@example.com \
  -e NOURA_SMTP_URL=smtp://user:your_smtp_password_here@mail.example.com \
  noura-sync-server
```

Le conteneur écoute sur `0.0.0.0:8080`, tourne sous l’UID 10001 (`noura`) et vérifie sa santé avec `sync-server healthcheck`. Son point d’entrée exécute `migrate` avant `serve` afin qu’un volume vide s’initialise automatiquement. Sur les hôtes qui montent les nouveaux volumes en tant que `root`, démarrez le conteneur en `root` ; le point d’entrée transfère la propriété de `/data` à `noura` puis abaisse ses privilèges avant de lancer le serveur.

## Déployer avec Dokploy

Le dépôt fournit `.dokploy/docker-compose.sync-v2.yml`, qui configure l’image, le volume, la limite de descripteurs de fichiers (`nofile: 4096`) et un délai d’arrêt de `40s` sans intégrer de secrets ni de noms d’hôte.

1. Créez un service Compose à partir du dépôt et pointez vers `.dokploy/docker-compose.sync-v2.yml`.
2. Définissez `NOURA_PUBLIC_ORIGIN`, `NOURA_ALLOWED_EMAILS`, `NOURA_MAIL_FROM` ainsi que `NOURA_SMTP_URL` ou `NOURA_RESEND_API_KEY` dans l’environnement du service.
3. Rattachez votre domaine HTTPS à `sync-server` sur le port de conteneur `8080`.
4. Déployez le service.

Le fichier Compose fixe `NOURA_TRUSTED_PROXY_HEADER` à `x-real-ip` parce que Traefik réécrit cet en-tête à chaque requête, et n’expose aucun port hôte afin que seul Traefik atteigne le serveur. Si vous placez un autre mandataire devant Traefik, mettez cet en-tête à jour pour correspondre au mandataire externe. Pour utiliser PostgreSQL au lieu de SQLite, définissez `NOURA_DATABASE_URL` et `NOURA_SERVER_SECRET` et conservez exactement le même secret entre les déploiements.

## Exécuter directement le binaire

Compilez le serveur avec Cargo et les fichiers `account-web` avec le script d’aide lorsque vous tournez hors Docker. La CI cible `x86_64-unknown-linux-musl` pour produire un binaire entièrement statique.

```sh
cargo build -p sync-server --release
scripts/build-account-web.sh /opt/noura/account-web
sync-server migrate --data /var/lib/noura
NOURA_ACCOUNT_WEB_DIR=/opt/noura/account-web \
  sync-server serve --data /var/lib/noura --listen 127.0.0.1:8080
```

`serve` refuse de démarrer sur une base que `migrate` n’a pas encore mise à niveau. Les clés d’accès et la visionneuse de partage chiffrée ne se chargeront pas si `NOURA_ACCOUNT_WEB_DIR` ne pointe pas vers le dossier `account-web` compilé.

## Commandes

Chaque commande respecte `NOURA_DATA_DIR`, `NOURA_DATABASE_URL` et `NOURA_LISTEN`, et les drapeaux explicites prennent le pas sur ces variables.

| Commande | Rôle |
| --- | --- |
| `migrate` | Crée ou met à jour la base ; crée `server-secret` lors de la première exécution SQLite. |
| `serve` | Lance HTTP et la synchronisation temps réel jusqu’à l’interruption, puis draine les requêtes en cours jusqu’à `30s`. |
| `healthcheck` | Interroge `GET /v2/ready` et quitte avec `0` si une écriture réussit en moins de `5s`. |
| `backup --to FILE` | Copie une base SQLite active et écrit son secret correspondant dans `FILE.secret`. |
| `restore --from FILE` | Restaure une sauvegarde SQLite et un `--secret FILE` facultatif dans `--data DIR`. |
| `mark-restored` | Fait avancer la génération de restauration après une restauration PostgreSQL ou une copie manuelle. |
| `blobs migrate-to-s3` | Copie les segments de blobs sur disque vers S3, vérifie chaque empreinte et supprime les copies locales. |
| `billing grandfather --plan PLAN` | Assigne un forfait conservé aux comptes existants avant d’activer la facturation. |
| `billing announce-price` | Planifie un changement de prix au moins 30 jours à l’avance et met en file les avis aux abonnés. |
| `version` | Affiche la version du binaire et les bibliothèques liées. |

## Sauvegarder et restaurer

Sauvegardez ensemble la base de données, le secret serveur de 32 octets et le stockage de blobs, car perdre le secret serveur rend chaque identifiant de compte inaccessible.

```sh
sync-server backup --to /backups/noura-2026-10-31.sqlite3 --data /var/lib/noura
```

`backup` fonctionne en toute sécurité pendant que SQLite est en ligne et marque la copie pour que `serve` refuse de l’ouvrir directement. Pour restaurer SQLite, arrêtez `serve` et lancez `restore` :

```sh
sync-server restore --from /backups/noura-2026-10-31.sqlite3 --data /var/lib/noura
```

Si l’ancien fichier SQLite est illisible, `restore` le met de côté sous `sync.sqlite3.damaged-<timestamp>` et affiche son chemin. `serve` peut redémarrer dès que la commande affiche la nouvelle génération de restauration pendant que la vérification des blobs se termine. Sur PostgreSQL, utilisez `pg_dump` ou `pg_basebackup`, conservez le secret serveur avec chaque sauvegarde et lancez `mark-restored` avant de redémarrer `serve` après toute restauration ou bascule asynchrone.

Lors d’une vérification après restauration, les objets absents de la base passent sous un préfixe `quarantine` et y restent 7 jours avant suppression ; ceux qui réapparaissent dans la base reviennent en place. Les clients restent arrêtés face à une base restaurée jusqu’à ce que `restore` ou `mark-restored` fasse avancer la génération de restauration. Lorsque l’état signé est perdu, demandez aux utilisateurs d’utiliser Reset devices ou Set up sync again, et prévoyez la reconnexion des sessions créées après la sauvegarde.

## Vérifier l’état du serveur

Pointez votre orchestrateur vers `sync-server healthcheck` ou `GET /v2/ready` pour confirmer que le stockage accepte les écritures. `GET /v2/ready` ne demande aucune session, n’est pas limité en débit, effectue une vraie écriture au plus une fois toutes les `2s` et renvoie HTTP 200 lorsque tout fonctionne. `GET /v2/limits` lit uniquement en mémoire et confirme que le processus répond sans tester la base de données.

Exécutez le serveur sous un superviseur qui le relance en cas de sortie. Il s’arrête avec une erreur si la base passe à une autre génération de restauration ou si le fil d’écriture SQLite s’interrompt. Les journaux quotidiens sont conservés 14 jours sous `logs/` dans le dossier de données et n’enregistrent que les modèles de route, identifiants de requête et codes HTTP. Chaque journal cesse d’accepter les lignes de requête à `64 MiB`, puis continue d’écrire avertissements et erreurs jusqu’à `128 MiB`.

Consultez ensuite chaque variable d’environnement dans [Configuration du serveur](/fr/docs/self-hosting/configuration/). Le manuel d’exploitation complet se trouve aussi dans [docs/self-hosting.md](https://github.com/lobbystack/noura/blob/main/docs/self-hosting.md), et le protocole réseau dans [docs/workspace-format/sync-v2.md](https://github.com/lobbystack/noura/blob/main/docs/workspace-format/sync-v2.md).
