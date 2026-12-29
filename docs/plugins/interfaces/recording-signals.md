# Show and sound a recording

The `recording-signals` interface shows Noura's recording indicator above every app, full-screen ones too, and plays its sounds when a recording starts, stops or hears nothing. Import it from `noura:plugin/recording-signals@0.1.1`. Each call needs the `speech` capability; without it, the call throws `capability-not-declared` with `speech`.

Noura draws the indicator and plays the sounds from the recording itself. The indicator says Noura listens only while sound arrives from the microphone, and it moves with your voice. Your plugin chooses where the indicator shows and whether sounds play, for the recordings it starts here.

## Functions

- `indicatorAvailable()`: whether this desktop lets the indicator show. Sounds play either way.
- `start(options, signals)`: start a recording as [`speech.start`](speech.md#functions) does, with these signals, and get its ID. `signals` holds the `indicator`, `top` or `bottom`, or nothing for no indicator, and whether `sounds` play. The indicator shows before the microphone opens, and says so when the recording can't start. Read, stop, cancel and forget the recording through [`speech`](speech.md).
- `handsFree(id)`: the recording goes on after you let go of the shortcut, so the indicator shows its time.
- `setNextWaiting(id, waiting)`: whether another recording waits for this one's text. The indicator shows a dot while one does.
- `finish(id, outcome)`: say what became of a finished recording's text: `done`, `nothing-heard` or `not-pasted`. Call it once, before `forget`. Without it, the indicator leaves two seconds after the text is ready. When a recording fails, Noura says so itself.
- `preview(signals)`: show and play these signals for two seconds without a recording. It works only in answer to something you did on your plugin's page in Settings.

## Example

This plugin records while you hold a shortcut, with the indicator at the bottom of the screen, and copies what you said. Its manifest declares `speech`, `global-shortcuts` and `paste`:

```toml
id = "example-signals"
name = "Voice Copy"
version = "0.1.0"
interface-version = "0.1.1"
entry = "dist/plugin.wasm"
platforms = ["desktop"]

[[capabilities]]
name = "speech"

[[capabilities]]
name = "global-shortcuts"
shortcuts = [{ id = "talk", title = "Talk", keys = "Ctrl+Alt+T" }]

[[capabilities]]
name = "paste"
```

The shortcut starts and stops the recording. Once the text is ready, the plugin copies it, tells the indicator how it went and forgets the recording:

```ts
import type { KernelEventsExports } from '@nouraapp/plugin-types/0.1.1';
import type { KernelEvent } from 'noura:plugin/kernel-events@0.1.1';
import { copy } from 'noura:plugin/paste@0.1.1';
import { finish, start } from 'noura:plugin/recording-signals@0.1.1';
import { forget, readRecording, stop } from 'noura:plugin/speech@0.1.1';

let recording: string | undefined;

function copyText(id: string): void {
	const { state, segments } = readRecording(id);
	if (state === 'finished') {
		const text = segments.map((segment) => segment.text).join(' ');
		if (text) {
			copy(text);
		}
		finish(id, text ? 'done' : 'nothing-heard');
	}
	if (state === 'finished' || state === 'failed') {
		forget(id);
	}
}

export const kernelEvents: KernelEventsExports = {
	handleKernelEvent(event: KernelEvent) {
		if (event.tag === 'shortcut-pressed') {
			try {
				recording = start(
					{ sources: ['microphone'] },
					{ indicator: 'bottom', sounds: true },
				);
			} catch {
				// The indicator already says it can't record.
				recording = undefined;
			}
		} else if (event.tag === 'shortcut-released' && recording) {
			stop(recording);
			recording = undefined;
		} else if (event.tag === 'recording-changed') {
			copyText(event.val);
		}
	},
};
```

## Limits on signals

- A recording that another plugin started, or that `speech.start` started, throws `not-found`.
- Each plugin's sounds come at least a second apart. The one exception is the sound that ends a recording, which can follow that recording's own start sound. Any other stop sound that would come sooner doesn't play.
- A recording that hears the system audio plays no sounds, since it would record them.
- `preview` throws `failed` while anything records.
- On a Wayland desktop with neither layer shell nor X11, `indicatorAvailable` returns `false`.
- The mock host can't record, so `start` fails there. It keeps your previews in `host.signalPreviews`.
