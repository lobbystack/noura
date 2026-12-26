---
title: Synchronisation chiffrée
navLabel: Synchronisation chiffrée
description: Activez la synchronisation chiffrée de bout en bout, comparez les forfaits hébergés, jumelez d’autres appareils, exportez vos trousses de récupération et gérez l’état de synchronisation.
tab: guide
group: Synchronisation et partage
order: 12
contentType: How-to
---

Les espaces de travail locaux n’exigent aucun compte et ne contactent jamais de serveur. Pour garder vos dossiers synchronisés entre vos appareils ou collaborer, activez la synchronisation chiffrée de bout en bout via le service hébergé de Noura ou votre propre serveur auto-hébergé. Vos appareils chiffrent chaque fichier avant l’envoi, et les clés de déchiffrement ne quittent jamais les appareils membres.

## Forfaits de synchronisation hébergée

Utilisez Noura en local sans limite sur le nombre d’espaces ni la taille des fichiers. Les forfaits hébergés ajoutent un stockage chiffré et la collaboration sur un nombre illimité d’appareils par compte :

| Forfait | Prix (annuel / mensuel) | Espaces synchronisés | Stockage | Taille max. par fichier | Membres par espace |
| --- | --- | --- | --- | --- | --- |
| **Gratuit** | 0 $ US | 1 | 100 MB | 5 MB | 4 |
| **Standard** | 4 $ US/mois (48 $ US/an) ou 5 $ US/mois | 1 | 1 GB | 5 MB | 20 |
| **Plus** | 8 $ US/mois (96 $ US/an) ou 10 $ US/mois | 10 | 10 GB | 200 MB | 20 |
| **Plus (100 GB)** | 16 $ US/mois (192 $ US/an) ou 20 $ US/mois | 10 | 100 GB | 200 MB | 20 |

Si vous auto-hébergez le serveur sous licence MIT, aucune limite de forfait hébergé ne s’applique.

> [!NOTE] Les index de recherche SQLite locaux (`index.sqlite`) et les dossiers `.noura/undo` ne se synchronisent jamais. Chaque ordinateur construit son propre index directement à partir des fichiers synchronisés sur le disque.

## Se connecter et relier un espace de travail

Configurer la synchronisation chiffrée relie votre ordinateur à un serveur de synchronisation et approuve chaque appareil supplémentaire en comparant un code de vérification.

1. Ouvrez **Settings > Account**.
2. Si vous hébergez votre propre serveur, cliquez sur **Use another server** et entrez son adresse `https://` (`http://` n’est permis que sur le même ordinateur). Sinon, Noura utilise `https://sync.noura.app`.
3. Cliquez sur **Continue in your browser**. Connectez-vous ou créez un compte, puis vérifiez que le code est le même que dans Noura.
4. Ouvrez **Settings > Sync** dans votre espace et cliquez sur **Turn on sync**.

Pour récupérer un espace synchronisé sur un second ordinateur, connectez-vous sur le nouvel appareil, comparez le code affiché dans **Settings > Account** sur les deux écrans, cliquez sur **Codes match** et approuvez la demande depuis votre appareil existant. Sous **Your workspaces**, cliquez sur **Download** à côté de l’espace et sélectionnez un dossier vide.

## Exporter et conserver une trousse de récupération

Si vous perdez tous vos appareils connectés, votre trousse de récupération est le seul moyen de restaurer l’accès à vos espaces chiffrés sans réinitialiser votre liste d’appareils.

1. Ouvrez **Settings > Account** et descendez jusqu’à **Recovery kit**.
2. Cliquez sur **Export recovery kit** et choisissez un dossier. Noura écrit `Noura recovery kit.noura-kit`.
3. Notez immédiatement le secret affiché à l’écran. Noura ne le montre qu’une seule fois.
4. Cliquez sur **I wrote it down**.

Conservez le fichier `.noura-kit` et son secret séparément en lieu sûr. Chaque fois que vous ajoutez ou retirez des appareils, **Settings > Account** vous invite à exporter une trousse à jour afin de garder votre sauvegarde actuelle.

Pour récupérer un compte sur un nouvel ordinateur, ouvrez **Settings > Account** en étant déconnecté, cliquez sur **Recover with a kit**, choisissez le fichier de la trousse, entrez son secret, puis cliquez sur **Recover**. Noura affiche les changements survenus depuis l’exportation et vous laisse choisir les appareils existants à garder avant de confirmer **Recover this account**.

Si vous perdez à la fois tous vos appareils et votre trousse, cliquez sur **Reset devices** et saisissez le code reçu par courriel (valide 10 minutes). Dans les espaces partagés, un autre propriétaire ou administrateur doit vérifier votre nouveau code d’appareil par un canal de confiance avant que votre compte ne rejoigne cet espace.

## Mettre en pause, retirer un appareil ou supprimer la copie synchronisée

Gérez l’état de synchronisation sans risquer vos fichiers locaux :

- **Pause sync / Resume sync** : interrompt temporairement envois et téléchargements dans **Settings > Sync**.
- **Retirer un appareil** : dans **Settings > Account > Devices**, cliquez sur **Remove** (ou **Revoke** pour un appareil de récupération). Noura renouvelle les clés pour les changements futurs et avertit si un espace atteint la limite de 512 appareils.
- **Turn off sync / Leave workspace** : arrête la synchronisation sur cet appareil tout en gardant tous les fichiers sur le disque.
- **Delete synced copy** : accessible aux propriétaires dans **Settings > Sync**. Supprime le texte chiffré du serveur et arrête la synchronisation partout tout en laissant vos fichiers locaux intacts.

Si vous dépassez la limite d’espaces de votre forfait après un déclassement ou un échec de paiement, les espaces excédentaires passent en lecture seule jusqu’à ce que vous cliquiez sur **Keep synced** ou mettiez la facturation à jour dans **Manage billing**.

## Étapes suivantes

Invitez des collaborateurs, réglez les avis de synchronisation ou faites tourner votre propre serveur.

- Gérez rôles, sous-dossiers restreints et liens de notes dans [Partage et autorisations](/fr/docs/guide/sharing-and-permissions/).
- Réglez conflits, versions retenues et avis de restauration dans [Dépannage](/fr/docs/reference/troubleshooting/).
- Déployez votre serveur de synchronisation avec [Aperçu de l’auto-hébergement](/fr/docs/self-hosting/overview/) et [Configuration du serveur](/fr/docs/self-hosting/configuration/).
