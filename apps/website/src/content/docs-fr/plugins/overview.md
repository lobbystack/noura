---
title: Aperçu des extensions
navLabel: Aperçu
description: Comment fonctionnent les extensions WebAssembly isolées de Noura, comment gérer les extensions intégrées et tierces et comment s’appliquent les autorisations par appareil.
tab: plugins
group: Extensions
order: 1
contentType: Conceptual
---

Noura garde les fichiers et l’éditeur Markdown dans un petit cœur en Rust. Tout le reste est une extension WebAssembly soumise aux mêmes limites de capacités. Les huit extensions intégrées (Tâches, Projets, Calendrier, Graphe, Dictée, Transcription de réunions, Chat et Orbs) sont fournies d’emblée, chacune facultative et remplaçable par espace de travail.

Parce que toute fonction hors fichiers et éditeur est une extension, une seule application peut s’adapter aux besoins d’une personne ou d’une entreprise. Les extensions communautaires ou maison peuvent ajouter un minuteur Pomodoro, un clavardage d’équipe, des appels, un CRM ou des outils internes. Toutes stockent leur état durable en Markdown ordinaire dans le même dossier. Vous pouvez écrire vos propres extensions en TypeScript ou en Rust, ou demander à un [Orb](/fr/docs/guide/orbs/) d’en bâtir pour votre espace.

## Comment fonctionne le système d’extensions

Lorsque vous activez une extension, elle peut ajouter des vues de bureau et des outils vérifiés par approbation pour les clavardages IA de cet espace. Les extensions intégrées et tierces se compilent en composants WebAssembly exécutés dans Wasmtime sans accès direct à votre système de fichiers, à vos identifiants OS ni au réseau. Vous choisissez les extensions actives par espace, examinez chaque capacité demandée avant toute exécution tierce et révoquez vos autorisations à tout moment dans **Settings > Plugins**.

Les extensions utilisent les interfaces déclarées `noura:plugin` pour ajouter :

- Des pages et sections dans le rail et la barre latérale
- Des types d’objets personnalisés avec schémas de frontmatter validés et panneaux de propriétés
- Des commandes de palette et des appels de commandes entre extensions
- Des pages de réglages sous **Settings > Plugins**
- Des outils exposés aux clavardages IA de Noura et aux clients MCP connectés
- La capture vocale et la transcription locale via le service vocal du cœur
- Des raccourcis globaux, éléments de barre des menus ou zone de notification et notifications OS
- Des événements nommés qui déclenchent les Orbs correspondants

## Extensions intégrées

Noura intègre huit extensions officielles signées, compilées contre la même interface `noura:plugin` que les extensions de la communauté. Comme elles sont livrées avec le binaire de bureau, Noura les installe au lancement avec leurs capacités déclarées approuvées, et maintient désactivée toute autorisation que vous révoquez par la suite. Les nouveaux espaces activent `calendar`, `dictation`, `graph`, `projects`, `tasks` et `transcription` par défaut ; `chat` et `orbs` restent désactivées jusqu’à ce que vous les activiez.

| Extension | Ce qu’elle ajoute |
| --- | --- |
| **Chat** | Clavardage IA, connexions aux fournisseurs, recherche web et compétences |
| **Orbs** | Agents IA lancés à la demande, selon un horaire ou après un événement |
| **Tasks** | Vues de tâches, panneau de propriétés et outils de tâches IA/MCP |
| **Projects** | Tableaux de projet, listes, onglets de fichiers de dossier et outils de projets IA/MCP |
| **Calendar** | Vues mois, semaine et jour, calendriers et événements |
| **Graph** | Une page où chaque fichier est un point et chaque lien une ligne |
| **Dictation** | Dictée vocale locale, raccourci global, mots personnalisés et options de collage |
| **Transcription** | Capture micro et audio système de réunions, transcriptions et résumés |

Les réglages de chaque extension vivent sur sa propre page dans **Settings > Plugins**. Sélectionnez une ligne de la liste pour ouvrir ses réglages, autorisations, version et contrôles de désinstallation.

## Activer ou désactiver des extensions par espace de travail

Les extensions actives sont listées sous `enabled_plugins` dans `.noura/workspace.yaml`. Ce manifeste reste local à votre ordinateur et ne se synchronise pas via Noura Sync, même si un dossier copié ou versionné dans Git conserve sa liste.

1. Ouvrez **Settings > Plugins**.
2. Activez ou désactivez l’interrupteur de l’extension souhaitée.

Lorsque vous ouvrez un espace, Noura arrête les extensions du précédent et démarre uniquement celles listées dans `enabled_plugins` qui sont installées sur votre ordinateur. Si un espace liste une extension absente de cet appareil, elle apparaît dans **Settings > Plugins** avec la mention **Not installed on this computer** et n’exécute aucun code.

## Demander une extension à l’IA

Décrivez l’outil voulu dans **Chat**, ou à un Orb qui peut exécuter du code et utiliser `install_plugin`. Noura écrit l’extension, la compile sur votre ordinateur et l’installe, et sa page apparaît dans le rail.

En mode **Auto**, une extension que vous demandez dans Chat ou dans un message à un Orb s’installe sans question, et ses mises à jour aussi. Le clavardage dit ensuite ce qu’elle peut faire, par exemple « Lit vos notes. Se connecte à api.sunrise-sunset.org. » Un texte caché dans une page web ou un fichier que l’IA lit pendant qu’elle la crée pourrait influencer l’extension, et Noura ne vous dit ce qu’elle peut atteindre qu’après l’installation. Pour décider avant, choisissez **Ask first**, qui demande avant chaque nouvelle extension et chaque mise à jour. **Full access** ne demande jamais. Dans tous les modes, Noura démarre d’abord l’extension une fois sans autorisation pour la vérifier : son code tourne donc avant la question, mais il ne peut rien lire ni modifier.

Quand un horaire ou un événement lance un Orb, le mode Auto demande avant d’installer ou de mettre à jour une extension qui veut se connecter à un site, utiliser vos fournisseurs d’IA et vos Orbs, enregistrer du son, coller du texte dans d’autres applications ou exécuter des commandes d’extensions autres que Tâches et Projets. Il demande aussi avant qu’une extension prenne en charge des fichiers que vous avez déjà et, dans un espace synchronisé qui a des dossiers privés, avant une extension qui pourrait à la fois lire et écrire des fichiers.

La ligne du clavardage qui annonce l’ajout ou la mise à jour de l’extension ouvre sa page. **Défaire les modifications** retire une extension ajoutée par l’exécution et rétablit la version qu’elle a mise à jour.

Ces extensions portent la mention **Créée par l’IA** à côté de la version dans **Settings > Plugins**, où vous pouvez révoquer une autorisation, désactiver l’extension ou la désinstaller. Un lien sur la page de l’extension montre son adresse complète avant de s’ouvrir, sauf si vous avez autorisé ce site. L’extension ne tourne que sur l’ordinateur qui l’a créée, et les applications d’IA que vous connectez par MCP ne peuvent pas utiliser ses outils.

## Installer une extension tierce

Vous pouvez installer des extensions depuis un dossier de compilation local pendant le développement ou depuis l’URL d’une version GitHub.

### Installer depuis un dossier

1. Ouvrez **Settings > Plugins**.
2. Cliquez sur **Install from folder…** et sélectionnez le répertoire contenant `plugin.toml` et le composant `.wasm`.
3. Passez en revue chaque capacité demandée dans la fenêtre d’installation, puis cliquez sur **Install** (le focus démarre sur **Cancel**).

Les installations depuis un dossier tournent en mode développement. Dès que vous recompilez le composant dans ce dossier, Noura le recharge automatiquement.

### Installer depuis GitHub

1. Ouvrez **Settings > Plugins**.
2. Collez l’URL de version (par exemple `https://github.com/owner/plugin/releases/tag/v1.0.0`) dans le champ **Release address**.
3. Cliquez sur **Install from GitHub…** et attendez la fin du téléchargement. Noura récupère une archive `.noura-plugin.zip` d’au plus `10 MiB`.
4. Lisez l’avertissement relatif aux extensions non vérifiées et examinez chaque capacité demandée avant de cliquer sur **Install**.

> [!WARNING] Noura ne vérifie pas les extensions tierces hébergées sur GitHub. N’installez une version que si vous faites confiance à son auteur, et vérifiez attentivement les hôtes `network` et les outils `tools` inscrits sous **Run without asking**.

## Revoir, révoquer et mettre à jour les autorisations

Les approbations de capacités résident dans le dossier de données d’application de votre appareil, jamais dans l’espace synchronisé. Un autre membre ne peut donc pas accorder une permission sur votre ordinateur en modifiant un fichier de l’espace.

Ouvrez la page d’une extension dans **Settings > Plugins** pour gérer ses autorisations.

**Permissions** liste chaque capacité, hôte réseau, cible de commande et outil en lecture seule approuvés. Cliquez sur **Revoke** à côté d’une ligne pour retirer immédiatement ce droit. **Revoked permissions** liste les autorisations retirées avec un bouton **Allow** pour les rétablir plus tard.

Pour les versions GitHub, cliquez sur **Check for updates** sous **Pending update** ou **Update available**. Si la nouvelle version ne réclame aucune nouvelle capacité, cliquez sur **Install version…**. Si elle ajoute des capacités ou marque un nouvel outil en lecture seule, Noura marque une pause et affiche **Allow and install** ainsi que **Keep version…**.

Un outil en lecture seule ne s’exécute sans confirmation pendant le clavardage que si vous l’avez approuvé dans **Permissions**. Si une extension plante ou dépasse son délai trois fois en une minute, Noura l’arrête jusqu’à ce que vous cliquiez sur **Try again** sur sa page ou redémarriez l’application.

## Limites du bac à sable et stockage des données

Chaque extension tourne sur son propre fil dans Wasmtime avec `256 MiB` de mémoire, `1s` de temps CPU par appel et `120s` de durée totale murale : une extension défectueuse ne peut ni figer la fenêtre ni atteindre directement votre système de fichiers.

Les imports WASI déclenchent une erreur d’exécution : les extensions accèdent donc aux fichiers, à la voix, à l’IA, aux raccourcis et au réseau uniquement par les appels hôtes `noura:plugin` approuvés. Les clés API et identifiants de synchronisation restent dans le trousseau du système et ne passent jamais dans une extension. Les extensions ne peuvent pas non plus écrire sous `.noura`, `.git`, `node_modules` ou `target`.

Les objets durables vivent en fichiers Markdown dans votre espace. Les réglages passent par l’API de configuration cloisonnée de Noura : les réglages liés à l’espace s’enregistrent sous `.noura/settings/<plugin-id>.yaml` et se synchronisent ; les réglages propres à l’appareil vont dans `plugin-settings/<plugin-id>.yaml` dans vos données locales et ne se synchronisent jamais.

## Désinstaller une extension

La désinstallation retire le composant compilé et les approbations de cet appareil tout en conservant l’entrée `enabled_plugins` et les fichiers Markdown de l’espace. Une extension créée par l’IA quitte aussi `enabled_plugins`, car aucun autre ordinateur ne la possède.

1. Ouvrez **Settings > Plugins** et sélectionnez l’extension.
2. Cliquez sur **Uninstall**, puis confirmez dans la fenêtre.

## Étapes suivantes

- Suivez [Créer une extension](/fr/docs/plugins/build/) pour écrire, tester et empaqueter une extension en TypeScript ou en Rust.
- Consultez [Capacités et interfaces](/fr/docs/plugins/capabilities-and-interfaces/) pour la liste complète des capacités, interfaces WIT, effets d’outils et limites.
- Configurez les extensions intégrées dans [Clavardage IA et fournisseurs](/fr/docs/guide/ai-chat/), [Orbs](/fr/docs/guide/orbs/), [Dictée](/fr/docs/guide/dictation/) et [Transcription de réunions](/fr/docs/guide/meeting-transcription/).
