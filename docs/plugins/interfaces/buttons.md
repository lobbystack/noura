# Give buttons their icons

The `buttons` interface says what a button is for, and Noura draws the icon that fits. Import it from `noura:plugin/buttons@0.1.1`. It needs no capability.

## Functions

- `setIcon(node, icon)`: gives the button with the ID `node`, in the view you're drawing, the icon `icon`. Call it each time you draw the button, from the function that returns the view.

## Icons

- `create`: a plus, for a button that creates something. A page heading without room for the label shows the plus alone.
- `previous` and `next`: arrows, for buttons in a page heading that go to the period before or after.
- `more`: an ellipsis, for a button that opens a menu of the actions with no button of their own. The button needs a menu.
- `repeat`: a loop of arrows, for a button that opens a menu of how often something repeats. The button needs a menu.
- `plain`: no icon, whatever the label says.

## Example

This plugin adds a page with a button that creates a recipe. Its manifest declares `views`:

```toml
id = "example-buttons"
name = "Buttons"
version = "0.1.0"
interface-version = "0.1.1"
entry = "dist/plugin.wasm"
platforms = ["desktop"]

[[capabilities]]
name = "views"
```

The button keeps its plus in every language:

```ts
import type { ViewExports } from '@nouraapp/plugin-types/0.1.1';
import { setIcon } from 'noura:plugin/buttons@0.1.1';
import { current } from 'noura:plugin/locale@0.1.1';
import type { Node } from 'noura:plugin/ui@0.1.1';

export const view: ViewExports = {
	pages: () => [{ id: 'recipes', title: 'Recipes' }],
	render(): Node[] {
		const label = current().startsWith('fr') ? 'Créer une recette' : 'New recipe';
		setIcon('create', 'create');
		return [
			{
				id: 'root',
				kind: { tag: 'panel', val: 'Recipes' },
				children: new Uint32Array([1]),
			},
			{
				id: 'heading',
				kind: { tag: 'heading', val: { text: 'Recipes', level: 'page' } },
				children: new Uint32Array([2]),
			},
			{
				id: 'create',
				kind: { tag: 'button', val: label },
				children: new Uint32Array(),
			},
		];
	},
};
```

## Notes

- A plugin that imports `buttons` needs a version of Noura that has it. Noura 0.7.1 and earlier don't.
- Noura guesses the icon of a button you say nothing about from words in its label, such as `New` or `Previous`, in English, French and Spanish. Any other wording or language gets no icon, so say which icon you want.
