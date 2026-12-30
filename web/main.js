import { loadEngine } from './engine.js';
import { createAudio } from './audio.js';
import { followOrientation } from './fullscreen.js';
import { host } from './host.js';
import { t, translateError, translatePage } from './i18n.js';
import { createInput } from './input.js';
import { createMenu } from './menu.js';
import { createPicture } from './picture.js';
import { keepRanking, keptRanking, settings } from './settings.js';
import { AUTO, leaveSlot, load, look, remove, save } from './saves.js';
import { storage } from './storage.js';
import { createTouchEditor } from './touch-editor.js';
import { forget, recall, remember } from './store.js';

const FRAME_MS = 1000 / 60;
/** Milliseconds between the times that the game is kept while it is played. */
const SAVE_EACH = 5000;
const $ = (id) => document.getElementById(id);

translatePage();
const engine = loadEngine('gng.wasm');
// Before the input, to take the fingers while the controls are moved.
const touch = createTouchEditor();
const input = createInput($('touch'));
const picture = createPicture($('screen'));
/** The engine, once it has a ROM. */
let game = null;
let paused = false;
/** The best scores as they were kept, to know when they change. */
let ranking = '';
// Stays null where audio is not available: the game works without it.
let audio = null;

const menu = createMenu({
  touch,
  started: () => game !== null,
  waitsForStart: () => game.waitsForStart(),
  pause(on) {
    paused = on;
    if (on) saveAlone();
    input.release();
    audio?.pause(on);
  },
  restart() {
    game.restart();
    audio?.silence();
  },
  saves: {
    look,
    remove,
    playing: () => game.save() !== null,
    save(slot) {
      const done = save(game, slot, picture.small());
      // It comes from this slot now.
      if (done) saveAlone();
      return done;
    },
    load: (slot) => goOn(load(game, slot)),
  },
  applyPicture: picture.apply,
  setVolume(percent) { audio?.setVolume(percent); },
  chooseRom() { $('rom').click(); },
  async forgetRom() { await forget(); location.reload(); },
  // The game was saved when the menu was opened.
  leave: host && (() => storage.written().then(host.leave)),
});

followOrientation(() => game !== null);

/** Keeps the game that is played. The last one stays until there is another. */
function saveAlone() { save(game, AUTO); }

/** After a saved game is loaded, with its sounds. Returns whether there was one. */
function goOn(sounds) {
  if (!sounds) return false;
  audio?.silence();
  audio?.play(sounds);
  // It was saved with the width of its window.
  picture.apply();
  saveAlone();
  return true;
}

// The last chance before the page is closed, also in phones.
addEventListener('pagehide', () => { if (game) saveAlone(); });

function run() {
  let last = performance.now();
  let pending = 0;
  let saved = last;
  const tick = (now) => {
    requestAnimationFrame(tick);
    menu.watch(now);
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
      $('start').hidden = !game.waitsForStart();
      picture.draw();
      if (game.nobodyPlays()) leaveSlot();
      if (now - saved >= SAVE_EACH) {
        saved = now;
        saveAlone();
      }
      const best = game.ranking();
      if (String(best) !== ranking) {
        ranking = String(best);
        keepRanking(best);
      }
    }
  };
  requestAnimationFrame(tick);
}

async function start(bytes) {
  const loaded = await engine;
  loaded.load(bytes);
  const kept = keptRanking();
  if (kept) loaded.setRanking(kept);
  ranking = String(loaded.ranking());
  picture.show(loaded);
  if (game) {
    // Every set that is accepted has the same sound.
    audio?.silence();
    menu.close();
    menu.offer();
    return;
  }
  audio = await createAudio(loaded.module, bytes).catch(() => null);
  audio?.setVolume(settings.volume);
  game = loaded;
  $('loader').hidden = true;
  $('game').hidden = false;
  $('touch').hidden = !matchMedia('(pointer: coarse)').matches;
  touch.apply();
  $('screen').focus();
  run();
  menu.offer();
}

async function pick(file) {
  if (!file) return;
  const say = game ? menu.say : (text) => { $('status').textContent = text; };
  say(t('Reading the ROM…'));
  try {
    const bytes = new Uint8Array(await file.arrayBuffer());
    await start(bytes);
    remember(bytes);
  } catch (error) {
    say(translateError(error.message));
  }
}

$('rom').addEventListener('change', (e) => { pick(e.target.files[0]); e.target.value = ''; });
addEventListener('dragover', (e) => { e.preventDefault(); document.body.classList.add('dragging'); });
addEventListener('dragleave', () => document.body.classList.remove('dragging'));
addEventListener('drop', (e) => {
  e.preventDefault();
  document.body.classList.remove('dragging');
  if (!game) pick(e.dataTransfer.files[0]);
});

if (host) {
  try {
    await start(await host.rom());
    host.ready({
      pause: menu.open,
      resume: menu.close,
      isPaused: () => paused,
      /** Keeps the game before the page is taken away. */
      async end() { saveAlone(); await storage.written(); },
    });
  } catch (error) { host.failed(new Error(translateError(error.message))); }
}

const saved = host ? null : await recall();
if (saved) {
  start(saved).catch((error) => { forget(); $('status').textContent = translateError(error.message); });
}
