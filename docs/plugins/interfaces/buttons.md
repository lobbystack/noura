# Give buttons their icons and pickers their marks

The `buttons` interface says what a button is for, and Noura draws the icon that fits. It also says whether a picker marks its colored options with a flag or a dot. Import it from `noura:plugin/buttons@0.1.2`. It needs no capability.

## Functions

- `setIcon(node, icon)`: gives the button with the ID `node`, in the view you're drawing, the icon `icon`. Call it each time you draw the button, from the function that returns the view.
- `setPickerMark(node, mark)`: gives the picker with the ID `node`, in the view you're drawing, the mark `mark`. Call it each time you draw the picker, from the function that returns the view.

Noura ignores a call that names a node the view doesn't have.

## Icons

- `create`: a plus, for a button that creates something. A page heading without room for the label shows the plus alone.
- `previous` and `next`: arrows, for buttons in a page heading that go to the period before or after.
- `more`: an ellipsis, for a button that opens a menu of the actions with no button of their own. The button needs a menu.
- `repeat`: a loop of arrows, for a button that opens a menu of how often something repeats. The button needs a menu.
- `plain`: no icon, whatever the label says.

## Marks

- `flag`: a flag, for how urgent something is. A picker you say nothing about shows flags.
- `dot`: a round dot, for any other color, such as a status or a calendar.

## Example

This plugin adds a page with a button that creates a recipe and a picker for the course. Its manifest declares `views`:

```toml
id = "example-buttons"
name = "Buttons"
version = "0.1.0"
interface-version = "0.1.2"
entry = "dist/plugin.wasm"
platforms = ["desktop"]

[[capabilities]]
name = "views"
```

The button keeps its plus in every language, and the courses show dots:

```ts
import type { ViewExports } from '@nouraapp/plugin-types/0.1.2';
import { setIcon, setPickerMark } from 'noura:plugin/buttons@0.1.2';
import { current } from 'noura:plugin/locale@0.1.2';
import type { Node } from 'noura:plugin/ui@0.1.2';

export const view: ViewExports = {
	pages: () => [{ id: 'recipes', title: 'Recipes' }],
	render(): Node[] {
		const label = current().startsWith('fr') ? 'Créer une recette' : 'New recipe';
		setIcon('create', 'create');
		setPickerMark('course', 'dot');
		return [
			{
				id: 'root',
				kind: { tag: 'panel', val: 'Recipes' },
				children: new Uint32Array([1, 3]),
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
			{
				id: 'course',
				kind: {
					tag: 'picker',
					val: {
						label: 'Course',
						options: [
							{ id: 'main', label: 'Main', color: 'green' },
							{ id: 'dessert', label: 'Dessert', color: 'purple' },
						],
						chosen: 'main',
					},
				},
				children: new Uint32Array(),
			},
		];
	},
};
```

## Notes

- A plugin that imports `buttons` needs Noura 0.8.0 or later, and `setPickerMark` needs Noura 0.8.2.
- Noura guesses the icon of a button you say nothing about from words in its label, such as `New` or `Previous`, in English, French and Spanish. Any other wording or language gets no icon, so say which icon you want.
