---
title: Partage et autorisations
navLabel: Partage et autorisations
description: Invitez des membres, attribuez les rôles Owner, Admin, Editor et Viewer, restreignez des sous-dossiers et publiez des liens temporaires en lecture seule.
tab: guide
group: Synchronisation et partage
order: 13
contentType: How-to
---

Dès que la synchronisation chiffrée de bout en bout est active sur un espace de travail (voir [Synchronisation chiffrée](/fr/docs/guide/encrypted-sync/)), les propriétaires et administrateurs peuvent inviter des collaborateurs, restreindre des sous-dossiers sensibles avec des clés de chiffrement distinctes et publier des liens temporaires en lecture seule pour des notes précises. Les forfaits hébergés permettent jusqu’à 4 membres par espace sur Gratuit et jusqu’à 20 sur Standard et Plus ; l’auto-hébergement lève ces limites.

## Rôles des membres

Attribuez à chaque collaborateur le rôle le plus restreint qui lui suffit.

| Rôle | Droits accordés |
| --- | --- |
| **Owner** | Contrôle complet, transfert de propriété, suppression de la copie synchronisée, gestion des membres, invitations et dossiers restreints |
| **Admin** | Inviter et retirer les rôles inférieurs, gérer membres et dossiers restreints, approuver les réinitialisations d’appareils |
| **Editor** | Lire et modifier les fichiers de l’espace et créer des liens de partage |
| **Viewer** | Lire les fichiers synchronisés de l’espace |

## Inviter un membre

Les invitations jumellent les comptes par cryptographie grâce à un code de vérification afin que le serveur de synchronisation ne puisse pas glisser un appareil attaquant.

1. Ouvrez **Settings > Sync** et descendez jusqu’à **People**.
2. Saisissez **Your name** (affiché à la personne invitée) et cliquez sur **Invite an admin**, **Invite an editor** ou **Invite a viewer**.
3. Copiez le lien d’invitation et transmettez-le par un canal de confiance. Le lien expire après 7 jours.
4. Lorsque votre collaborateur accepte dans **Settings > Account > Join a workspace**, une demande apparaît sous **New members** sur l’appareil ayant envoyé l’invitation.
5. Comparez le code de vérification par un canal fiable (appel téléphonique ou en personne) et cliquez sur **Codes match**.

Lorsqu’un collaborateur perd tous ses appareils et lance **Reset devices**, un propriétaire ou administrateur doit vérifier son nouveau code d’appareil par un canal de confiance avant que son compte ne rejoigne tout espace partagé.

## Retirer un membre ou révoquer l’accès

Pour retirer un collaborateur, ouvrez **Settings > Sync > People** et cliquez sur **Remove** à côté de son nom. Noura renouvelle la clé de l’espace pour que le compte retiré ne puisse plus déchiffrer les modifications futures. Les copies déjà téléchargées sur ses appareils restent sur ces machines.

Pour révoquer un seul appareil ou une trousse de récupération plutôt que tout un compte, utilisez **Settings > Account > Devices** (voir [Synchronisation chiffrée](/fr/docs/guide/encrypted-sync/)).

## Restreindre l’accès à un sous-dossier

Les propriétaires et administrateurs peuvent limiter des sous-dossiers sensibles à certains membres sous **Settings > Sync > People > Restricted folders**.

1. Saisissez le chemin relatif du dossier dans **Folder to restrict** et cliquez sur **Restrict**.
2. Accordez **Can view** ou **Can edit** aux membres choisis.

Noura place un fichier marqueur `.noura-domain` dans le sous-dossier restreint et chiffre son contenu sous une clé distincte. Retirer un membre d’un sous-dossier renouvelle la clé de ce sous-dossier pour lui rendre les modifications futures illisibles. Si un renommage sort une note texte d’un sous-dossier restreint et empêche une fusion, Noura retient la version et propose **Keep the last good version** sous **Settings > Sync**.

## Partager un lien temporaire de note en lecture seule

Les éditeurs, administrateurs et propriétaires peuvent publier un instantané en lecture seule d’une note unique sans exiger de compte pour la lire.

1. Ouvrez la note, puis le dialogue de partage.
2. Réglez le curseur d’expiration de 1 à 30 jours.
3. Cliquez sur **Copy link**.

Toute personne disposant du lien peut lire le texte de la note tel qu’il était lors de la création ou de la dernière mise à jour du lien. Les images ne sont pas incluses dans ces instantanés.

- Cliquez sur **Update** à côté d’un lien existant pour publier des modifications récentes à la même adresse.
- Cliquez sur **Revoke** pour couper l’accès immédiatement.
- Ouvrez **All links in this workspace** pour vérifier et révoquer les liens actifs créés depuis n’importe quel appareil.

> [!NOTE] Les pages web des liens de partage et des invitations sont servies par le serveur de synchronisation (`account-web`). Consultez la limite relative aux pages servies au navigateur dans [Architecture et sécurité](/fr/docs/reference/architecture-and-security/) si vous traitez du contenu très sensible.

## Étapes suivantes

Configurez vos comptes de synchronisation, auto-hébergez le service ou examinez les contrôles cryptographiques.

- Jumelez vos appareils et exportez vos trousses de récupération dans [Synchronisation chiffrée](/fr/docs/guide/encrypted-sync/).
- Retirez les limites des forfaits hébergés en déployant votre instance avec [Aperçu de l’auto-hébergement](/fr/docs/self-hosting/overview/).
- Consultez les primitives du protocole et les limites connues dans [Format de l’espace de travail](/fr/docs/reference/workspace-format/) et [Architecture et sécurité](/fr/docs/reference/architecture-and-security/).
