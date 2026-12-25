// Saved games: one that is kept by itself, and the slots of the player. They are short, so they
// go where the page can write at once, even while it is being closed.

const NAME = 'gng-saves';
const AUTO = 'auto';
/** The pictures are apart: they are much longer, and only the slots have them. */
const PICTURE = 'gng-picture-';

function read() {
  try { return JSON.parse(localStorage.getItem(NAME)) ?? {}; } catch { return {}; }
}

function write(saves) {
  try { localStorage.setItem(NAME, JSON.stringify(saves)); return true; } catch { return false; }
}

const pack = (bytes) => btoa(bytes.reduce((text, byte) => text + String.fromCharCode(byte), ''));
const unpack = (text) => Uint8Array.from(atob(text), (letter) => letter.charCodeAt(0));

/** Saves the game of the engine in a slot. Returns whether it could. */
export function save(game, slot, picture = '') {
  const bytes = game.save();
  if (!bytes) return false;
  const [stage, score, lives] = [game.stage(), game.score(), game.lives()];
  if (!write({ ...read(), [slot]: { game: pack(bytes), when: Date.now(), stage, score, lives } })) return false;
  // The game counts more than its picture.
  try { if (slot !== AUTO) localStorage.setItem(PICTURE + slot, picture); } catch { localStorage.removeItem(PICTURE + slot); }
  return true;
}

/** What is in a slot, without the game: `when`, `stage`, `score`, `lives` and `picture`. */
export function look(slot) {
  const { game, ...kept } = read()[slot] ?? {};
  return game ? { ...kept, picture: localStorage.getItem(PICTURE + slot) } : null;
}

export function remove(slot) {
  const { [slot]: gone, ...others } = read();
  if (gone && write(others)) localStorage.removeItem(PICTURE + slot);
}

/** Goes on with the game of a slot. Returns the sounds to play then, or null if there is no game. */
export function load(game, slot) {
  try {
    const kept = read()[slot];
    return kept ? game.restore(unpack(kept.game)) : null;
  } catch { return null; }
}

/** Keeps the game that is played. Once it is over nothing is kept. */
export function saveAlone(game) {
  if (save(game, AUTO)) return;
  if (!game.save()) remove(AUTO);
}

export const loadAlone = (game) => load(game, AUTO);
