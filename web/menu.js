// The pause menu, over the blurred game. It is used with the keyboard, a gamepad, a mouse or a
// finger: every option is a real control of the page, and moving around only moves the focus.

import { leftByPlayer } from './fullscreen.js';
import { t } from './i18n.js';
import { AUTO } from './saves.js';
import { SLOTS, card, continueButton, nearest } from './slots.js';
import { DEFAULT_KEYS, exchangeKey, keep, settings } from './settings.js';

const $ = (id) => document.getElementById(id);
const ACTIONS = { up: t('Up'), down: t('Down'), left: t('Left'), right: t('Right'), fire: t('Throw'), jump: t('Jump'), start: t('Start') };
const KEY_NAMES = {
  ArrowUp: '↑', ArrowDown: '↓', ArrowLeft: '←', ArrowRight: '→',
  ControlLeft: t('Left Ctrl'), ControlRight: t('Right Ctrl'), ShiftLeft: t('Left Shift'), ShiftRight: t('Right Shift'), Space: t('Space'),
};
const keyName = (code) => KEY_NAMES[code] ?? code.replace(/^(Key|Digit)/, '').replace(/([a-z])([A-Z])/g, '$1 $2');
/** Options of the picture and of the rules, with the names that they have in the settings. */
const OPTIONS = ['shape', 'wide', 'edges', 'pixels', 'fixes'];
const WAYS = { up: [0, -1], down: [0, 1], left: [-1, 0], right: [1, 0] };
/** Buttons of the standard gamepad. */
const PAD = { up: 12, down: 13, left: 14, right: 15, accept: 0, back: 1, bar: 2, remove: 3, start: 9 };
// Milliseconds until a direction repeats, and between repetitions.
const REPEAT_AFTER = 400;
const REPEAT_EACH = 120;

/**
 * `game` has what the menu cannot do by itself: `started()`, `waitsForStart()`, `pause(on)`, `restart()`,
 * `applyPicture()`, `setVolume(percent)`, `chooseRom()`, `forgetRom()`, `leave()`, or null if there is nowhere to go,
 * `saves` with `look(slot)`, `save(slot)`, `load(slot)`, `remove(slot)` and `playing()`, and `touch`, the editor of the controls on the screen.
 */
export function createMenu(game) {
  const root = document.documentElement;
  const menu = $('menu');
  const openedPage = () => menu.querySelector('.page:not([hidden])');
  const isBar = () => root.classList.contains('bar');
  // Which hints are shown.
  let used = 'keys';
  // The next key is for this action.
  let waiting = null;
  let message = '';
  // What waits for a yes.
  let asked = null;
  // The saved games were offered before playing: there is nothing to go back to.
  let offered = false;

  for (let volume = 0; volume <= 100; volume += 10) $('volume').add(new Option(`${volume}`));
  for (const row of menu.querySelectorAll('.option')) {
    row.insertAdjacentHTML('beforeend', '<span class="value" aria-hidden="true"><i>‹</i><b></b><i>›</i></span>');
  }

  function apply() {
    game.applyPicture();
    game.setVolume(settings.volume);
    for (const name of [...OPTIONS, 'volume']) $(name).value = settings[name];
    $('fullscreen').value = document.fullscreenElement ? 'on' : '';
    showValues();
  }

  function showValues() {
    for (const row of menu.querySelectorAll('.option')) {
      row.querySelector('b').textContent = row.querySelector('select').selectedOptions[0]?.text ?? '';
    }
  }

  function showSlots() {
    const playing = game.saves.playing();
    // While somebody plays, the last game is that one. In the title there is nothing to put in the
    // empty slots, so only the others are seen.
    const last = playing ? null : game.saves.look(AUTO);
    const full = SLOTS.filter(game.saves.look);
    const shown = playing || !(last || full.length) ? SLOTS : full;
    const places = shown.map((slot) => {
      const place = document.createElement('div');
      place.append(card(slot, game.saves.look(slot), playing));
      if (last?.slot === slot) place.append(continueButton(last));
      return place;
    });
    $('slots').replaceChildren(...places);
    $('slots').style.setProperty('--cards', shown.length);
    // A game that was never saved in a slot.
    $('no-slot').replaceChildren(...(last && !full.includes(last.slot) ? [continueButton(last)] : []));
  }

  /** Back to the cards, on a button of one of them. */
  function openSlots(slot, text) {
    openPage('saves-page', `[data-slot="${slot}"] .do button`);
    say(text);
  }

  /** Asks before something is lost. */
  function ask(slot, question, yes, detail, action) {
    asked = { slot, action };
    $('ask-page').dataset.title = question;
    $('yes').textContent = yes;
    openPage('ask-page');
    say(detail);
  }

  function useSlot(what, slot) {
    const kept = game.saves.look(slot);
    const save = () => openSlots(slot, game.saves.save(slot) ? t('Saved in slot {slot}.', { slot }) : t('There is no game to save now.'));
    if (what === 'load' || what === 'continue') {
      if (game.saves.load(what === 'load' ? slot : AUTO)) close();
      else say(t('This game cannot be loaded.'));
    } else if (what === 'delete') {
      if (!kept) return;
      ask(slot, t('Delete slot {slot}?', { slot }), t('Delete'), t('This cannot be undone.'), () => {
        game.saves.remove(slot);
        openSlots(slot, t('Deleted.'));
      });
    } else if (kept) {
      ask(slot, t('Save in slot {slot}?', { slot }), t('Save'), t('The game of stage {stage} that is there is lost.', kept), save);
    } else save();
  }

  const slotHere = () => document.activeElement?.closest('.card')?.dataset.slot;

  function showKeys() {
    const rows = Object.entries(ACTIONS).map(([action, name]) => {
      const row = document.createElement('div');
      row.className = 'keys';
      row.append(Object.assign(document.createElement('span'), { textContent: name }));
      settings.keys[action].forEach((code, place) => {
        const button = document.createElement('button');
        const asked = waiting?.action === action && waiting.place === place;
        button.textContent = asked ? '…' : keyName(code);
        button.ariaLabel = `${name}: ${asked ? t('press a key') : keyName(code)}`;
        button.addEventListener('click', () => { waiting = { action, place }; showKeys(); showNote(); });
        button.dataset.key = `${action} ${place}`;
        row.append(button);
      });
      return row;
    });
    const focused = document.activeElement?.dataset.key;
    $('controls').replaceChildren(...rows);
    if (focused) $('controls').querySelector(`[data-key="${focused}"]`)?.focus();
  }

  function showNote() {
    const here = document.activeElement?.closest('[data-note]')?.dataset.note;
    const ofPage = waiting ? t('Press the new key.')
      : openedPage().id === 'controls-page' ? t('Gamepad: A jumps, X or B throws, Start opens this menu.') : '';
    $('note').textContent = message || (here ?? ofPage);
    showHints();
  }

  function showHints() {
    const [accept_, back_, bar_, remove_] = { keys: ['Enter', 'Esc', 'C', t('Del')], pad: ['A', 'B', 'X', 'Y'], hand: ['', '', '', ''] }[used];
    const hints = [];
    const main = openedPage().id === 'main-page';
    if (waiting) hints.push([back_, t('Cancel'), back]);
    else {
      const changes = document.activeElement?.matches('select, .keys button');
      if (used !== 'hand') hints.push([accept_, changes ? t('Change') : t('Choose'), accept]);
      hints.push([back_, main ? t('Play') : offered && openedPage().id === 'saves-page' ? t('Title screen') : t('Back'), back]);
      if (slotHere() && used !== 'hand' && !document.activeElement.closest('.empty')) hints.push([remove_, t('Delete'), () => useSlot('delete', slotHere())]);
      if (openedPage().id === 'picture-page' && !isBar()) hints.push([bar_, t('See the picture'), changeBar]);
    }
    $('hints').replaceChildren(...hints.map(([key, what, action]) => {
      const button = document.createElement('button');
      button.append(Object.assign(document.createElement('b'), { textContent: key }), what);
      button.tabIndex = -1;
      button.addEventListener('click', action);
      return button;
    }));
  }

  function use(what) {
    if (used === what) return;
    used = what;
    if (!menu.hidden) showHints();
  }

  function openPage(id, from) {
    waiting = null;
    message = '';
    root.classList.remove('bar');
    for (const page of menu.querySelectorAll('.page')) page.hidden = page.id !== id;
    $('menu-title').textContent = offered && id === 'saves-page' ? t('Load game') : $(id).dataset.title;
    if (id === 'controls-page') showKeys();
    if (id === 'saves-page') {
      showSlots();
      from ??= '.do button';
    }
    $('sheet').scrollTop = 0;
    ((from && $(id).querySelector(from)) || places()[0]).focus();
    showNote();
    // The note takes some of the place.
    document.activeElement.scrollIntoView({ block: 'nearest' });
  }

  function open() {
    if (!game.started() || !menu.hidden || game.touch.isOpen()) return;
    menu.hidden = false;
    root.classList.add('paused');
    game.pause(true);
    apply();
    openPage('main-page');
  }

  /** Before playing, the games that can go on, with the last one chosen. */
  function offer() {
    if (![AUTO, ...SLOTS].some(game.saves.look)) return;
    open();
    offered = true;
    openPage('saves-page', game.saves.look(AUTO) ? '.continue' : '.load');
  }

  function say(text) { message = text; showNote(); }

  function close() {
    menu.hidden = true;
    offered = false;
    root.classList.remove('paused', 'bar');
    waiting = null;
    game.pause(false);
    $('screen').focus();
  }

  function back() {
    if (waiting) { waiting = null; showKeys(); showNote(); }
    else if (isBar()) changeBar();
    else if (openedPage().id === 'main-page') close();
    else if (offered && openedPage().id === 'saves-page') { game.restart(); close(); }
    else if (openedPage().id === 'ask-page') openSlots(asked.slot, '');
    else openPage('main-page', `[data-page="${openedPage().id}"]`);
  }

  /** Leaves only the chosen option, at the bottom, to see what it does to the picture. */
  function changeBar() {
    if (openedPage().id !== 'picture-page') return;
    root.classList.toggle('bar');
    if (!document.activeElement.matches('select')) places()[0].focus();
    showNote();
  }

  const places = () => [...openedPage().querySelectorAll('button, select')].filter((e) => e.getClientRects().length);

  function change(select, step) {
    const { options, selectedIndex } = select;
    // The volume does not jump from one end to the other.
    const end = select.id === 'volume' && !options[selectedIndex + step];
    if (end) return;
    select.selectedIndex = (selectedIndex + step + options.length) % options.length;
    select.dispatchEvent(new Event('change', { bubbles: true }));
  }

  function go(x, y) {
    if (waiting) return;
    const now = document.activeElement;
    if (x && now.matches('select')) { change(now, x); return; }
    const all = places();
    const at = all.indexOf(now);
    if (at < 0) { all[0].focus(); return; }
    if (openedPage().id === 'saves-page') { nearest(now, all, x, y)?.focus(); document.activeElement.scrollIntoView({ block: 'nearest' }); return; }
    let next = all[(at + x + y + all.length) % all.length];
    const keys = now.closest('.keys');
    if (x && (!keys || !keys.contains(next))) return;
    if (y && !x) {
      // By rows: several keys may share one.
      const row = (e) => e.closest('.keys') ?? e;
      const rows = [...new Set(all.map(row))];
      const target = rows[(rows.indexOf(row(now)) + y + rows.length) % rows.length];
      const inside = all.filter((e) => row(e) === target);
      const column = all.filter((e) => row(e) === row(now)).indexOf(now);
      next = inside[Math.min(column, inside.length - 1)];
    }
    next.focus();
    next.scrollIntoView({ block: 'nearest' });
  }

  function accept() {
    const now = document.activeElement;
    if (now.matches('select')) change(now, now.id === 'volume' && !now.options[now.selectedIndex + 1] ? -10 : 1);
    else if (menu.contains(now)) now.click();
    else places()[0].focus();
  }

  /** Takes a key while the menu is open. Returns whether it was for the menu. */
  function useKey(event) {
    if (waiting) {
      if (event.code === 'Escape') back();
      else if (!event.repeat && event.code) {
        keep('keys', exchangeKey(settings.keys, waiting.action, waiting.place, event.code));
        waiting = null;
        showKeys();
        showNote();
      }
      return true;
    }
    const way = { ArrowUp: 'up', ArrowDown: 'down', ArrowLeft: 'left', ArrowRight: 'right' }[event.code];
    if (way) go(...WAYS[way]);
    else if (event.repeat) return ['Escape', 'Enter', 'Space', 'KeyC', 'KeyP'].includes(event.code);
    else if (event.code === 'Escape') back();
    else if (event.code === 'KeyP') close();
    else if (event.code === 'Delete' || event.code === 'Backspace') { if (slotHere()) useSlot('delete', slotHere()); }
    else if (event.code === 'KeyC') changeBar();
    else if (event.code === 'Enter' || event.code === 'Space') accept();
    else return false;
    return true;
  }

  // Before the game sees it.
  addEventListener('keydown', (event) => {
    if (!game.started() || event.metaKey || event.altKey) return;
    if (game.touch.isOpen()) {
      if (event.code === 'Escape') game.touch.finish();
      return;
    }
    if (!menu.hidden) {
      use('keys');
      if (!useKey(event)) return;
    } else if (!event.repeat && (event.code === 'Escape'
      || (event.code === 'KeyP' && !Object.values(settings.keys).flat().includes('KeyP')))) {
      open();
    } else return;
    event.preventDefault();
    event.stopImmediatePropagation();
  }, true);

  const held = {};
  function usePad(name) {
    use('pad');
    if (menu.hidden) {
      if (name === 'start' && !game.waitsForStart()) open();
    } else if (name === 'accept') accept();
    else if (name === 'back') back();
    else if (name === 'bar') changeBar();
    else if (name === 'remove') { if (slotHere()) useSlot('delete', slotHere()); }
    else if (name === 'start') close();
    else go(...WAYS[name]);
  }

  menu.addEventListener('click', (event) => {
    const row = event.target.closest('.option');
    if (!row || event.target.matches('select')) return;
    event.preventDefault();
    const select = row.querySelector('select');
    select.focus();
    if (event.target.matches('i')) change(select, event.target.matches('i:first-child') ? -1 : 1);
    else accept();
  });
  // What is chosen stays so while something else is pressed.
  menu.addEventListener('mousedown', (event) => event.preventDefault());
  menu.addEventListener('focusin', () => { message = ''; showNote(); });
  addEventListener('pointerdown', (event) => use(event.pointerType === 'touch' ? 'hand' : 'keys'), true);

  for (const name of OPTIONS) $(name).addEventListener('change', () => { keep(name, $(name).value); apply(); });
  $('volume').addEventListener('change', () => { keep('volume', Number($('volume').value)); apply(); });
  $('fullscreen-row').hidden = !document.fullscreenEnabled;
  $('fullscreen').addEventListener('change', () => {
    const wanted = $('fullscreen').value ? root.requestFullscreen() : document.exitFullscreen();
    wanted.catch(() => {}).finally(apply);
  });
  // Escape leaves the full screen without telling the page about the key.
  document.addEventListener('fullscreenchange', () => {
    apply();
    if (!document.fullscreenElement && leftByPlayer()) open();
  });
  document.addEventListener('visibilitychange', () => { if (document.hidden) open(); });

  for (const button of menu.querySelectorAll('[data-page]')) {
    button.addEventListener('click', () => openPage(button.dataset.page));
  }
  $('open-menu').addEventListener('click', open);
  $('resume').addEventListener('click', close);
  $('saves-page').addEventListener('click', (event) => {
    const pressed = event.target.closest('[data-do]');
    if (pressed) useSlot(pressed.dataset.do, pressed.dataset.slot);
  });
  $('no').addEventListener('click', back);
  $('yes').addEventListener('click', () => asked.action());
  $('restart').addEventListener('click', () => { game.restart(); close(); });
  $('edit-touch').hidden = !matchMedia('(pointer: coarse)').matches;
  $('edit-touch').addEventListener('click', () => {
    menu.hidden = true;
    game.touch.open(() => { menu.hidden = false; openPage('controls-page'); });
  });
  $('reset-keys').addEventListener('click', () => { keep('keys', structuredClone(DEFAULT_KEYS)); showKeys(); });
  // Inside of another program, the ROM is its matter.
  menu.querySelector('[data-page="rom-page"]').hidden = game.leave !== null;
  $('leave').hidden = game.leave === null;
  $('leave').addEventListener('click', () => game.leave());
  $('change-rom').addEventListener('click', game.chooseRom);
  $('forget-rom').addEventListener('click', game.forgetRom);
  apply();

  return {
    offer,
    open,
    close,
    /** Says something that went wrong. */
    say,
    /** Reads the gamepads, once per frame. Directions repeat while they are held. */
    watch(now) {
      const pressed = {};
      for (const pad of navigator.getGamepads?.() ?? []) {
        if (!pad) continue;
        const [x = 0, y = 0] = pad.axes;
        for (const [name, i] of Object.entries(PAD)) pressed[name] ||= pad.buttons[i]?.pressed;
        pressed.left ||= x < -0.5;
        pressed.right ||= x > 0.5;
        pressed.up ||= y < -0.5;
        pressed.down ||= y > 0.5;
      }
      for (const name of Object.keys(PAD)) {
        if (!pressed[name]) { delete held[name]; continue; }
        const again = name in WAYS && now >= held[name];
        if (name in held && !again) continue;
        held[name] = now + (again ? REPEAT_EACH : REPEAT_AFTER);
        usePad(name);
      }
    },
  };
}
