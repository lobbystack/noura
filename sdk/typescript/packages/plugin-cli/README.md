# @nouraapp/plugin-cli

The `noura-plugin` command builds a TypeScript plugin for [Noura](https://noura.app) into a WebAssembly component. Run it in the plugin's folder, or name the folder after the command:

- `noura-plugin build`: build `src/plugin.ts` into the component `plugin.toml` names
- `noura-plugin dev`: build, then build again each time you save
- `noura-plugin package`: build, then write the release archive

[`@nouraapp/create-plugin`](https://www.npmjs.com/package/@nouraapp/create-plugin) starts a project with this command set up. The [plugin guide](https://github.com/lobbystack/noura/blob/main/docs/plugins/README.md) covers the manifest and the build.
