import { loadEngine, WIDTH, HEIGHT } from './engine.js';
import { createAudio } from './audio.js';
import { createInput } from './input.js';
import { forget, recall, remember } from './store.js';

const FRAME_MS = 1000 / 60;
const $ = (id) => document.getElementById(id);

const engine = loadEngine('gng.wasm');
const input = createInput($('touch'));
const context = $('screen').getContext('2d');
const image = new ImageData(WIDTH, HEIGHT);
let paused = false;
let muted = false;
// Stays null where audio is not available: the game works without it.
let audio = null;

function run(game) {
  let last = performance.now();
  let pending = 0;
  const tick = (now) => {
    requestAnimationFrame(tick);
    // After a long stall (hidden tab) continue from here instead of catching up.
    pending = Math.min(pending + now - last, 4 * FRAME_MS);
    last = now;
    if (paused) { pending = 0; return; }
    let stepped = false;
    // Half a millisecond of slack keeps 60 Hz screens at exactly one step per refresh.
    while (pending >= FRAME_MS - 0.5) {
      const sounds = game.step(input.read());
      audio?.play(sounds);
      pending -= FRAME_MS;
      stepped = true;
    }
    if (stepped) {
      game.draw(image);
      context.putImageData(image, 0, 0);
    }
  };
  requestAnimationFrame(tick);
}

async function start(bytes) {
  const game = await engine;
  game.load(bytes);
  audio = await createAudio(game.module, bytes).catch(() => null);
  $('loader').hidden = true;
  $('game').hidden = false;
  $('touch').hidden = !matchMedia('(pointer: coarse)').matches;
  $('screen').focus();
  run(game);
}

async function pick(file) {
  if (!file) return;
  $('status').textContent = 'Reading the ROM…';
  try {
    const bytes = new Uint8Array(await file.arrayBuffer());
    await start(bytes);
    remember(bytes);
  } catch (error) {
    $('status').textContent = error.message;
  }
}

function setPaused(value) {
  paused = value;
  audio?.pause(paused);
  $('pause').textContent = paused ? 'Resume' : 'Pause';
}

$('rom').addEventListener('change', (e) => pick(e.target.files[0]));
addEventListener('dragover', (e) => { e.preventDefault(); document.body.classList.add('dragging'); });
addEventListener('dragleave', () => document.body.classList.remove('dragging'));
addEventListener('drop', (e) => {
  e.preventDefault();
  document.body.classList.remove('dragging');
  if (!$('loader').hidden) pick(e.dataTransfer.files[0]);
});
$('pause').addEventListener('click', () => { setPaused(!paused); $('screen').focus(); });
$('mute').addEventListener('click', () => {
  muted = !muted;
  audio?.mute(muted);
  $('mute').textContent = muted ? 'Unmute' : 'Mute';
  $('screen').focus();
});
addEventListener('keydown', (e) => { if (e.code === 'KeyP' && !e.repeat) setPaused(!paused); });
document.addEventListener('visibilitychange', () => { if (document.hidden) setPaused(true); });
$('forget').addEventListener('click', async () => { await forget(); location.reload(); });

const saved = await recall();
if (saved) {
  start(saved).catch((error) => { forget(); $('status').textContent = error.message; });
}
