// Collects keyboard, gamepad and touch input into one bit mask (see gng_core::Input).

import { settings } from './settings.js';

const BUTTONS = { right: 1, left: 2, down: 4, up: 8, fire: 16, jump: 32, start: 64 };
/** Those that do something when they are pressed, and not while they are held. */
const PRESSES = BUTTONS.fire | BUTTONS.jump | BUTTONS.start;
// Center of the touch pad without direction, in parts of its width, and how much of a movement
// must go to a side to count: with a half, diagonals are 30 degrees wide.
const DEAD_ZONE = 0.1;
const DIAGONAL = 0.5;

/** The button of the game that a key presses, if any. */
const buttonOf = (code) => Object.keys(settings.keys).find((name) => settings.keys[name].includes(code));

/** From a finger to the center of a control. */
function distance(e, control) {
  const box = control.getBoundingClientRect();
  return Math.hypot(e.clientX - (box.left + box.width / 2), e.clientY - (box.top + box.height / 2));
}

export function createInput(touchPanel) {
  const keys = new Map();
  const touches = new Map();
  // A quick tap between two frames must still count as a press.
  let tapped = 0;
  // What the game was given in the last frame, and what the gamepad held then.
  let given = 0;
  let padded = 0;
  // What a gamepad held when the menu closed, until it is released.
  let stale = 0;

  addEventListener('keydown', (e) => {
    const name = buttonOf(e.code);
    if (!name || e.target.closest?.('button, input') || e.metaKey || e.altKey) return;
    e.preventDefault();
    // One held since before the menu closed does nothing until it is pressed again.
    if (e.repeat) return;
    keys.set(e.code, name);
    tapped |= BUTTONS[name];
  });
  addEventListener('keyup', (e) => keys.delete(e.code));
  addEventListener('blur', () => { keys.clear(); touches.clear(); paint(); });

  const pad = touchPanel.querySelector('.pad');
  /** Directions of a finger that began on the pad, wherever it is now. Also two at once. */
  const directions = (e) => {
    const box = pad.getBoundingClientRect();
    const x = e.clientX - (box.left + box.width / 2);
    const y = e.clientY - (box.top + box.height / 2);
    const far = Math.hypot(x, y);
    if (far < box.width * DEAD_ZONE) return [];
    const names = [];
    if (Math.abs(x) > far * DIAGONAL) names.push(x > 0 ? 'right' : 'left');
    if (Math.abs(y) > far * DIAGONAL) names.push(y > 0 ? 'down' : 'up');
    return names;
  };
  const thumb = ['fire', 'jump'].map((name) => touchPanel.querySelector(`[data-button="${name}"]`));
  /** The button for the right thumb that is nearest to it: nobody looks where it lands. */
  const nearest = (e) => thumb.reduce((a, b) => (distance(e, b) < distance(e, a) ? b : a)).dataset.button;
  /** What a finger works until it is lifted, by where it began. */
  const zoneOf = (e) => {
    if (e.target.closest('[data-button="start"]')) return 'start';
    if (pad.contains(e.target)) return 'pad';
    if (e.target.closest('.actions')) return 'actions';
    // The player may have moved them: it is for the nearest ones.
    return Math.min(...thumb.map((button) => distance(e, button))) < distance(e, pad) ? 'actions' : 'pad';
  };
  const track = (e, zone) => {
    const before = touches.get(e.pointerId)?.names ?? [];
    const names = { pad: directions, actions: (at) => [nearest(at)], start: () => ['start'] }[zone](e);
    for (const name of names) if (!before.includes(name)) tapped |= BUTTONS[name];
    touches.set(e.pointerId, { zone, names });
    paint();
  };
  const release = (e) => { if (touches.delete(e.pointerId)) paint(); };
  const touched = () => [...touches.values()].flatMap(({ names }) => names);
  const paint = () => {
    const held = touched();
    for (const b of touchPanel.querySelectorAll('[data-button]')) b.classList.toggle('held', held.includes(b.dataset.button));
  };
  touchPanel.addEventListener('pointerdown', (e) => {
    e.preventDefault();
    e.target.releasePointerCapture?.(e.pointerId);
    track(e, zoneOf(e));
  });
  addEventListener('pointermove', (e) => { if (touches.has(e.pointerId)) track(e, touches.get(e.pointerId).zone); });
  // A fast movement is not a fling of the page: Chromium would take the next tap, on any button, as
  // the one that stops it.
  touchPanel.addEventListener('touchstart', (e) => e.preventDefault(), { passive: false });
  // A long press is not for the menu of the browser.
  touchPanel.addEventListener('contextmenu', (e) => e.preventDefault());
  addEventListener('pointerup', release);
  addEventListener('pointercancel', release);

  const gamepad = () => {
    let mask = 0;
    for (const pad of navigator.getGamepads?.() ?? []) {
      if (!pad) continue;
      const on = (i) => pad.buttons[i]?.pressed;
      const [x = 0, y = 0] = pad.axes;
      if (on(15) || x > 0.5) mask |= BUTTONS.right;
      if (on(14) || x < -0.5) mask |= BUTTONS.left;
      if (on(13) || y > 0.5) mask |= BUTTONS.down;
      if (on(12) || y < -0.5) mask |= BUTTONS.up;
      if (on(2) || on(1)) mask |= BUTTONS.fire;
      if (on(0)) mask |= BUTTONS.jump;
      if (on(9)) mask |= BUTTONS.start;
    }
    return mask;
  };

  return {
    /** Buttons for the next frame. */
    read() {
      const pad = gamepad();
      stale &= pad;
      tapped |= pad & ~stale & ~padded;
      padded = pad;
      let mask = tapped | (pad & ~stale);
      for (const name of [...keys.values(), ...touched()]) mask |= BUTTONS[name] ?? 0;
      // Pressed again before the game saw it up, or while something else holds it: it goes up for a
      // frame, or the game would not notice.
      const again = tapped & given & PRESSES;
      tapped = again;
      given = mask & ~again;
      return given;
    },
    /** Forgets what is held, when the game goes on after a pause. */
    release() {
      keys.clear();
      touches.clear();
      paint();
      tapped = 0;
      stale = gamepad();
    },
  };
}
