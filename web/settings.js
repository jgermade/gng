// What the player chooses in the menu, remembered on this device.

import { storage } from './storage.js';

const NAME = 'gng-settings';

export const DEFAULT_KEYS = {
  up: ['ArrowUp'], down: ['ArrowDown'], left: ['ArrowLeft'], right: ['ArrowRight'],
  fire: ['KeyX', 'ControlLeft'], jump: ['KeyZ', 'Space'], start: ['Enter'],
};
const DEFAULTS = { shape: '4 / 3', pixels: 'pixelated', wide: 'auto', edges: '', fixes: '', volume: 100, keys: DEFAULT_KEYS, touch: {} };

function read() {
  // Private windows may refuse storage, and what is stored may be of another version.
  try { return JSON.parse(storage.getItem(NAME)) ?? {}; } catch { return {}; }
}

export const settings = structuredClone(DEFAULTS);
for (const [name, value] of Object.entries(read())) {
  if (name !== 'keys' && value !== null && typeof value === typeof DEFAULTS[name]) settings[name] = value;
  if (name !== 'keys') continue;
  for (const [action, codes] of Object.entries(value ?? {})) {
    if (action in DEFAULT_KEYS && Array.isArray(codes)) settings.keys[action] = codes.map(String);
  }
}

export function keep(name, value) {
  settings[name] = value;
  try { storage.setItem(NAME, JSON.stringify(settings)); } catch { /* until the page closes */ }
}

const RANKING = 'gng-ranking';

/** The best scores of this device, or nothing if there are none. */
export function keptRanking() {
  try {
    const ranking = JSON.parse(storage.getItem(RANKING));
    return Array.isArray(ranking) ? ranking : null;
  } catch { return null; }
}

export function keepRanking(ranking) {
  try { storage.setItem(RANKING, JSON.stringify(ranking)); } catch { /* until the page closes */ }
}

/** Gives a key to an action in place of another one. The action that had it takes that one. */
export function exchangeKey(keys, action, place, code) {
  const changed = structuredClone(keys);
  const old = changed[action][place];
  for (const codes of Object.values(changed)) {
    const at = codes.indexOf(code);
    if (at >= 0) codes[at] = old;
  }
  changed[action][place] = code;
  return changed;
}
