// Thin wrapper over the raw exports of the WebAssembly module (crates/gng-web).

/** Width of the original picture. A wider one shows more of the stage at its sides. */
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
    /** The best scores, as bytes to keep, and how to bring them back. */
    ranking() { return [...bytes(wasm.ranking_ptr(), wasm.ranking_len())]; },
    setRanking(ranking) {
      const at = wasm.upload_buffer(ranking.length);
      bytes(at, ranking.length).set(ranking);
      wasm.ranking_load();
    },
    /** The current game, as bytes to keep, or null if nobody plays. */
    save() {
      const length = wasm.save();
      return length ? bytes(wasm.upload_ptr(), length).slice() : null;
    },
    /** Goes on with a saved game. Returns the sounds to play then, or null if it is not one. */
    restore(saved) {
      const at = wasm.upload_buffer(saved.length);
      bytes(at, saved.length).set(saved);
      const count = wasm.restore();
      return count ? [...bytes(wasm.sounds_ptr(), count)] : null;
    },
    /** Number of the stage, from 1, and the points. */
    stage() { return wasm.stage(); },
    score() { return wasm.score(); },
    /** Lives that are left, as the game shows them. */
    lives() { return wasm.lives(); },
    /** Column of the picture where Arthur is. */
    arthurAt() { return wasm.arthur_at(); },
    /** Whether the title, or the book of "CONTINUE", is shown: both wait for the start button. */
    waitsForStart() { return wasm.waits_for_start() === 1; },
    /** Whether the last game is over, also for who could continue it. */
    nobodyPlays() { return wasm.nobody_plays() === 1; },
    /** Asks for another width of the picture, and returns the one that it takes. */
    setWidth(width) { return wasm.set_width(width); },
    /** Hard (0), soft (1) or soft and bright (2). */
    setEdges(edges) { wasm.set_edges(edges); },
    /** Whether the faults of the original are corrected. */
    setFixes(on) { wasm.set_fixes(on ? 1 : 0); },
    /** Draws the current frame into an ImageData of that width. */
    draw(image) {
      image.data.set(bytes(wasm.draw(), image.width * HEIGHT * 4));
    },
  };
}
