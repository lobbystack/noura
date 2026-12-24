import type { ViewExports } from '@nouraapp/plugin-types/0.1.0';
import type { Node } from 'noura:plugin/ui@0.1.0';

export const view: ViewExports = {
	pages: () => [{ id: 'hello', title: 'Hello' }],
	render: (): Node[] => [
		{
			id: 'root',
			kind: { tag: 'text', val: 'Hello from a Noura plugin.' },
			children: new Uint32Array(),
		},
	],
};
