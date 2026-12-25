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

/** A phone: two thumbs at once, and the full screen only while it is held sideways. */
async function testPhone(browser, url, errors) {
  const context = await browser.newContext({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true });
  const page = await context.newPage();
  page.on('pageerror', (e) => errors.push(e.message));
  await page.goto(url);
  await page.setInputFiles('#rom', process.env.GNG_ROM);
  await page.waitForSelector('#touch:not([hidden])');
  const shot = (name) => shots && page.screenshot({ path: `${shots}${name}.png` });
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

  // Upright again: the full screen ends, and that is not a reason to stop the game.
  await turn(false);
  await page.waitForFunction(() => document.fullscreenElement === null, null, { timeout: 3000 });
  await page.waitForTimeout(200);
  assert(!await page.isVisible('#menu'), 'the game goes on');

  // Who leaves it on purpose is not taken there again until the next turn.
  await turn(true);
  await page.waitForTimeout(200);
  await page.tap('.pad [data-button="up"]');
  await page.waitForFunction(() => document.fullscreenElement !== null, null, { timeout: 3000 });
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
  const page = await browser.newPage({ viewport: { width: 1000, height: 800 } });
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
    await press('ArrowUp', 'ArrowDown', 'ArrowDown', 'ArrowDown', 'Enter');
    assert.strictEqual(await focused(), 'shape', 'the page of the picture opens');
    const ratio = () => page.evaluate(() => {
      const box = document.getElementById('screen').getBoundingClientRect();
      return box.width / box.height;
    });
    assert(Math.abs(await ratio() - 4 / 3) < 0.01);
    await press('ArrowRight');
    assert(Math.abs(await ratio() - 384 / 224) < 0.01, 'the pixels are square');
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
    await press('Escape');
    await page.click('[data-page="controls-page"]');
    assert.strictEqual(await page.textContent('[data-key="jump 0"]'), 'X', 'the keys are remembered');
    await page.click('#reset-keys');
    assert.strictEqual(await page.textContent('[data-key="jump 0"]'), 'Z');
    await press('Escape', 'Escape');

    // The best scores are kept as bytes, and what is not a ranking is ignored.
    const rom = fs.readFileSync(process.env.GNG_ROM).toString('base64');
    const [first, kept, bad] = await page.evaluate(async (zip) => {
      const engine = await (await import('./engine.js')).loadEngine('gng.wasm');
      engine.load(Uint8Array.from(atob(zip), (c) => c.charCodeAt(0)));
      const first = engine.ranking();
      const best = [66, 66, 66, 160, 134, 1, 0, ...first.slice(0, 28)];
      engine.setRanking(best);
      const kept = String(engine.ranking()) === String(best);
      engine.setRanking([1, 2, 3]);
      return [first.length, kept, String(engine.ranking()) !== String(best)];
    }, rom);
    assert.deepStrictEqual([first, kept, bad], [35, true, false], 'the ranking is kept');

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
    await page.waitForSelector('#menu', { state: 'hidden' });
    await press('Escape');
    await page.click('[data-page="rom-page"]');
    await page.click('#forget-rom');
    await page.waitForSelector('#loader:not([hidden])');
    await testPhone(browser, url, errors);
  } else {
    console.log('GNG_ROM is not set: the game itself was not tested');
  }
  assert.deepStrictEqual(errors, []);
  await browser.close();
  server.close();
  console.log('browser test passed');
})().catch((e) => { console.error(e); process.exit(1); });
