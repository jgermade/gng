// Collects keyboard, gamepad and touch input into one bit mask (see gng_core::Input).

const BUTTONS = { right: 1, left: 2, down: 4, up: 8, fire: 16, jump: 32, start: 64 };

const KEYS = {
  ArrowRight: 'right', ArrowLeft: 'left', ArrowDown: 'down', ArrowUp: 'up',
  KeyX: 'fire', ControlLeft: 'fire', ControlRight: 'fire',
  KeyZ: 'jump', Space: 'jump', Enter: 'start',
};

export function createInput(touchPanel) {
  const keys = new Set();
  const touches = new Map();
  // A quick tap between two frames must still count as a press.
  let tapped = 0;

  addEventListener('keydown', (e) => {
    const name = KEYS[e.code];
    if (!name || e.target.closest?.('button, input') || e.metaKey || e.altKey) return;
    e.preventDefault();
    keys.add(name);
    if (!e.repeat) tapped |= BUTTONS[name];
  });
  addEventListener('keyup', (e) => keys.delete(KEYS[e.code]));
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
      let mask = tapped | gamepad();
      tapped = 0;
      for (const name of [...keys, ...touches.values()]) mask |= BUTTONS[name] ?? 0;
      return mask;
    },
  };
}
