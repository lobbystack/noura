---
title: Configuration du serveur
navLabel: Configuration du serveur
description: Référence des variables d’environnement de sync-server, du stockage S3, des envois courriel, des limites de débit et de la facturation Polar facultative.
tab: self-hosting
group: Auto-hébergement
order: 2
contentType: Reference
---

`sync-server serve` lit toute sa configuration d’exécution dans des variables d’environnement. Les drapeaux de commande remplacent `NOURA_DATA_DIR`, `NOURA_DATABASE_URL`, `NOURA_LISTEN` et `NOURA_PUBLIC_ORIGIN`. Sans les variables de facturation facultatives, tous les comptes partagent les limites configurées ici.

## Réglages principaux

Ces variables contrôlent l’emplacement du stockage, l’écoute réseau, les listes d’adresses autorisées et les limites du processus.

| Variable | Défaut | Rôle |
| --- | --- | --- |
| `NOURA_DATA_DIR` | `data` | Dossier contenant les journaux, ainsi que SQLite et `server-secret` en mode SQLite. |
| `NOURA_LISTEN` | `127.0.0.1:8080` | Adresse et port d’écoute. |
| `NOURA_DATABASE_URL` | aucun | URL de connexion PostgreSQL ; à omettre pour utiliser SQLite. |
| `NOURA_SERVER_SECRET` | aucun | Secret serveur PostgreSQL en 64 chiffres hexadécimaux. |
| `NOURA_SERVER_SECRET_FILE` | aucun | Chemin vers un fichier contenant le secret serveur PostgreSQL. |
| `NOURA_PUBLIC_ORIGIN` | `http://localhost:{port}` en boucle locale | Origine HTTPS publique utilisée par les clients. |
| `NOURA_ALLOWED_EMAILS` | vide | Adresses courriel séparées par des virgules autorisées à s’inscrire, ou `*` pour tout le monde ; vide n’accepte personne. |
| `NOURA_ACCOUNT_WEB_DIR` | aucun | Dossier contenant la compilation `account-web` ; le conteneur fixe `/usr/share/noura/account-web`. |
| `NOURA_TRUSTED_PROXY_HEADER` | aucun | En-tête défini par votre mandataire inverse pour l’IP cliente, par exemple `x-real-ip`. |
| `NOURA_MAX_CONNECTIONS` | `1024` | Nombre maximal de connexions ouvertes, canaux temps réel inclus ; les suivantes attendent en file. |

Un `*` mélangé à des adresses précises dans `NOURA_ALLOWED_EMAILS` est ignoré afin qu’une faute de frappe n’ouvre pas l’inscription par accident. Gardez la limite de descripteurs de fichiers du processus au-dessus de `NOURA_MAX_CONNECTIONS`.

## Envoi de courriels

L’inscription et la connexion par courriel exigent une URL SMTP ou une clé API Resend. Si les deux sont définies, `NOURA_SMTP_URL` l’emporte.

| Variable | Défaut | Rôle |
| --- | --- | --- |
| `NOURA_MAIL_FROM` | `Noura <noura@localhost>` | Adresse d’expédition pour les courriels de connexion et d’avis de forfait. |
| `NOURA_SMTP_URL` | aucun | URL de connexion au serveur SMTP. |
| `NOURA_RESEND_API_KEY` | aucun | Clé API HTTPS Resend, utilisée si `NOURA_SMTP_URL` n’est pas définie. |
| `NOURA_RESEND_ENDPOINT` | défaut Resend | URL de point d’accès personnalisée pour une API compatible Resend. |

## Secret serveur et PostgreSQL

Les identifiants de compte dérivent d’un secret serveur de 32 octets, et la base conserve une vérification de clé que `serve`, `migrate`, `restore` et `mark-restored` contrôlent au démarrage. En mode SQLite, le premier `migrate` crée `server-secret` dans `NOURA_DATA_DIR`, et fournir `NOURA_SERVER_SECRET` ou `NOURA_SERVER_SECRET_FILE` provoque une erreur. En mode PostgreSQL, générez un secret avec `openssl rand -hex 32` et passez exactement la même valeur à chaque instance.

```sh
export NOURA_DATABASE_URL="postgres://noura:your_db_password_here@db.internal:5432/sync?sslmode=require"
export NOURA_SERVER_SECRET="$(openssl rand -hex 32)"
sync-server migrate
```

Trois règles PostgreSQL protègent la confidentialité et la cohérence :

- Laissez `track_commit_timestamp` désactivé ; `serve` refuse de démarrer s’il est activé.
- Gardez une rétention WAL courte et évitez l’archivage WAL si vous ne voulez pas conserver d’horodatages de validation sur disque.
- Utilisez la réplication synchrone pour les bascules afin qu’un nœud de secours promu ne perde aucun enregistrement validé.

## Rétention, quotas et cache de politiques

Ces plafonds en octets encadrent l’historique conservé, le stockage par espace et la vérification des politiques en mémoire.

| Variable | Défaut | Rôle |
| --- | --- | --- |
| `NOURA_RETAINED_BYTES` | `1073741824` (`1 GiB`) | Volume d’historique conservé derrière le point de contrôle de chaque domaine avant élagage. |
| `NOURA_WORKSPACE_QUOTA_BYTES` | illimité | Quota de données actives, changements de politique et lots d’époque par espace. |
| `NOURA_POLICY_CACHE_BYTES` | `268435456` (`256 MiB`) | Budget mémoire approximatif pour les chaînes de politiques vérifiées en cache. |

Un espace comptant 20 membres et 200 changements de politique consomme environ `25 MiB` de cache. Un espace de 50 membres à 3 appareils chacun et 1 000 changements de politique consomme environ `300 MiB` ; lorsqu’une chaîne dépasse le cache, le serveur la revérifie par requête, ce qui a pris `0.4s` lors de nos essais. Augmentez `NOURA_POLICY_CACHE_BYTES` si vous hébergez de grands espaces partagés.

## Stockage objet (S3, R2 et OVH)

Les segments de blobs vivent sous `blobs/` dans `NOURA_DATA_DIR` tant que `NOURA_S3_BUCKET` n’est pas défini. L’authentification et la région suivent les variables AWS standards : `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, `AWS_REGION` (`us-east-1` par défaut), ainsi que `AWS_SESSION_TOKEN` ou les rôles d’instance en option.

| Variable | Défaut | Rôle |
| --- | --- | --- |
| `NOURA_S3_BUCKET` | aucun | Nom du compartiment stockant les segments chiffrés de `1 MiB`. |
| `NOURA_S3_ENDPOINT` | défaut AWS | URL de point d’accès personnalisé pour un service compatible S3. |
| `NOURA_S3_VIRTUAL_HOSTED` | `false` | Accepte `true`, `1`, `false` ou `0` ; active l’adressage par sous-domaine si `true`. |

Avec un point d’accès personnalisé, `sync-server` utilise par défaut des URL de type chemin (`https://endpoint/bucket`), que Cloudflare R2 accepte avec `AWS_REGION=auto`. Des fournisseurs comme OVH Object Storage exigent des URL en hôte virtuel (`https://bucket.endpoint_host`) :

```sh
NOURA_S3_BUCKET=your_bucket_name_here
NOURA_S3_ENDPOINT=https://s3.us-east-va.io.cloud.ovh.us
NOURA_S3_VIRTUAL_HOSTED=true
AWS_REGION=us-east-va
AWS_ACCESS_KEY_ID=your_access_key_id_here
AWS_SECRET_ACCESS_KEY=your_secret_access_key_here
```

Pour migrer un stockage disque existant vers S3, arrêtez `serve`, exportez les mêmes variables `NOURA_S3_*` et `AWS_*`, puis lancez :

```sh
sync-server blobs migrate-to-s3 --data /var/lib/noura
```

La commande vérifie l’empreinte BLAKE3 de chaque segment avant de supprimer la copie locale et reprend proprement en cas d’interruption. Gardez `NOURA_S3_BUCKET` défini au redémarrage de `serve`.

## Limites de débit

Les limites par défaut permettent à un nouvel appareil de charger 100 000 objets et `10 GB` de pièces jointes en une vingtaine de minutes. Chaque variable accepte un entier, et les compteurs partagent un seul quota entre toutes les instances PostgreSQL.

| Variable | Défaut | Portée |
| --- | --- | --- |
| `NOURA_RATE_PUSHES_PER_SECOND` | `10` | Envois par appareil. |
| `NOURA_RATE_PUSH_BYTES_PER_MINUTE` | `67108864` (`64 MiB`) | Octets de corps d’envoi par appareil. |
| `NOURA_RATE_UPLOAD_BYTES_PER_MINUTE` | `536870912` (`512 MiB`) | Octets de téléversement de blobs par appareil. |
| `NOURA_RATE_READ_BYTES_PER_MINUTE` | `134217728` (`128 MiB`) | Octets de lecture (pull, chaînes, points de contrôle, politiques, clés) par appareil. |
| `NOURA_RATE_BOOTSTRAP_BYTES_PER_MINUTE` | `536870912` (`512 MiB`) | Octets `live`, `manifest` et plages de blobs par appareil. |
| `NOURA_RATE_OTHER_REQUESTS_PER_MINUTE` | `600` | Autres requêtes de synchronisation par appareil. |
| `NOURA_RATE_SIGN_IN_PER_MINUTE` | `30` | Autorisations d’appareils, liens magiques, clés d’accès et codes de réinitialisation par IP cliente. |

Gardez chaque limite en octets au-dessus de `1 MiB`, la taille maximale d’une requête ou réponse. Tout dépassement renvoie HTTP 429 avec `rate_limited` et `retry_after_seconds`, et les clients de bureau réessaient automatiquement.

## Mandataire inverse et connexions

Configurez `NOURA_TRUSTED_PROXY_HEADER` uniquement lorsqu’un mandataire inverse écrase ou complète l’en-tête à chaque requête sans que les clients puissent le contourner. Pour un en-tête de liste comme `x-forwarded-for`, le serveur lit la dernière entrée ajoutée par votre mandataire. Les clients IPv6 sont comptés par `/64`, et les compteurs de débit ne stockent qu’une empreinte salée de l’adresse.

Fixez le délai d’arrêt des conteneurs à au moins `40s` afin que le drainage de `30s` du serveur se termine proprement. Un serveur planté laisse son bail de stockage expirer automatiquement au bout de `90s`.

## Facturation Polar facultative

Laissez les variables Polar vides pour désactiver complètement la facturation. Pour vendre des forfaits hébergés via Polar comme marchand officiel, définissez ensemble les trois variables `NOURA_POLAR_*` principales et les trois variables `NOURA_MERCHANT_*` obligatoires.

| Variable | Défaut | Rôle |
| --- | --- | --- |
| `NOURA_POLAR_ACCESS_TOKEN` | aucun | Jeton d’organisation avec `products:read`, `checkouts:write`, `customer_sessions:write`, `subscriptions:write` et `refunds:write`. |
| `NOURA_POLAR_WEBHOOK_SECRET` | aucun | Secret webhook brut commençant par `whsec_`. |
| `NOURA_POLAR_PRODUCTS` | aucun | Paires `plan=product_id` séparées par des virgules pour `standard_year`, `standard_month`, `plus_year`, `plus_month`, `plus_100gb_year` et `plus_100gb_month`. |
| `NOURA_POLAR_API` | `https://api.polar.sh` | Base HTTPS de l’API Polar ; utilisez `https://sandbox-api.polar.sh` pour les tests. |
| `NOURA_MERCHANT_NAME` | aucun | Raison sociale affichée sur les pages de compte et les courriels de forfait. |
| `NOURA_MERCHANT_ADDRESS` | aucun | Adresse postale affichée sur les pages de compte et les courriels de forfait. |
| `NOURA_MERCHANT_EMAIL` | aucun | Courriel de soutien affiché sur les pages de compte et les courriels de forfait. |
| `NOURA_MERCHANT_PHONE` | aucun | Numéro de téléphone facultatif du vendeur. |
| `NOURA_TERMS_URL` | `https://noura.app/terms/` | URL des conditions anglaises liée dans les courriels de facturation. |
| `NOURA_TERMS_URL_FR` | `https://noura.app/fr/terms/` | URL des conditions françaises liée dans les courriels de facturation. |
| `NOURA_SIGN_UPS_PER_DAY` | `5` avec facturation, sinon illimité | Nouveaux comptes autorisés par IP cliente et par jour UTC. |
| `NOURA_BLOCKED_EMAIL_DOMAINS` | aucun | Chemin vers une liste de domaines (un par ligne) ajoutée aux domaines jetables intégrés. |

Pointez votre webhook Polar vers `https://sync.example.com/billing/polar/webhook` au format Raw sur la version d’API `2026-10` pour `order.paid` et les événements de cycle de vie d’abonnement (`created`, `active`, `updated`, `canceled`, `uncanceled`, `past_due`, `revoked`, `paused` et `resumed`). Si votre serveur héberge déjà des comptes, lancez `sync-server billing grandfather --plan operator` (ou un identifiant de forfait, ou `free`) avant de redémarrer avec la facturation active ; `serve` refuse de démarrer tant que ce n’est pas fait. Pour annoncer un changement de prix au moins 30 jours à l’avance, lancez `sync-server billing announce-price` avec `--plan`, `--effective`, `--old-en`, `--new-en`, `--old-fr` et `--new-fr`, puis mettez le prix à jour vous-même dans Polar.

Consultez [Aperçu de l’auto-hébergement](/fr/docs/self-hosting/overview/) pour les commandes de déploiement et les sauvegardes, ou le guide d’exploitation complet dans [docs/self-hosting.md](https://github.com/lobbystack/noura/blob/main/docs/self-hosting.md).
