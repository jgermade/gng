// The app of the engine, as a launcher mounts it (`EngineApp` of @wasm-gaming/engine-specs). The
// game has its own menu, so there is little to do: to give it what it needs, and to leave.

import { GngSDK } from '../gng.sdk.js';

export async function mount(target, host) {
  const sdk = new GngSDK({ config: { language: host.locale } })
    .assets({ rom: host.assets.rom })
    .storage({ namespace: host.storage.namespace })
    .mount(target)
    .on('leave', () => host.exit());
  // The gamepads are for the menu of the game too.
  host.input.suspend();
  try {
    const play = await sdk.start();
    return {
      async unmount() {
        await play.destroy();
        host.input.resume();
      },
    };
  } catch (error) {
    host.input.resume();
    throw error;
  }
}
