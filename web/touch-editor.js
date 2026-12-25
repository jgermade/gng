// Size and place of the controls on the screen, chosen by the player: one arrangement for each
// way of holding the device. Without one, the style sheet decides.

import { keep, settings } from './settings.js';

const $ = (id) => document.getElementById(id);
const root = document.documentElement;
const sideways = matchMedia('(orientation: landscape)');
const way = () => (sideways.matches ? 'landscape' : 'portrait');
const within = (value, low, high) => Math.min(Math.max(value, low), Math.max(low, high));
const SIZES = [0.6, 1.8];

export function createTouchEditor() {
  const panel = $('touch');
  /** What can be moved, by name. */
  const parts = Object.fromEntries(['pad', 'fire', 'jump'].map((name) =>
    [name, panel.querySelector(name === 'pad' ? '.pad' : `[data-button="${name}"]`)]));
  let chosen = 'pad';
  let drag = null;
  let whenDone = null;

  /** The center in parts of the window, and the size over the usual one. */
  const isPlace = (p) => [p?.x, p?.y, p?.size].every(Number.isFinite);
  const arrangement = () => {
    const kept = settings.touch[way()];
    return kept && Object.keys(parts).every((name) => isPlace(kept[name])) ? kept : null;
  };

  function apply() {
    const places = arrangement();
    for (const [name, part] of Object.entries(parts)) {
      part.classList.toggle('placed', places !== null);
      if (!places) { part.style.cssText = ''; continue; }
      const { x, y, size } = places[name];
      const scale = within(size, ...SIZES);
      // Always whole inside the window, which may be another than when it was chosen.
      const [w, h] = [part.offsetWidth * scale / 2, part.offsetHeight * scale / 2];
      part.style.left = `${within(x * innerWidth, w, innerWidth - w)}px`;
      part.style.top = `${within(y * innerHeight, h, innerHeight - h)}px`;
      part.style.scale = scale;
    }
    if (!whenDone) return;
    for (const [name, part] of Object.entries(parts)) part.classList.toggle('chosen', name === chosen);
    $('touch-size').value = Math.round((places?.[chosen].size ?? 1) * 100);
  }

  const change = (places) => {
    keep('touch', { ...settings.touch, [way()]: places });
    apply();
  };
  /** The arrangement, or where the style sheet has everything now. */
  const current = () => structuredClone(arrangement()) ?? Object.fromEntries(Object.entries(parts).map(([name, part]) => {
    const box = part.getBoundingClientRect();
    return [name, { x: (box.left + box.width / 2) / innerWidth, y: (box.top + box.height / 2) / innerHeight, size: 1 }];
  }));

  // While it is edited the controls do not play: they are taken before the game sees the finger.
  panel.addEventListener('pointerdown', (event) => {
    if (!whenDone) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    const name = Object.keys(parts).find((part) => parts[part].contains(event.target));
    if (!name || drag) return;
    chosen = name;
    const box = parts[name].getBoundingClientRect();
    drag = { id: event.pointerId, x: event.clientX - (box.left + box.width / 2), y: event.clientY - (box.top + box.height / 2) };
    $('touch-editor').classList.add('aside');
    apply();
  }, true);
  addEventListener('pointermove', (event) => {
    if (!drag || event.pointerId !== drag.id) return;
    const places = current();
    places[chosen].x = (event.clientX - drag.x) / innerWidth;
    places[chosen].y = (event.clientY - drag.y) / innerHeight;
    change(places);
  });
  const drop = () => {
    drag = null;
    $('touch-editor').classList.remove('aside');
  };
  for (const type of ['pointerup', 'pointercancel']) {
    addEventListener(type, (event) => { if (event.pointerId === drag?.id) drop(); });
  }
  $('touch-size').addEventListener('input', () => {
    const places = current();
    places[chosen].size = Number($('touch-size').value) / 100;
    change(places);
  });
  $('touch-usual').addEventListener('click', () => change(null));
  $('touch-done').addEventListener('click', () => finish());
  addEventListener('resize', apply);
  sideways.addEventListener('change', () => { drop(); apply(); });

  function finish() {
    const done = whenDone;
    whenDone = null;
    drop();
    $('touch-editor').hidden = true;
    root.classList.remove('editing');
    for (const part of Object.values(parts)) part.classList.remove('chosen');
    done?.();
  }

  return {
    apply,
    finish,
    isOpen: () => whenDone !== null,
    /** Shows the controls to move them, and calls `done` at the end. */
    open(done) {
      whenDone = done;
      $('touch-editor').hidden = false;
      root.classList.add('editing');
      apply();
    },
  };
}
