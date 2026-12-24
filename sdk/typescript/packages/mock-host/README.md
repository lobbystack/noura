# @nouraapp/mock-host

Runs a built [Noura](https://noura.app) plugin in Node against a mock of Noura, so you can test it without the app:

```ts
import { createMockHost } from '@nouraapp/mock-host';

const host = await createMockHost({ files: { 'Plan.md': 'plan' } });
console.log(await host.texts('main'));
await host.press('main', 'press');
await host.close();
```

The mock host refuses each call that `plugin.toml` doesn't declare, as Noura does. The [plugin guide](https://github.com/lobbystack/noura/blob/main/docs/plugins/README.md#test-it-against-the-mock-host) lists what you can seed and drive, and what the mock leaves out.
