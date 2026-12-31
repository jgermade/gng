// The canvas: as wide as the window in stages, or as the original, and with its shape.

import { WIDTH, HEIGHT } from './engine.js';
import { settings } from './settings.js';

const root = document.documentElement;

export function createPicture(canvas) {
  const context = canvas.getContext('2d');
  let game = null;
  let image = null;

  function draw() {
    game.draw(image);
    context.putImageData(image, 0, 0);
  }

  function apply() {
    const [across, down] = settings.shape.split('/').map(Number);
    // Proportion of the window over that of the original picture.
    const room = settings.wide ? innerWidth / innerHeight / (across / down) : 1;
    // Portrait windows get the original one: this never makes it narrower.
    const width = game?.setWidth(Math.max(WIDTH, Math.floor(WIDTH * room))) || WIDTH;
    root.style.setProperty('--shape', across / down * width / WIDTH);
    root.style.setProperty('--pixels', settings.pixels);
    if (!game) return;
    game.setEdges({ on: 1, bright: 2 }[settings.edges] ?? 0);
    game.setFixes(settings.fixes === 'on');
    if (image?.width !== width) {
      image = new ImageData(width, HEIGHT);
      canvas.width = width;
    }
    // It may be in pause.
    draw();
  }

  /** A small picture of the game around Arthur, as an address. */
  function small() {
    /** Lines between the time and the weapon. */
    const [top, tall] = [40, 152];
    const [across, down] = settings.shape.split('/').map(Number);
    const wide = tall * (16 / 9) * (WIDTH / HEIGHT) / (across / down);
    const left = Math.min(Math.max(game.arthurAt() - wide / 2, 0), canvas.width - wide);
    const copy = Object.assign(document.createElement('canvas'), { width: 320, height: 180 });
    copy.getContext('2d').drawImage(canvas, left, top, wide, tall, 0, 0, copy.width, copy.height);
    return copy.toDataURL('image/jpeg', 0.85);
  }

  addEventListener('resize', apply);
  return {
    apply,
    draw,
    small,
    /** Also after another ROM is loaded. */
    show(loaded) { game = loaded; apply(); },
  };
}
