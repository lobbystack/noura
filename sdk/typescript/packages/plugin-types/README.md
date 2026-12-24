# @nouraapp/plugin-types

TypeScript types for the interface between [Noura](https://noura.app) and its plugins, generated from its WebAssembly Interface Types (WIT) definition.

Import what your plugin exports from the version its `plugin.toml` names, and what it calls from `noura:plugin/…` modules:

```ts
import type { ViewExports } from '@nouraapp/plugin-types/0.1.0';
import { listEntries } from 'noura:plugin/workspace@0.1.0';
```

Add `@nouraapp/plugin-types` to `types` in `tsconfig.json`, so TypeScript finds those modules. [`@nouraapp/create-plugin`](https://www.npmjs.com/package/@nouraapp/create-plugin) starts a project that does. The [interface reference](https://github.com/lobbystack/noura/tree/main/docs/plugins/reference) lists every type and function.
