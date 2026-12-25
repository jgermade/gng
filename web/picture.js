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
    game.setSoft(settings.edges !== '');
    if (image?.width !== width) {
      image = new ImageData(width, HEIGHT);
      canvas.width = width;
    }
    // It may be in pause.
    draw();
  }

  addEventListener('resize', apply);
  return {
    apply,
    draw,
    /** Also after another ROM is loaded. */
    show(loaded) { game = loaded; apply(); },
  };
}
