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

1. Ouvrez **Réglages > Compte**.
2. Si vous hébergez votre propre serveur, cliquez sur **Utiliser un autre serveur** et entrez son adresse `https://` (`http://` n’est permis que sur le même ordinateur). Sinon, Noura utilise `https://sync.noura.app`.
3. Cliquez sur **Continuer dans le navigateur**. Connectez-vous ou créez un compte, puis vérifiez que le code est le même que dans Noura.
4. Ouvrez **Réglages > Synchronisation** dans votre espace et cliquez sur **Activer la synchronisation**.

Pour récupérer un espace synchronisé sur un second ordinateur, connectez-vous sur le nouvel appareil, comparez le code affiché dans **Réglages > Compte** sur les deux écrans, cliquez sur **Les codes correspondent** et approuvez la demande depuis votre appareil existant. Sous **Vos espaces**, cliquez sur **Télécharger** à côté de l’espace et sélectionnez un dossier vide.

## Exporter et conserver une trousse de récupération

Si vous perdez tous vos appareils connectés, votre trousse de récupération est le seul moyen de restaurer l’accès à vos espaces chiffrés sans réinitialiser votre liste d’appareils.

1. Ouvrez **Réglages > Compte** et descendez jusqu’à **Trousse de récupération**.
2. Cliquez sur **Exporter la trousse de récupération** et choisissez un dossier. Noura écrit `Noura recovery kit.noura-kit`.
3. Notez immédiatement le secret affiché à l’écran. Noura ne le montre qu’une seule fois.
4. Cliquez sur **Je l’ai noté**.

Conservez le fichier `.noura-kit` et son secret séparément en lieu sûr. Chaque fois que vous ajoutez ou retirez des appareils, **Réglages > Compte** vous invite à exporter une trousse à jour afin de garder votre sauvegarde actuelle.

Pour récupérer un compte sur un nouvel ordinateur, ouvrez **Réglages > Compte** en étant déconnecté, cliquez sur **Récupérer avec une trousse**, choisissez le fichier de la trousse, entrez son secret, puis cliquez sur **Récupérer**. Noura affiche les changements survenus depuis l’exportation et vous laisse choisir les appareils existants à garder avant de cliquer de nouveau sur **Récupérer**.

Si vous perdez à la fois tous vos appareils et votre trousse, cliquez sur **Réinitialiser les appareils** et saisissez le code reçu par courriel (valide 10 minutes). Dans les espaces partagés, un autre propriétaire ou administrateur doit vérifier votre nouveau code d’appareil par un canal de confiance avant que votre compte ne rejoigne cet espace.

## Mettre en pause, retirer un appareil ou supprimer la copie synchronisée

Gérez l’état de synchronisation sans risquer vos fichiers locaux :

- **Mettre en pause / Reprendre** : interrompt temporairement envois et téléchargements dans **Réglages > Synchronisation**.
- **Retirer un appareil** : dans **Réglages > Compte > Appareils**, cliquez sur **Retirer** (ou **Révoquer** pour un appareil de récupération). Noura renouvelle les clés pour les changements futurs et avertit si un espace atteint la limite de 512 appareils.
- **Désactiver / Quitter l’espace** : arrête la synchronisation sur cet appareil tout en gardant tous les fichiers sur le disque.
- **Supprimer la copie synchronisée** : accessible aux propriétaires dans **Réglages > Synchronisation**. Supprime le texte chiffré du serveur et arrête la synchronisation partout tout en laissant vos fichiers locaux intacts.

Si vous dépassez la limite d’espaces de votre forfait après un déclassement ou un échec de paiement, les espaces excédentaires passent en lecture seule jusqu’à ce que vous cliquiez sur **Garder synchronisé** ou mettiez la facturation à jour dans **Gérer la facturation**.

## Étapes suivantes

Invitez des collaborateurs, réglez les avis de synchronisation ou faites tourner votre propre serveur.

- Gérez rôles, sous-dossiers restreints et liens de notes dans [Partage et autorisations](/fr/docs/guide/sharing-and-permissions/).
- Réglez conflits, versions retenues et avis de restauration dans [Dépannage](/fr/docs/reference/troubleshooting/).
- Déployez votre serveur de synchronisation avec [Aperçu de l’auto-hébergement](/fr/docs/self-hosting/overview/) et [Configuration du serveur](/fr/docs/self-hosting/configuration/).
