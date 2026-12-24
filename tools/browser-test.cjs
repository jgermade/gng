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
    await page.click('#mute');
    await page.waitForTimeout(900);
    assert.strictEqual(await loudness(), 0, 'mute silences it');
    await page.click('#mute');
    assert.notStrictEqual((await screen()).sum, before.sum, 'Arthur moves');

    await page.click('#pause');
    await page.waitForTimeout(100);
    const paused = await screen();
    await page.waitForTimeout(300);
    assert.deepStrictEqual(await screen(), paused, 'pause stops the game');

    await page.reload();
    await page.waitForSelector('#game:not([hidden])', { timeout: 5000 });
    await page.click('#forget');
    await page.waitForSelector('#loader:not([hidden])');
  } else {
    console.log('GNG_ROM is not set: the game itself was not tested');
  }
  assert.deepStrictEqual(errors, []);
  await browser.close();
  server.close();
  console.log('browser test passed');
})().catch((e) => { console.error(e); process.exit(1); });
