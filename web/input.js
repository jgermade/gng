// Collects keyboard, gamepad and touch input into one bit mask (see gng_core::Input).

import { settings } from './settings.js';

const BUTTONS = { right: 1, left: 2, down: 4, up: 8, fire: 16, jump: 32, start: 64 };

/** The button of the game that a key presses, if any. */
const buttonOf = (code) => Object.keys(settings.keys).find((name) => settings.keys[name].includes(code));

export function createInput(touchPanel) {
  const keys = new Map();
  const touches = new Map();
  // A quick tap between two frames must still count as a press.
  let tapped = 0;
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
  addEventListener('blur', () => { keys.clear(); touches.clear(); });

  const track = (e) => {
    const button = document.elementFromPoint(e.clientX, e.clientY)?.closest('[data-button]');
    const name = button?.dataset.button;
    if (name && touches.get(e.pointerId) !== name) tapped |= BUTTONS[name];
    touches.set(e.pointerId, name);
    paint();
  };
  const release = (e) => { touches.delete(e.pointerId); paint(); };
  const paint = () => {
    const held = new Set(touches.values());
    for (const b of touchPanel.querySelectorAll('[data-button]')) b.classList.toggle('held', held.has(b.dataset.button));
  };
  touchPanel.addEventListener('pointerdown', (e) => {
    e.preventDefault();
    e.target.releasePointerCapture?.(e.pointerId);
    track(e);
  });
  touchPanel.addEventListener('pointermove', (e) => { if (touches.has(e.pointerId)) track(e); });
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
      let mask = tapped | (pad & ~stale);
      tapped = 0;
      for (const name of [...keys.values(), ...touches.values()]) mask |= BUTTONS[name] ?? 0;
      return mask;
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
