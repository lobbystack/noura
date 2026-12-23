---
title: Crear un plugin
navLabel: Crear un plugin
description: Crea, prueba, recarga y empaqueta un plugin WebAssembly aislado para Noura en TypeScript o Rust.
tab: plugins
group: Plugins
order: 2
contentType: Tutorial
---

Un plugin de Noura es un componente WebAssembly compilado contra `noura:plugin@0.1.0`. Como todo fuera de los archivos y el editor es un plugin, puedes añadir un temporizador Pomodoro, chat de equipo, llamadas, un CRM o herramientas internas. Cada plugin guarda sus datos duraderos en Markdown dentro de la carpeta del espacio de trabajo.

Puedes escribir plugins en TypeScript o Rust, o usar [Orbs](/es/docs/guide/orbs/) para ayudarte a crear y personalizar plugins para tu espacio de trabajo. Los plugins en ambos lenguajes corren dentro del mismo entorno aislado Wasmtime con los mismos límites de recursos, y acceden a archivos, IA, voz y red solo mediante capacidades declaradas en `plugin.toml` y concedidas en cada dispositivo.

## Contrato compartido de plugin

Cada plugin incluye un manifiesto `plugin.toml` junto a su componente WebAssembly compilado. El manifiesto identifica el plugin, fija la versión de interfaz `noura:plugin`, señala el componente generado y lista las capacidades solicitadas.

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

Al editar `plugin.toml`:

- Usa letras minúsculas, dígitos y guiones para `id`, empezando por una letra. Los ID `folders`, `notes` y `sync` están reservados para Noura.
- Asegúrate de que `entry` termine en `.wasm`, esté dentro de la carpeta del plugin y fuera de `src/`. La compilación se niega a sobrescribir un archivo en `entry` que no sea ya un componente WebAssembly.
- Haz coincidir `interface-version` con la versión de cada módulo importado, como `noura:plugin/workspace@0.1.0`.

## TypeScript frente a Rust

Elige el lenguaje que prefieras. Ambos compilan a la misma interfaz de componente y se instalan igual en Noura.

| Aspecto | TypeScript | Rust |
| --- | --- | --- |
| Ubicación del SDK | `sdk/typescript` | `crates/plugin-sdk` |
| Plantilla inicial | `create-noura-plugin` (`@noura/create-plugin`) | `crates/plugin-sdk/template` |
| Cadena de herramientas | Node `22.20+` (rama 22), `24.12+` (rama 24) o `26+` (CI prueba Node 24) | Rust `1.99.1` (`rust-toolchain.toml`) con `wasm32-wasip2` |
| API de entrada | Exportar objetos tipados como `ViewExports` | Implementar `Plugin` y registrar con `plugin_sdk::export!` |
| Pruebas locales | `@noura/mock-host` con Vitest | `cargo doc --open -p plugin-sdk` y recarga desde carpeta |
| Compilación y vigilancia | `noura-plugin` (`build`, `dev`, `package`) | `cargo build --release --target wasm32-wasip2` |
| Distribución | Aún no en npm (usa clon o `npm pack --workspaces`) | Aún no en crates.io (dependencia por ruta al clon) |

## Crear con TypeScript

El kit para autores de TypeScript vive en `sdk/typescript` y requiere Node `22.20` o posterior en la rama 22, `24.12` o posterior en la rama 24, o Node `26` o posterior. CI prueba el kit con Node 24.

- `@noura/create-plugin` genera la estructura de un proyecto nuevo con `create-noura-plugin`.
- `@noura/plugin-cli` compila, vigila y empaqueta plugins con `noura-plugin`.
- `@noura/plugin-types` exporta tipos de TypeScript generados directamente desde el contrato WIT.
- `@noura/mock-host` ejecuta tu componente compilado dentro de pruebas automatizadas.

> [!NOTE] Los paquetes `@noura` aún no están publicados en npm. Usa el kit desde un clon del repositorio o empaqueta los archivos tarball con `npm pack --workspaces`.

### Crear un proyecto

Compila el kit una vez y luego crea la carpeta del plugin fuera del repositorio. El nombre de la carpeta se convierte en el ID del plugin.

```sh
git clone https://github.com/lobbystack/noura
cd noura/sdk/typescript
npm ci
npm run build
node packages/create-plugin/dist/cli.js ~/word-count
```

Para instalar los paquetes del kit directamente en tu plugin, ejecuta `npm pack --workspaces` dentro de `sdk/typescript` e instala los cuatro archivos `.tgz` generados con `npm install`.

La plantilla contiene `plugin.toml`, `src/plugin.ts`, `test/plugin.test.ts`, `package.json`, `tsconfig.json` y `vitest.config.ts`.

### Implementar una vista

Importa funciones de `noura:plugin/<interface>@0.1.0` y exporta objetos tipados desde `@noura/plugin-types/0.1.0`. Cada función de una interfaz exportada es opcional; la compilación añade valores vacíos por defecto para lo que omitas.

```ts
import type { ViewExports } from '@noura/plugin-types/0.1.0';
import type { Node } from 'noura:plugin/ui@0.1.0';

export const view: ViewExports = {
	pages: () => [{ id: 'hello', title: 'Hello' }],
	render: (): Node[] => [
		{
			id: 'root',
			kind: { tag: 'text', val: 'Hello from a plugin.' },
			children: new Uint32Array(),
		},
	],
};
```

### Probar con el host simulado

El host simulado implementa cada interfaz `noura:plugin` a partir del mismo archivo WIT que compila tu plugin y rechaza capacidades no declaradas con el mismo error que lanza Noura.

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

Configura `files`, `clock`, `fetch`, `commands`, `providers` y `settings` en las opciones de `createMockHost` para simular entradas del host. El host simulado no valida reglas de dibujo de interfaz ni valores predeterminados de esquemas, no llama a proveedores de IA reales y no tiene micrófono ni modelo de voz. Prueba esos comportamientos dentro de Noura.

### Vigilar y recompilar

Inicia el modo desarrollo para que cada guardado en `src/` o `plugin.toml` recompile `dist/plugin.wasm`:

```sh
node packages/plugin-cli/dist/cli.js dev ~/word-count
```

## Crear con Rust

Un plugin en Rust es un crate `cdylib` compilado para `wasm32-wasip2` contra `plugin-sdk`.

### Configurar la cadena de herramientas

El repositorio fija Rust `1.99.1` en `rust-toolchain.toml`. Añade el destino de componentes WebAssembly antes de compilar tu primer plugin.

```sh
rustup target add wasm32-wasip2
```

> [!NOTE] `plugin-sdk` aún no está publicado en crates.io, así que tu plugin referencia un clon local del repositorio de Noura.

### Crear un crate desde la plantilla

Clona Noura junto a la carpeta de tu plugin y copia el crate inicial desde `crates/plugin-sdk/template`.

```sh
git clone https://github.com/lobbystack/noura
cp -r noura/crates/plugin-sdk/template word-count
cd word-count
mv gitignore .gitignore
```

Actualiza `name` en `Cargo.toml` y después `id` y `name` en `plugin.toml`. Recompila siempre que cambies alguno de los dos archivos.

### Revisar Cargo.toml

`Cargo.toml` compila un `cdylib`, elimina símbolos de depuración en modo release y declara una tabla `workspace` vacía para que Cargo no adjunte tu plugin a un espacio de trabajo superior.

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

### Implementar el trait Plugin

Implementa `Plugin` en una estructura unitaria y regístrala una vez con `plugin_sdk::export!`. Cada método del trait tiene una implementación predeterminada, así que implementa solo los métodos vinculados a las capacidades de tu manifiesto.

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

Ejecuta `cargo doc --open -p plugin-sdk` en tu clon de Noura para explorar los módulos y firmas en Rust. El comportamiento de las interfaces coincide con los ejemplos de TypeScript en [docs/plugins/interfaces/](https://github.com/lobbystack/noura/tree/main/docs/plugins/interfaces).

### Compilar el componente

Cargo reemplaza `-` por `_` en el nombre del archivo `.wasm` generado. Compila en modo release y copia el componente a la ruta `entry` declarada en `plugin.toml`.

```sh
cargo build --release --target wasm32-wasip2
mkdir -p dist
cp target/wasm32-wasip2/release/word_count.wasm dist/plugin.wasm
```

## Instalar y recargar en Noura

Abre **Settings > Plugins** en Noura, elige **Install from folder…** y selecciona la carpeta de tu plugin (`~/word-count` o `word-count`). Noura muestra todas las capacidades solicitadas antes de ejecutar código. Tras aprobarlas, la página del plugin aparece en el carril y se recarga cada vez que `dist/plugin.wasm` cambia sin cerrar las páginas abiertas. Si una nueva compilación añade una capacidad o herramienta de solo lectura, espera en **Settings > Plugins** hasta que apruebes el cambio.

## Empaquetar para lanzamientos en GitHub

Los archivos de lanzamiento llevan `plugin.toml` en la raíz del zip y el componente en su ruta `entry`, siguiendo el patrón `your_plugin_id-0.1.0.noura-plugin.zip`.

En un proyecto TypeScript, ejecuta `noura-plugin package` (o `npm run package` si empaquetaste las dependencias) para compilar y generar `dist/your_plugin_id-0.1.0.noura-plugin.zip`.

En un proyecto Rust, comprime el manifiesto y el componente directamente:

```sh
zip word-count-0.1.0.noura-plugin.zip plugin.toml dist/plugin.wasm
```

Adjunta el archivo a un lanzamiento de GitHub para que los usuarios peguen la URL en **Install from GitHub…** dentro de **Settings > Plugins**. Noura descarga un único `.noura-plugin.zip` de hasta `10 MiB`, rechaza archivos con enlaces simbólicos, rutas de salto o entradas duplicadas, y compila el componente WebAssembly en local en cada dispositivo.

## Siguientes pasos

- Consulta cada capacidad, interfaz, regla de herramienta y límite en [Capacidades e interfaces](/es/docs/plugins/capabilities-and-interfaces/).
- Lee [Descripción general de plugins](/es/docs/plugins/overview/) para ver cómo se comportan permisos, actualizaciones y ajustes en ejecución.
- Explora las guías completas del repositorio en [docs/plugins/README.md](https://github.com/lobbystack/noura/blob/main/docs/plugins/README.md) y [docs/plugins/rust.md](https://github.com/lobbystack/noura/blob/main/docs/plugins/rust.md).
