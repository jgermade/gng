// Thin wrapper over the raw exports of the WebAssembly module (crates/gng-web).

export const WIDTH = 384;
export const HEIGHT = 224;

export async function loadEngine(url) {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`Cannot load the engine (${response.status})`);
  const { module, instance } = await WebAssembly.instantiate(await response.arrayBuffer(), {});
  const wasm = instance.exports;
  // Views must be created again after every call that may grow the memory.
  const bytes = (at, length) => new Uint8Array(wasm.memory.buffer, at, length);

  return {
    module,
    /** Starts a game from the bytes of a ROM ZIP. Throws with a readable message. */
    load(zip) {
      const at = wasm.upload_buffer(zip.length);
      bytes(at, zip.length).set(zip);
      if (!wasm.load()) {
        throw new Error(new TextDecoder().decode(bytes(wasm.message_ptr(), wasm.message_len())));
      }
    },
    /** Advances one frame and returns the numbers of the sounds to play. */
    step(buttons) {
      const count = wasm.step(buttons);
      return count ? [...bytes(wasm.sounds_ptr(), count)] : [];
    },
    /** Leaves the game and shows the title. */
    restart() { wasm.restart(); },
    /** Whether the title is shown, which waits for the start button. */
    onTitle() { return wasm.on_title() === 1; },
    /** Draws the current frame into an ImageData. */
    draw(image) {
      image.data.set(bytes(wasm.draw(), WIDTH * HEIGHT * 4));
    },
  };
}
