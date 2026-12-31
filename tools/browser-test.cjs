// Smoke test of dist/ in a real browser. Usage: GNG_ROM=set.zip node tools/browser-test.cjs [screenshot-prefix]
// Needs Playwright; without GNG_ROM only the start page and its error handling are tested.
const { chromium } = require('playwright');
const http = require('node:http');
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert');

const root = path.join(__dirname, '..', 'dist');
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm' };
const shots = process.argv[2];

const server = http.createServer((req, res) => {
  const name = req.url === '/' ? 'index.html' : path.basename(req.url);
  const file = path.join(root, name);
  if (!fs.existsSync(file)) return res.writeHead(404).end();
  res.writeHead(200, { 'content-type': types[path.extname(name)] ?? 'application/octet-stream' });
  res.end(fs.readFileSync(file));
});

/** Every text is in the dictionary, with its values, and there is nothing else in it. */
async function testLanguages(browser, url) {
  const page = await browser.newPage({ locale: 'es-ES' });
  await page.goto(url);
  const [ofPage, spanish] = await page.evaluate(async () => {
    const { SPANISH, eachText } = await import('./i18n.js');
    const html = await (await fetch('index.html')).text();
    const found = [];
    eachText(new DOMParser().parseFromString(html, 'text/html'), (text) => { found.push(text); return text; });
    return [found, SPANISH];
  });
  const used = new Set(ofPage);
  for (const name of fs.readdirSync(root).filter((file) => file.endsWith('.js'))) {
    const code = fs.readFileSync(path.join(root, name), 'utf8');
    for (const [, text] of code.matchAll(/\bt\('([^']+)'/g)) used.add(text);
  }
  // Those of the engine.
  const errors = /file is not a readable|^file \{name\}/;
  // The same in both.
  const names = ['4:3'];
  assert.deepStrictEqual([...used].filter((text) => !(text in spanish) && !names.includes(text)), [], 'texts without translation');
  assert.deepStrictEqual(Object.keys(spanish).filter((text) => !used.has(text) && !errors.test(text)), [], 'translations of nothing');
  const values = (text) => (text.match(/\{\w+\}/g) ?? []).sort().join();
  for (const [text, other] of Object.entries(spanish)) assert.strictEqual(values(other), values(text), text);

  assert.strictEqual(await page.getAttribute('html', 'lang'), 'es', 'the browser sets the language');
  assert.strictEqual(await page.textContent('label.button'), 'Elegir archivo de la ROM');
  await page.setInputFiles('#rom', { name: 'bad.zip', mimeType: 'application/zip', buffer: Buffer.from('nope') });
  await page.waitForFunction(() => document.getElementById('status').textContent.startsWith('el archivo no es un ZIP'));
  if (shots) await page.screenshot({ path: `${shots}start-es.png` });
  await page.close();
}

/** A button pressed again must be seen up in between, whatever else holds it. */
async function testPresses(page) {
  const seen = await page.evaluate(async () => {
    const { createInput } = await import('./input.js');
    const input = createInput(document.getElementById('touch'));
    const key = (type, code) => document.body.dispatchEvent(new KeyboardEvent(type, { code, bubbles: true }));
    const FIRE = 16;
    const read = (times) => Array.from({ length: times }, () => (input.read() & FIRE ? 1 : 0)).join('');
    const seen = [];
    key('keydown', 'KeyX');
    seen.push(read(3));
    // Between two frames.
    key('keyup', 'KeyX');
    key('keydown', 'KeyX');
    seen.push(read(3));
    // A key whose end never came, and the other one.
    key('keydown', 'ControlLeft');
    key('keyup', 'ControlLeft');
    seen.push(read(3));
    key('keyup', 'KeyX');
    seen.push(read(2));
    // Walking does not stop for a frame.
    key('keydown', 'ArrowLeft');
    input.read();
    key('keyup', 'ArrowLeft');
    key('keydown', 'ArrowLeft');
    seen.push(String(input.read()));
    key('keyup', 'ArrowLeft');
    return seen;
  });
  assert.deepStrictEqual(seen, ['111', '011', '011', '00', '2']);
}

/** A phone: two thumbs at once, and the full screen only while it is held sideways. */
async function testPhone(browser, url, errors) {
  const context = await browser.newContext({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true });
  const page = await context.newPage();
  page.on('pageerror', (e) => errors.push(e.message));
  await page.goto(url);
  await page.setInputFiles('#rom', process.env.GNG_ROM);
  await page.waitForSelector('#touch:not([hidden])');
  const isFull = () => page.evaluate(() => document.fullscreenElement !== null);
  /** Waits for what is held, because movements only arrive once per frame. */
  const holds = async (expected, what) => {
    const read = () => page.$$eval('#touch .held', (all) => all.map((b) => b.dataset.button).sort().join(' '));
    for (let i = 0; i < 20 && await read() !== expected; i++) await page.waitForTimeout(25);
    assert.strictEqual(await read(), expected, what);
  };
  const center = async (selector) => {
    const box = await page.locator(selector).boundingBox();
    return { x: box.x + box.width / 2, y: box.y + box.height / 2, width: box.width };
  };
  const fingers = await context.newCDPSession(page);
  // The screenshots of Playwright would undo the turns.
  const shot = async (name) => {
    if (!shots) return;
    const { data } = await fingers.send('Page.captureScreenshot');
    fs.writeFileSync(`${shots}${name}.png`, Buffer.from(data, 'base64'));
  };
  const touch = (type, ...points) => fingers.send('Input.dispatchTouchEvent', {
    type, touchPoints: points.map(({ x, y }, id) => ({ x, y, id })),
  });

  // Resizing the window is refused in full screen, and a phone does not do that anyway.
  const turn = async (sideways) => {
    const [width, height] = sideways ? [844, 390] : [390, 844];
    await fingers.send('Emulation.setDeviceMetricsOverride', {
      width, height, deviceScaleFactor: 1, mobile: true,
      screenOrientation: sideways ? { type: 'landscapePrimary', angle: 90 } : { type: 'portraitPrimary', angle: 0 },
    });
    await page.waitForFunction((on) => matchMedia('(orientation: landscape)').matches === on, sideways);
  };

  await page.tap('#start');
  await page.waitForTimeout(300);
  assert(!await isFull(), 'upright it is a page as any other');
  await shot('phone-upright');
  // The controls are low, and a thumb that misses a button still works the nearest one.
  const low = await center('.pad');
  assert(low.y > 844 * 0.7, `the pad is where the thumb is (${low.y})`);
  const [fire, far] = [await center('[data-button="fire"]'), await center('[data-button="jump"]')];
  await touch('touchStart', { x: fire.x, y: fire.y + 60 });
  await holds('fire', 'under the button');
  await touch('touchMove', { x: far.x, y: far.y - 60 });
  await holds('jump', 'the thumb slides to the other one');
  await touch('touchEnd');
  await touch('touchStart', { x: low.x - 70, y: low.y - 95 });
  await holds('left up', 'out of the pad, at its side');
  await touch('touchEnd');
  await holds('');

  await turn(true);
  await page.waitForTimeout(200);
  await page.tap('[data-button="fire"]');
  await page.waitForFunction(() => document.fullscreenElement !== null, null, { timeout: 3000 });
  await page.waitForTimeout(300);
  await shot('phone-sideways');
  await page.waitForSelector('#start', { state: 'hidden' });

  const pad = await center('.pad');
  const jump = await center('[data-button="jump"]');
  const at = (x, y) => ({ x: pad.x + x * pad.width, y: pad.y + y * pad.width });
  await touch('touchStart', at(0.35, 0));
  await holds('right');
  await touch('touchMove', at(0.3, 0.3));
  await holds('down right', 'a diagonal is two directions');
  await touch('touchMove', at(0.8, 0.1));
  await holds('right', 'the thumb may go out of the pad');
  await touch('touchStart', at(0.8, 0.1), jump);
  await holds('jump right', 'with the other thumb he jumps');
  await touch('touchMove', at(0.02, 0), jump);
  await holds('jump', 'the center is no direction');
  await touch('touchEnd');
  await holds('');

  // The player moves a button and makes it larger. It stays so, and still works.
  const edit = async () => {
    await page.tap('#open-menu');
    await page.tap('[data-page="controls-page"]');
    await page.tap('#edit-touch');
  };
  await edit();
  await touch('touchStart', jump);
  // Released while it moves: the next tap must not be lost as the end of a fling.
  for (let i = 1; i <= 10; i++) {
    await touch('touchMove', { x: jump.x + (600 - jump.x) * i / 10, y: jump.y + (120 - jump.y) * i / 10 });
    await page.waitForTimeout(16);
  }
  await touch('touchEnd');
  await holds('', 'the controls do not play while they are moved');
  await page.fill('#touch-size', '150');
  await shot('phone-editor');
  await page.tap('#touch-done');
  assert(await page.isVisible('#menu'), 'it goes back to the menu');
  await page.tap('#hints button');
  await page.tap('#hints button');
  const moved = await center('[data-button="jump"]');
  assert(Math.abs(moved.x - 600) < 3 && Math.abs(moved.y - 120) < 3, `it is where it was left (${moved.x}, ${moved.y})`);
  assert(Math.abs(moved.width / jump.width - 1.5) < 0.05, 'and larger');
  await touch('touchStart', moved);
  await holds('jump');
  await touch('touchEnd');

  assert.strictEqual(await page.evaluate(() => document.getElementById('screen').width), 622, 'the stage fills the phone');

  // Upright again: the full screen ends, and that is not a reason to stop the game.
  await turn(false);
  await page.waitForFunction(() => document.fullscreenElement === null, null, { timeout: 3000 });
  await page.waitForTimeout(200);
  assert(!await page.isVisible('#menu'), 'the game goes on');

  // This way of holding it has its own arrangement, and the other one keeps its own.
  assert.strictEqual(await page.locator('.placed').count(), 0);
  await edit();
  await shot('phone-editor-upright');
  await page.tap('#touch-done');
  await page.tap('#hints button');
  await page.tap('#hints button');

  // Who leaves it on purpose is not taken there again until the next turn.
  await turn(true);
  await page.waitForTimeout(200);
  await page.tap('.pad [data-button="up"]');
  await page.waitForFunction(() => document.fullscreenElement !== null, null, { timeout: 3000 });
  assert.strictEqual(await page.locator('.placed').count(), 3);
  await edit();
  await page.tap('#touch-usual');
  await page.tap('#touch-done');
  assert.strictEqual(await page.locator('.placed').count(), 0, 'and they can go back to their places');
  await page.tap('#hints button');
  await page.tap('#hints button');
  await page.evaluate(() => document.exitFullscreen());
  await page.waitForSelector('#menu:not([hidden])');
  await page.tap('#resume');
  await page.tap('.pad [data-button="up"]');
  await page.waitForTimeout(300);
  assert(!await isFull(), 'the player decides');
  await context.close();
}

(async () => {
  await new Promise((r) => server.listen(0, r));
  const url = `http://localhost:${server.address().port}/`;
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1200, height: 700 } });
  // Listens to whatever the page sends to the speakers.
  await page.addInitScript(() => {
    const connect = AudioNode.prototype.connect;
    AudioNode.prototype.connect = function (target, ...rest) {
      if (target instanceof AudioDestinationNode) {
        window.meter = new AnalyserNode(this.context, { fftSize: 32768 });
        connect.call(this, window.meter);
      }
      return connect.call(this, target, ...rest);
    };
  });
  const loudness = () => page.evaluate(() => {
    const samples = new Float32Array(window.meter.fftSize);
    window.meter.getFloatTimeDomainData(samples);
    return Math.max(...samples.map(Math.abs));
  });
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  const shot = (name) => shots && page.screenshot({ path: `${shots}${name}.png` });
  // Colors and a cheap checksum of the canvas.
  const screen = () => page.evaluate(() => {
    const c = document.getElementById('screen');
    const d = new Uint32Array(c.getContext('2d').getImageData(0, 0, c.width, c.height).data.buffer);
    let sum = 0;
    for (const p of d) sum = (Math.imul(sum, 31) + p) | 0;
    return { colors: new Set(d).size, sum };
  });

  await page.goto(url);
  await testLanguages(browser, url);
  await testPresses(page);
  await page.setInputFiles('#rom', { name: 'bad.zip', mimeType: 'application/zip', buffer: Buffer.from('nope') });
  await page.waitForFunction(() => document.getElementById('status').textContent.length > 0
    && !document.getElementById('status').textContent.startsWith('Reading'));
  assert(await page.isVisible('#loader'), 'a bad file keeps the start page');
  await shot('start');

  if (process.env.GNG_ROM) {
    await page.setInputFiles('#rom', process.env.GNG_ROM);
    await page.waitForSelector('#game:not([hidden])');
    // Nobody plays yet: the story begins with the hall of the castle. Any button brings the title.
    await page.waitForTimeout(1500);
    const story = await screen();
    assert(story.colors > 8, `the story is drawn (${story.colors} colors)`);
    await shot('story');
    await page.keyboard.press('Enter');
    await page.waitForTimeout(500);
    await shot('title');
    await page.keyboard.press('Enter');
    await page.waitForTimeout(1500);
    const scene = await screen();
    assert(scene.colors > 40, `the opening scene is drawn (${scene.colors} colors)`);
    await shot('intro');
    await page.keyboard.press('KeyX');
    await page.waitForTimeout(2700);
    const before = await screen();
    assert(before.colors > 40, `the level is drawn (${before.colors} colors)`);
    await page.keyboard.down('ArrowRight');
    await page.waitForTimeout(1200);
    await page.keyboard.press('KeyX');
    await page.waitForTimeout(150);
    await shot('play');
    await page.keyboard.up('ArrowRight');
    const peak = await loudness();
    assert(peak > 0.05 && peak < 1, `the music plays (peak ${peak})`);
    assert.notStrictEqual((await screen()).sum, before.sum, 'Arthur moves');

    // The pause menu, with the keyboard.
    const menuShown = () => page.isVisible('#menu');
    const focused = () => page.evaluate(() => document.activeElement.id);
    const press = async (...keys) => { for (const key of keys) await page.keyboard.press(key); };
    await press('Escape');
    assert(await menuShown(), 'Escape opens the menu');
    await page.waitForTimeout(300);
    const paused = await screen();
    await shot('menu');
    await page.waitForTimeout(300);
    assert.deepStrictEqual(await screen(), paused, 'the menu stops the game');
    await press('ArrowUp', 'ArrowDown', 'ArrowDown', 'ArrowDown', 'ArrowDown', 'Enter');
    assert.strictEqual(await focused(), 'shape', 'the page of the picture opens');
    const ratio = () => page.evaluate(() => {
      const box = document.getElementById('screen').getBoundingClientRect();
      return box.width / box.height;
    });
    // The picture fills the window until widescreen is off.
    const width = () => page.evaluate(() => document.getElementById('screen').width);
    const { width: across, height: down } = page.viewportSize();
    assert(Math.abs(await ratio() - across / down) < 0.01, `it fills the window (${await ratio()})`);
    assert(Math.abs(await width() - 384 * across / down / (4 / 3)) <= 2, `with more of the stage (${await width()})`);
    await press('ArrowDown', 'ArrowRight');
    assert.strictEqual(await width(), 384, 'widescreen is off');
    assert(Math.abs(await ratio() - 4 / 3) < 0.01);
    await press('ArrowUp', 'ArrowRight');
    assert(Math.abs(await ratio() - 384 / 224) < 0.01, 'the pixels are square');
    const hard = await screen();
    await press('ArrowDown', 'ArrowDown', 'ArrowRight');
    const soft = await screen();
    assert(soft.colors > 2 * hard.colors, 'soft edges have half tones');
    await shot('menu-soft');
    await press('ArrowRight');
    const bright = await screen();
    assert(bright.colors > 2 * hard.colors && bright.sum !== soft.sum, 'bright ones have others');
    await press('ArrowRight');
    assert.deepStrictEqual(await screen(), hard, 'and without them all is as it was');
    await press('ArrowUp', 'ArrowRight', 'ArrowUp');
    await press('KeyC');
    await page.waitForTimeout(300);
    await shot('menu-bar');
    await press('ArrowLeft', 'Escape', 'ArrowUp');
    assert.strictEqual(await focused(), 'volume');
    // It stops at the end instead of going around.
    for (let i = 0; i < 12; i++) await press('ArrowLeft');
    assert.strictEqual(await page.inputValue('#volume'), '0');
    await shot('menu-picture');
    await press('Escape');
    assert(await menuShown(), 'Escape goes back to the first page');
    await press('Escape');
    assert(!await menuShown(), 'and then to the game');
    await page.waitForTimeout(900);
    assert.strictEqual(await loudness(), 0, 'without volume there is no sound');
    assert.notStrictEqual((await screen()).sum, paused.sum, 'the game goes on');

    // Another key to jump. The one that it takes from another action is exchanged.
    await press('KeyP');
    assert(await menuShown(), 'P opens it too');
    await page.click('[data-page="mods-page"]');
    assert.strictEqual(await page.inputValue('#fixes'), '', 'the faults of the original are kept');
    await press('ArrowRight');
    assert.strictEqual(await page.inputValue('#fixes'), 'on');
    assert.strictEqual(await page.evaluate(() => JSON.parse(localStorage.getItem('gng-settings')).fixes), 'on');
    await shot('menu-mods');
    await press('Escape');
    await page.click('[data-page="controls-page"]');
    await page.click('[data-key="jump 0"]');
    await press('KeyX');
    assert.deepStrictEqual(
      await page.evaluate(() => ['jump 0', 'fire 0'].map((k) => document.querySelector(`[data-key="${k}"]`).textContent)),
      ['X', 'Z'],
    );
    await shot('menu-controls');
    await page.click('[data-key="up 0"]');
    await press('Escape');
    assert(await menuShown(), 'Escape only cancels the change');
    await page.reload();
    await page.waitForSelector('#game:not([hidden])', { timeout: 5000 });
    assert(await menuShown(), 'the last game is offered');
    assert.strictEqual(await page.textContent('#menu-title'), 'Load game');
    assert.strictEqual(await page.locator('#no-slot .continue:focus').count(), 1, 'it was not saved in any slot');
    assert.match(await page.textContent('#note'), /where you left it: stage 1/);
    await shot('menu-back');
    await press('Enter');
    assert(!await menuShown(), 'and goes on');
    const slots = () => page.evaluate(() => {
      const { auto, ...slots } = JSON.parse(localStorage.getItem('gng-saves'));
      return { auto: auto.when, slots: JSON.stringify(slots) };
    });
    const earlier = await slots();
    await page.waitForTimeout(300);
    await press('Escape');
    assert(await page.isVisible('#resume'));
    const later = await slots();
    assert(later.auto > earlier.auto, 'the last game is saved by itself');
    assert.strictEqual(later.slots, earlier.slots, 'and the slots never are');
    await page.click('[data-page="controls-page"]');
    assert.strictEqual(await page.textContent('[data-key="jump 0"]'), 'X', 'the keys are remembered');
    await page.click('#reset-keys');
    assert.strictEqual(await page.textContent('[data-key="jump 0"]'), 'Z');
    await press('Escape');

    // Saved games. A slot brings back the same picture, now and another day.
    await page.click('[data-page="saves-page"]');
    assert.strictEqual(await page.locator('.card.empty').count(), 5, 'five empty slots');
    await press('ArrowRight', 'Enter');
    assert.match(await page.textContent('#note'), /Saved in slot 2/);
    const second = page.locator('.card').nth(1);
    assert.match(await second.textContent(), /Stage 1.*♥/s);
    await page.waitForFunction(() => document.querySelector('.card img')?.naturalWidth === 320);
    const savedAt = await screen();
    await shot('menu-saves');
    await press('Escape', 'Escape');
    await page.keyboard.down('ArrowRight');
    await page.waitForTimeout(800);
    await page.keyboard.up('ArrowRight');
    await press('Escape');
    await page.click('#restart');
    await page.waitForTimeout(200);
    await page.reload();
    await page.waitForSelector('#game:not([hidden])', { timeout: 5000 });
    const place = page.locator('#slots > div', { has: page.locator('.continue') });
    assert.match(await place.textContent(), /Slot 2/, 'the game that was left goes on under its slot');
    assert.strictEqual(await page.evaluate(() => document.activeElement.textContent), 'Continue');
    await press('Escape');
    assert(!await menuShown(), 'nobody has to take it');
    await press('Escape');
    await page.click('[data-page="saves-page"]');
    assert.strictEqual(await page.locator('.card .do button').count(), 1, 'the title cannot take the place of a game');
    // Only the first frame can be compared, so the game is stopped there.
    await page.evaluate(() => {
      document.getElementById('saves-page').addEventListener('click', () => document.getElementById('open-menu').click(), { once: true });
    });
    await page.click('.card[data-slot="2"] .load');
    assert.deepStrictEqual(await screen(), savedAt, 'the slot brings the same picture');
    await press('Escape');
    await page.waitForTimeout(500);
    assert.notStrictEqual((await screen()).sum, savedAt.sum, 'and the game goes on');

    // What would be lost is asked first.
    await press('Escape');
    await page.click('[data-page="saves-page"]');
    const slot = () => page.evaluate(() => localStorage.getItem('gng-saves').match(/"2":\{[^}]*/)?.[0]);
    const old = await slot();
    await page.click('.card[data-slot="2"] .save');
    assert.match(await page.textContent('#menu-title'), /Save in slot 2/);
    await press('Escape');
    assert.strictEqual(await slot(), old, 'Escape keeps the old one');
    await press('Delete');
    assert.match(await page.textContent('#menu-title'), /Delete slot 2/);
    await shot('menu-ask');
    await press('ArrowDown', 'Enter');
    assert.strictEqual(await slot(), undefined, 'the slot is empty');
    assert.strictEqual(await page.locator('.card.empty').count(), 5);
    await press('Escape', 'Escape');

    // Another game does not come from the slot of the one before.
    await press('Escape');
    await page.click('[data-page="saves-page"]');
    await page.click('.card[data-slot="3"] .save');
    const comesFrom = () => page.evaluate(() => JSON.parse(localStorage.getItem('gng-saves')).auto.slot);
    assert.strictEqual(await comesFrom(), 3);
    await press('Escape');
    await page.click('#restart');
    await page.waitForTimeout(300);
    await press('Enter');
    await page.waitForTimeout(800);
    await press('Escape');
    assert.strictEqual(await comesFrom(), null);
    await page.reload();
    await page.waitForSelector('#game:not([hidden])', { timeout: 5000 });
    assert.strictEqual(await page.locator('#no-slot .continue:focus').count(), 1, 'it is under no slot');
    await press('ArrowUp');
    assert.strictEqual(await page.locator('.card[data-slot="3"] :focus').count(), 1);
    await press('ArrowDown');
    await shot('menu-no-slot');
    await press('Enter');
    assert(!await menuShown());

    // The set is a file of this browser. One that an older version kept elsewhere is moved there.
    const size = fs.statSync(process.env.GNG_ROM).size;
    const kept = () => page.evaluate(async () => {
      const read = async () => {
        const folder = await (await navigator.storage.getDirectory()).getDirectoryHandle('gng');
        return (await (await folder.getFileHandle('rom.zip')).getFile()).size;
      };
      const old = await new Promise((resolve) => {
        indexedDB.open('gng', 1).onsuccess = ({ target: { result: db } }) => {
          db.transaction('files').objectStore('files').count('rom').onsuccess = (e) => { db.close(); resolve(e.target.result); };
        };
      });
      return [await read().catch(() => 0), old];
    });
    assert.deepStrictEqual(await kept(), [size, 0], 'the set is kept as a file');
    await page.evaluate(async () => {
      const root = await navigator.storage.getDirectory();
      const file = await (await (await root.getDirectoryHandle('gng')).getFileHandle('rom.zip')).getFile();
      const bytes = new Uint8Array(await file.arrayBuffer());
      await new Promise((resolve) => {
        indexedDB.open('gng', 1).onsuccess = ({ target: { result: db } }) => {
          db.transaction('files', 'readwrite').objectStore('files').put(bytes, 'rom').onsuccess = () => { db.close(); resolve(); };
        };
      });
      await root.removeEntry('gng', { recursive: true });
    });
    await page.reload();
    await page.waitForSelector('#game:not([hidden])', { timeout: 5000 });
    assert.deepStrictEqual(await kept(), [size, 0], 'the old one is moved');

    // The best scores are kept as bytes, and what is not a ranking is ignored.
    const rom = fs.readFileSync(process.env.GNG_ROM).toString('base64');
    const [first, same, bad] = await page.evaluate(async (zip) => {
      const engine = await (await import('./engine.js')).loadEngine('gng.wasm');
      engine.load(Uint8Array.from(atob(zip), (c) => c.charCodeAt(0)));
      const first = engine.ranking();
      const best = [66, 66, 66, 160, 134, 1, 0, ...first.slice(0, 28)];
      engine.setRanking(best);
      const kept = String(engine.ranking()) === String(best);
      engine.setRanking([1, 2, 3]);
      return [first.length, kept, String(engine.ranking()) !== String(best)];
    }, rom);
    assert.deepStrictEqual([first, same, bad], [35, true, false], 'the ranking is kept');

    // Start again leaves the game for the title, which then does not change by itself.
    await page.waitForTimeout(200);
    await press('Enter');
    await page.waitForTimeout(800);
    await press('Escape', 'ArrowDown', 'Enter');
    assert(!await menuShown());
    await page.waitForTimeout(300);
    await press('Escape');
    await shot('menu-title');
    await page.click('[data-page="rom-page"]');
    await page.setInputFiles('#rom', { name: 'bad.zip', mimeType: 'application/zip', buffer: Buffer.from('nope') });
    await page.waitForFunction(() => !/^(|Reading.*)$/.test(document.getElementById('note').textContent));
    assert(await menuShown(), 'a bad file keeps the game');
    await page.setInputFiles('#rom', process.env.GNG_ROM);
    await page.waitForFunction(() => document.getElementById('menu-title').textContent === 'Load game');
    await press('Escape');
    assert(!await menuShown(), 'the title follows');
    await press('Escape');
    await page.click('[data-page="rom-page"]');
    await page.click('#forget-rom');
    await page.waitForSelector('#loader:not([hidden])');
    assert.deepStrictEqual(await kept(), [0, 0], 'nothing is left of the set');
    await testPhone(browser, url, errors);
  } else {
    console.log('GNG_ROM is not set: the game itself was not tested');
  }
  assert.deepStrictEqual(errors, []);
  await browser.close();
  server.close();
  console.log('browser test passed');
})().catch((e) => { console.error(e); process.exit(1); });
