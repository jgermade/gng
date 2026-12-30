// Saved games: one that is kept by itself, and the slots of the player. They are short, so they
// go where the page can write at once, even while it is being closed.

import { storage } from './storage.js';

const NAME = 'gng-saves';
/** The last game, which is saved by itself, apart from the slots. */
export const AUTO = 'auto';
/** The pictures are apart: they are much longer, and only the slots have them. */
const PICTURE = 'gng-picture-';
/** The slot where the game that is played was saved or loaded, or null. */
let current = null;

function read() {
  try { return JSON.parse(storage.getItem(NAME)) ?? {}; } catch { return {}; }
}

function write(saves) {
  try { storage.setItem(NAME, JSON.stringify(saves)); return true; } catch { return false; }
}

const pack = (bytes) => btoa(bytes.reduce((text, byte) => text + String.fromCharCode(byte), ''));
const unpack = (text) => Uint8Array.from(atob(text), (letter) => letter.charCodeAt(0));

/** Saves the game of the engine in a slot. Returns whether it could. */
export function save(game, slot, picture = '') {
  const bytes = game.save();
  if (!bytes) return false;
  const [stage, score, lives] = [game.stage(), game.score(), game.lives()];
  const kept = { game: pack(bytes), when: Date.now(), stage, score, lives };
  if (slot === AUTO) return write({ ...read(), [AUTO]: { ...kept, slot: current } });
  if (!write({ ...read(), [slot]: kept })) return false;
  current = Number(slot);
  // The game counts more than its picture.
  try { storage.setItem(PICTURE + slot, picture); } catch { storage.removeItem(PICTURE + slot); }
  return true;
}

/** The next game does not come from any slot. */
export function leaveSlot() { current = null; }

/** What is in a slot, without the game: `when`, `stage`, `score`, `lives` and `picture`. The last
 * game has the `slot` that it comes from, if there is one. */
export function look(slot) {
  const { game, ...kept } = read()[slot] ?? {};
  return game ? { ...kept, picture: storage.getItem(PICTURE + slot) } : null;
}

export function remove(slot) {
  const { [slot]: gone, ...others } = read();
  if (gone && write(others)) storage.removeItem(PICTURE + slot);
  if (current === Number(slot)) current = null;
}

/** Goes on with the game of a slot. Returns the sounds to play then, or null if there is no game. */
export function load(game, slot) {
  try {
    const kept = read()[slot];
    const sounds = kept ? game.restore(unpack(kept.game)) : null;
    if (sounds) current = slot === AUTO ? kept.slot ?? null : Number(slot);
    return sounds;
  } catch { return null; }
}
