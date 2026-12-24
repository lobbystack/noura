---
title: Créer une extension
navLabel: Créer une extension
description: Créez, testez, rechargez et empaquetez une extension WebAssembly isolée pour Noura en TypeScript ou en Rust.
tab: plugins
group: Extensions
order: 2
contentType: Tutorial
---

Une extension Noura est un composant WebAssembly compilé contre `noura:plugin@0.1.0`. Comme tout hors fichiers et éditeur est une extension, vous pouvez ajouter un minuteur Pomodoro, un clavardage d’équipe, des appels, un CRM ou des outils internes d’entreprise. Chaque extension stocke ses données durables en Markdown ordinaire dans le dossier de l’espace de travail.

Vous pouvez écrire des extensions en TypeScript ou en Rust, ou demander à des [Orbs](/fr/docs/guide/orbs/) de vous aider à créer et personnaliser des extensions pour votre espace. Les extensions dans les deux langages tournent dans le même bac à sable Wasmtime avec les mêmes limites de ressources, et n’accèdent aux fichiers, à l’IA, à la voix et au réseau que par les capacités déclarées dans `plugin.toml` et approuvées sur chaque appareil.

## Contrat d’extension partagé

Chaque extension fournit un manifeste `plugin.toml` à côté de son composant WebAssembly compilé. Le manifeste nomme l’extension, épingle la version d’interface `noura:plugin`, pointe vers le composant généré et énumère les capacités demandées.

```toml
id = "word-count"
name = "Word count"
version = "0.1.0"
interface-version = "0.1.0"
entry = "dist/plugin.wasm"
platforms = ["desktop"]

[[capabilities]]
name = "workspace-read"

[[capabilities]]
name = "views"
```

Lors de l’édition de `plugin.toml` :

- Utilisez uniquement des lettres minuscules, chiffres et tirets pour `id`, en commençant par une lettre. Les identifiants `folders`, `notes` et `sync` sont réservés à Noura.
- Terminez `entry` par `.wasm`, à l’intérieur du dossier d’extension et hors de `src/`. La compilation refuse d’écraser un fichier à `entry` qui n’est pas déjà un composant WebAssembly.
- Faites correspondre `interface-version` à la version présente dans chaque nom de module importé, comme `noura:plugin/workspace@0.1.0`.

## TypeScript vs Rust

Choisissez le langage qui vous convient. Les deux se compilent vers la même interface de composant et s’installent de façon identique dans Noura.

| Critère | TypeScript | Rust |
| --- | --- | --- |
| Emplacement du SDK | `sdk/typescript` | `crates/plugin-sdk` |
| Modèle de départ | `create-noura-plugin` (`@noura/create-plugin`) | `crates/plugin-sdk/template` |
| Chaîne d’outils | Node `22.20+` (lignée 22), `24.12+` (lignée 24) ou `26+` (la CI teste Node 24) | Rust `1.99.1` (`rust-toolchain.toml`) avec `wasm32-wasip2` |
| API d’entrée | Exporter des objets typés comme `ViewExports` | Implémenter `Plugin` et enregistrer avec `plugin_sdk::export!` |
| Tests locaux | `@noura/mock-host` avec Vitest | `cargo doc --open -p plugin-sdk` et rechargement du dossier |
| Compilation et surveillance | `noura-plugin` (`build`, `dev`, `package`) | `cargo build --release --target wasm32-wasip2` |
| Distribution | Pas encore sur npm (utiliser un clone ou `npm pack --workspaces`) | Pas encore sur crates.io (dépendance par chemin vers un clone) |

## Créer avec TypeScript

Le kit TypeScript vit dans `sdk/typescript` et exige Node `22.20` ou plus dans la lignée 22, `24.12` ou plus dans la lignée 24, ou Node `26` et plus. La CI teste le kit avec Node 24.

- `@noura/create-plugin` génère un nouveau projet d’extension avec `create-noura-plugin`.
- `@noura/plugin-cli` compile, surveille et empaquete les extensions avec `noura-plugin`.
- `@noura/plugin-types` exporte les types TypeScript générés directement depuis le contrat WIT.
- `@noura/mock-host` exécute votre composant compilé dans vos tests automatisés.

> [!NOTE] Les paquets `@noura` ne sont pas encore publiés sur npm. Lancez le kit depuis un clone du dépôt, ou créez les archives de l’espace avec `npm pack --workspaces`.

### Créer un projet

Compilez d’abord le kit une fois, puis créez le dossier de votre extension en dehors du dépôt. Le nom du dossier devient l’identifiant de l’extension.

```sh
git clone https://github.com/lobbystack/noura
cd noura/sdk/typescript
npm ci
npm run build
node packages/create-plugin/dist/cli.js ~/word-count
```

Pour installer les paquets du kit directement dans votre dossier d’extension, lancez `npm pack --workspaces` dans `sdk/typescript` puis installez les quatre fichiers `.tgz` générés avec `npm install`.

Le modèle contient `plugin.toml`, `src/plugin.ts`, `test/plugin.test.ts`, `package.json`, `tsconfig.json` et `vitest.config.ts`.

### Implémenter une vue

Importez les fonctions depuis `noura:plugin/<interface>@0.1.0` et exportez des objets typés depuis `@noura/plugin-types/0.1.0`. Chaque fonction d’une interface exportée est facultative ; la compilation fournit des implémentations vides pour ce que vous omettez.

```ts
import type { ViewExports } from '@noura/plugin-types/0.1.0';
import type { Node } from 'noura:plugin/ui@0.1.0';

export const view: ViewExports = {
	pages: () => [{ id: 'hello', title: 'Hello' }],
	render: (): Node[] => [
		{
			id: 'root',
			kind: { tag: 'text', val: 'Bonjour depuis une extension.' },
			children: new Uint32Array(),
		},
	],
};
```

### Tester avec l’hôte simulé

L’hôte simulé implémente chaque interface `noura:plugin` à partir du même fichier WIT qui compile votre extension et rejette les capacités non déclarées avec la même erreur que Noura.

```ts
import { createMockHost } from '@noura/mock-host';
import { expect, test } from 'vitest';

test('counts files in the workspace', async () => {
	const host = await createMockHost({ files: { 'Plan.md': 'plan' } });
	expect(await host.texts('main')).toContain('Your workspace holds 1 file.');
	await host.press('main', 'press');
	await host.close();
});
```

Configurez `files`, `clock`, `fetch`, `commands`, `providers` et `settings` dans les options de `createMockHost` pour simuler les entrées hôtes. L’hôte simulé ne valide pas les règles d’affichage d’interface ni les valeurs par défaut du schéma, n’appelle pas de vrais fournisseurs d’IA et n’a ni micro ni modèle vocal. Testez ces comportements dans Noura.

### Surveiller et recompiler

Démarrez le mode développement pour que chaque enregistrement sous `src/` ou `plugin.toml` recompile `dist/plugin.wasm` :

```sh
node packages/plugin-cli/dist/cli.js dev ~/word-count
```

## Créer avec Rust

Une extension Rust est une crate `cdylib` compilée vers `wasm32-wasip2` avec `plugin-sdk`.

### Préparer votre chaîne d’outils

Le dépôt épingle Rust `1.99.1` dans `rust-toolchain.toml`. Ajoutez la cible de composants WebAssembly avant de compiler votre première extension.

```sh
rustup target add wasm32-wasip2
```

> [!NOTE] `plugin-sdk` n’est pas encore publié sur crates.io : votre extension référence donc un clone local du dépôt Noura.

### Créer une crate depuis le modèle

Clonez Noura à côté du dossier de votre extension et copiez le modèle de départ depuis `crates/plugin-sdk/template`.

```sh
git clone https://github.com/lobbystack/noura
cp -r noura/crates/plugin-sdk/template word-count
cd word-count
mv gitignore .gitignore
```

Mettez à jour `name` dans `Cargo.toml`, puis `id` et `name` dans `plugin.toml`. Recompilez après toute modification de l’un ou l’autre fichier.

### Vérifier Cargo.toml

`Cargo.toml` compile une bibliothèque `cdylib`, retire les symboles de débogage en mode release et déclare une table workspace vide pour éviter que Cargo n’attache votre extension à un workspace parent.

```toml
[package]
name = "word-count"
version = "0.1.0"
edition = "2024"
publish = false

[lib]
crate-type = ["cdylib"]

[dependencies]
plugin-sdk = { path = "../noura/crates/plugin-sdk" }

[profile.release]
opt-level = "s"
strip = "debuginfo"

[workspace]
```

### Implémenter le trait Plugin

Implémentez `Plugin` sur une structure unitaire et enregistrez-la une fois avec `plugin_sdk::export!`. Chaque méthode du trait possède une implémentation par défaut : n’implémentez donc que les rappels liés aux capacités de votre manifeste.

```rust
use std::sync::atomic::{AtomicU32, Ordering};

use plugin_sdk::{Event, Node, Page, Plugin, View, workspace};

static PRESSES: AtomicU32 = AtomicU32::new(0);

struct WordCount;

impl Plugin for WordCount {
    fn pages() -> Vec<Page> {
        vec![Page {
            id: "main".into(),
            title: "Word count".into(),
        }]
    }

    fn render(_page: String) -> Vec<Node> {
        let files = workspace::list_entries().map_or(0, |entries| entries.len());
        let presses = PRESSES.load(Ordering::Relaxed);
        let mut view = View::panel("root", Some("Word count"));
        view.text(View::ROOT, "files", &format!("Files: {files}"));
        view.text(View::ROOT, "presses", &format!("Presses: {presses}"));
        view.button(View::ROOT, "press", "Press me");
        view.into_nodes()
    }

    fn handle_event(_page: String, event: Event) {
        if matches!(event, Event::Pressed(node) if node == "press") {
            PRESSES.fetch_add(1, Ordering::Relaxed);
        }
    }
}

plugin_sdk::export!(WordCount);
```

Lancez `cargo doc --open -p plugin-sdk` dans votre clone de Noura pour parcourir les noms de modules et signatures Rust. Le comportement des interfaces correspond aux exemples TypeScript sous [docs/plugins/interfaces/](https://github.com/lobbystack/noura/tree/main/docs/plugins/interfaces).

### Compiler le composant

Cargo remplace `-` par `_` dans le nom du fichier `.wasm` généré. Compilez en mode release et copiez le composant vers le chemin `entry` déclaré dans `plugin.toml`.

```sh
cargo build --release --target wasm32-wasip2
mkdir -p dist
cp target/wasm32-wasip2/release/word_count.wasm dist/plugin.wasm
```

## Installer et recharger dans Noura

Ouvrez **Settings > Plugins** dans Noura, choisissez **Install from folder…** et sélectionnez le dossier de votre extension (`~/word-count` ou `word-count`). Noura affiche chaque capacité demandée avant d’exécuter le moindre code. Après votre approbation, la page de l’extension apparaît dans le rail et se recharge à chaque mise à jour de `dist/plugin.wasm` sans fermer les pages ouvertes. Si une nouvelle compilation ajoute une capacité ou un outil en lecture seule, elle attend dans **Settings > Plugins** jusqu’à votre approbation.

## Empaqueter pour une version GitHub

Les archives de version contiennent `plugin.toml` à la racine du zip et le composant à son chemin `entry`, selon le motif `your_plugin_id-0.1.0.noura-plugin.zip`.

Dans un projet TypeScript, lancez `noura-plugin package` (ou `npm run package` dans un projet empaqueté) pour compiler et produire `dist/your_plugin_id-0.1.0.noura-plugin.zip`.

Dans un projet Rust, compressez directement le manifeste et le composant :

```sh
zip word-count-0.1.0.noura-plugin.zip plugin.toml dist/plugin.wasm
```

Joignez l’archive à une version GitHub pour que les utilisateurs puissent coller l’URL de la version sous **Install from GitHub…** dans **Settings > Plugins**. Noura télécharge une archive `.noura-plugin.zip` d’au plus `10 MiB`, rejette les archives contenant des liens symboliques, des traversées de chemin ou des entrées en double, et compile le composant WebAssembly localement sur chaque appareil.

## Étapes suivantes

- Consultez chaque capacité, interface, règle d’outil et limite dans [Capacités et interfaces](/fr/docs/plugins/capabilities-and-interfaces/).
- Lisez [Aperçu des extensions](/fr/docs/plugins/overview/) pour voir le fonctionnement des autorisations, des mises à jour et des paramètres cloisonnés.
- Parcourez les guides complets du dépôt dans [docs/plugins/README.md](https://github.com/lobbystack/noura/blob/main/docs/plugins/README.md) et [docs/plugins/rust.md](https://github.com/lobbystack/noura/blob/main/docs/plugins/rust.md).
