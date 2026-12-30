// The program that shows this page inside of it (see engine/gng.sdk.js), or null when the page is
// opened by itself. It gives the ROM and the folder of the game, and is told what happens.

function find() {
  // Asking is an error if the page around is of another site.
  try { return window.frameElement?.gngHost ?? null; } catch { return null; }
}

export const host = find();
