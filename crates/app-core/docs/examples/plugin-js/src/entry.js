import * as plugin from './plugin.js';
import { wrap } from './defaults.js';

export const {
	view,
	objectTypes,
	commands,
	inbox,
	settings,
	kernelEvents,
	configEvents,
	calendarChanges,
	reminders,
	tools,
} = wrap(plugin);
