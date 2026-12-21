// Default exports for Noura plugins built with componentize-qjs.
// Adapted from Noura's MIT-licensed sdk/typescript/packages/plugin-cli/src/build.ts.

const nothing = () => [];
const ignore = () => {};
const none = () => undefined;

// Noura gives plugins no console, so install a quiet stub if absent.
if (typeof globalThis.console === 'undefined') {
	globalThis.console = new Proxy({}, { get: () => ignore });
}

export function wrap(plugin) {
	const exported = (name) => plugin[name];
	const part = (offered, defaults) =>
		Object.fromEntries(
			Object.entries(defaults).map(([name, fallback]) => [
				name,
				typeof offered?.[name] === 'function' ? offered[name].bind(offered) : fallback,
			]),
		);

	return {
		view: part(exported('view'), {
			pages: nothing,
			render: nothing,
			sidebar: nothing,
			rows: nothing,
			handleEvent: ignore,
		}),
		objectTypes: part(exported('objectTypes'), {
			types: nothing,
			renderPanel: nothing,
			handlePanelEvent: ignore,
		}),
		commands: part(exported('commands'), {
			commands: nothing,
			run: (id) => {
				throw `The plugin has no command ${id}.`;
			},
		}),
		inbox: part(exported('inbox'), {
			sections: nothing,
			renderSection: nothing,
			handleSectionEvent: ignore,
		}),
		settings: part(exported('settings'), {
			page: none,
			renderSettings: nothing,
			handleSettingsEvent: ignore,
		}),
		kernelEvents: part(exported('kernelEvents'), {
			handleKernelEvent: ignore,
		}),
		configEvents: part(exported('configEvents'), {
			configChanged: ignore,
		}),
		tools: part(exported('tools'), {
			tools: nothing,
			callTool: (name) => {
				throw `The plugin has no tool ${name}.`;
			},
		}),
	};
}
