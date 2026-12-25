// The slots of the saved games, as cards that are all seen at once: the picture of the moment, the
// stage, the lives and the points, and what can be done with each one.

import { AUTO } from './saves.js';

export const SLOTS = [1, 2, 3, 4, 5];

const DATE = new Intl.DateTimeFormat('en', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit', hour12: false });

function make(tag, className, text = '') {
  return Object.assign(document.createElement(tag), { className, textContent: text });
}

function button(what, slot, text, note) {
  const made = make('button', what, text);
  Object.assign(made.dataset, { do: what, slot, note });
  return made;
}

function chip(className, sign, name, value) {
  const made = make('span', `chip ${className}`);
  const icon = make('i', '', sign);
  icon.ariaHidden = 'true';
  made.append(icon, value);
  made.title = name;
  return made;
}

/** How a slot is called in a sentence. */
export const nameOf = (slot) => (slot === AUTO ? 'the last game' : `slot ${slot}`);

/** `kept` is what is in the slot, or null. Without a game to save, a full slot is only loaded. */
export function card(slot, kept, playing) {
  const made = make('article', kept ? 'card' : 'card empty');
  made.dataset.slot = slot;
  const name = make('p', 'name', slot === AUTO ? 'Last game' : `Slot ${slot}`);
  made.ariaLabel = name.textContent;
  if (slot === AUTO) made.classList.add('last');
  const picture = make('div', 'picture');
  const actions = make('div', 'do');
  if (!kept) {
    picture.append(make('span', '', 'Empty'));
    actions.append(button('save', slot, 'Save', `Saves the game in slot ${slot}.`));
    made.append(picture, name, actions);
    return made;
  }
  if (kept.picture) {
    const image = make('img', '');
    image.alt = '';
    image.src = kept.picture;
    picture.append(image);
  }
  const bin = button('delete', slot, '', `Deletes ${nameOf(slot)}.`);
  bin.ariaLabel = `Delete ${nameOf(slot)}`;
  bin.innerHTML = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M2.5 4.5h11M6 4.5v-2h4v2M4 4.5l.6 9h6.8l.6-9M6.7 7v4M9.3 7v4"/></svg>';
  picture.append(make('span', 'tag', `Stage ${kept.stage}`), bin);
  const chips = make('div', 'chips');
  chips.append(
    chip('lives', '♥\uFE0E', 'Lives', `${kept.lives ?? 0}`),
    chip('points', '★\uFE0E', 'Points', kept.score.toLocaleString('en')),
  );
  actions.append(button('load', slot, slot === AUTO ? 'Continue' : 'Load', playing ? 'The current game is lost if it is not saved.' : slot === AUTO ? 'Goes on where you left it.' : `Goes on with slot ${slot}.`));
  if (playing) actions.append(button('save', slot, 'Save', `Takes the place of slot ${slot}.`));
  made.append(picture, name, make('p', 'when', DATE.format(kept.when)), chips, actions);
  return made;
}

/** The control that is nearest to another one in a direction, or null. */
export function nearest(from, all, x, y) {
  const middle = (e) => {
    const box = e.getBoundingClientRect();
    return [box.left + box.width / 2, box.top + box.height / 2];
  };
  const [fromX, fromY] = middle(from);
  let best = null;
  let least = Infinity;
  for (const e of all) {
    const [dx, dy] = middle(e).map((v, i) => v - [fromX, fromY][i]);
    const along = dx * x + dy * y;
    const aside = Math.abs(dx * y) + Math.abs(dy * x);
    const far = along + 3 * aside;
    if (e !== from && along > 4 && far < least) [best, least] = [e, far];
  }
  return best;
}
