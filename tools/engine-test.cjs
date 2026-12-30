// Test of dist-engine/ as a launcher uses it. Usage: GNG_ROM=set.zip node tools/engine-test.cjs [screenshot-prefix]
// Needs Playwright; without GNG_ROM only its errors are tested.
const { chromium } = require('playwright');
const http = require('node:http');
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert');

const root = path.join(__dirname, '..', 'dist-engine');
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm' };
const shots = process.argv[2];

// The page around has the headers of a launcher whose engines have threads, and styles that must
// not reach the game.
const HOST = `<!doctype html><title>Launcher</title>
<style>button { display: none !important } #app { position: fixed; inset: 0 }</style><div id="app"></div>`;
const server = http.createServer((req, res) => {
  const headers = { 'cross-origin-opener-policy': 'same-origin', 'cross-origin-embedder-policy': 'require-corp' };
  if (req.url === '/') return res.writeHead(200, { ...headers, 'content-type': 'text/html' }).end(HOST);
  const file = path.join(root, path.normalize(new URL(req.url, 'http://x').pathname));
  if (!file.startsWith(root) || !fs.existsSync(file)) return res.writeHead(404).end();
  res.writeHead(200, { ...headers, 'content-type': types[path.extname(file)] ?? 'application/octet-stream' });
  res.end(fs.readFileSync(file));
});

(async () => {
  await new Promise((resolve) => server.listen(0, resolve));
  const url = `http://localhost:${server.address().port}/`;
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1200, height: 700 } });
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  const shot = (name) => shots && page.screenshot({ path: `${shots}${name}.png` });

  /** Mounts the app as the launcher does. Returns the message of its error, if there is one. */
  const mount = (rom, locale) => page.evaluate(async ([zip, locale]) => {
    const { mount } = await import('/gng/app/app.js');
    window.calls = [];
    const note = (name) => () => { window.calls.push(name); };
    const host = {
      game: { slug: 'ghoulsnghosts', title: 'Game' },
      storage: { namespace: 'ghoulsnghosts' },
      assets: { rom: async () => Uint8Array.from(atob(zip), (c) => c.charCodeAt(0)) },
      locale,
      input: { suspend: note('suspend'), resume: note('resume') },
      exit: note('exit'),
    };
    try { window.handle = await mount(document.getElementById('app'), host); } catch (error) { return error.message; }
    return null;
  }, [rom, locale]);
  const calls = () => page.evaluate(() => window.calls);
  const keptFiles = () => page.evaluate(async () => {
    let folder = await navigator.storage.getDirectory();
    try { for (const name of ['gng', 'ghoulsnghosts']) folder = await folder.getDirectoryHandle(name); } catch { return []; }
    const names = [];
    for await (const name of folder.keys()) names.push(name);
    return names.sort();
  });

  await page.goto(url);
  assert.match(await mount(Buffer.from('nope').toString('base64')), /ZIP|zip/, 'a bad file is an error for the launcher');
  assert.deepStrictEqual(await calls(), ['suspend', 'resume']);
  assert.strictEqual(await page.locator('iframe').count(), 0, 'and nothing is left');
  const missing = await page.evaluate(async () => {
    const { GngSDK } = await import('/gng/gng.sdk.js');
    const failed = [];
    const sdk = new GngSDK().on('error', ({ detail }) => failed.push(detail.message)).mount(document.getElementById('app'));
    await sdk.start().catch((error) => failed.push(error.message));
    return failed;
  });
  assert.strictEqual(missing.length, 2);
  assert.match(missing[0], /ROM set is missing/);

  if (process.env.GNG_ROM) {
    const rom = fs.readFileSync(process.env.GNG_ROM).toString('base64');
    const game = page.frameLocator('iframe');
    const press = async (...keys) => { for (const key of keys) await page.keyboard.press(key, { delay: 30 }); };
    assert.strictEqual(await mount(rom), null);
    assert.deepStrictEqual(await calls(), ['suspend']);
    assert(await game.locator('#game').isVisible());
    assert(!await game.locator('#loader').isVisible(), 'the ROM is not asked for');

    // The keys reach the game without a click.
    await page.waitForTimeout(500);
    await press('Enter');
    await page.waitForTimeout(500);
    await press('Enter');
    await page.waitForTimeout(800);
    await press('KeyX');
    await page.waitForTimeout(2700);
    await shot('engine-play');
    await press('Escape');
    assert(await game.locator('#leave').isVisible(), 'there is a way out');
    assert(!await game.locator('[data-page="rom-page"]').isVisible(), 'the ROM is a matter of the launcher');
    await shot('engine-menu');
    await game.locator('[data-page="saves-page"]').click();
    await game.locator('.card[data-slot="2"] .save').click();
    await press('Escape');
    await game.locator('#leave').click();
    await page.waitForFunction(() => window.calls.includes('exit'));
    assert.deepStrictEqual(await keptFiles(), ['gng-picture-2', 'gng-saves'], 'the games are in the folder');
    assert.strictEqual(await page.evaluate(() => localStorage.length), 0, 'and nowhere else');
    await page.evaluate(() => window.handle.unmount());
    assert.strictEqual(await page.locator('iframe').count(), 0);

    // Back in it, also without network.
    await page.reload();
    const files = new Map();
    await page.route('**/gng/**', async (route) => {
      files.set(route.request().url(), route.request().isNavigationRequest());
      await route.continue();
    });
    assert.strictEqual(await mount(rom), null);
    assert(![...files.values()].includes(true), 'the frame does not go to any address: a launcher may have it all in a cache');
    assert.strictEqual(await game.locator('#menu-title').textContent(), 'Load game');
    assert.match(await game.locator('#slots > div', { has: page.locator('.continue') }).textContent(), /Slot 2/);
    assert.strictEqual(await game.locator('.continue:focus').count(), 1, 'the menu keeps what it has chosen');
    await shot('engine-back');
    await press('Enter');
    assert(!await game.locator('#menu').isVisible(), 'the game goes on');
    await page.evaluate(() => window.handle.unmount());

    // In the language of the launcher, whatever the browser says.
    assert.strictEqual(await mount(rom, 'es'), null);
    assert.strictEqual(await game.locator('#menu-title').textContent(), 'Cargar partida');
    assert.match(await game.locator('#note').textContent(), /^Sigue donde lo dejaste: fase 1, \d+ \S+, \d\d:\d\d\.$/);
    await press('Enter', 'Escape');
    for (const id of ['main', 'saves', 'picture', 'controls']) {
      if (id !== 'main') await game.locator(`[data-page="${id}-page"]`).click();
      for (const [size, width, height] of [['', 1200, 700], ['-small', 667, 375]]) {
        await page.setViewportSize({ width, height });
        const cut = await game.locator('#sheet button:visible, #sheet .value:visible').evaluateAll((all) =>
          all.filter((e) => e.scrollWidth > e.clientWidth + 1).map((e) => e.textContent));
        assert.deepStrictEqual(cut, [], `${id}: everything fits`);
        await shot(`engine-es-${id}${size}`);
      }
      if (id !== 'main') await press('Escape');
    }
    await page.evaluate(() => window.handle.unmount());

    // Without the app, as any other program could do it.
    const heard = await page.evaluate(async (zip) => {
      const { GngSDK } = await import('/gng/gng.sdk.js');
      const heard = [GngSDK.id];
      const sdk = new GngSDK({ storage: { namespace: 'other' } });
      for (const name of ['start', 'pause', 'resume', 'exit']) sdk.on(name, () => heard.push(name));
      const play = await sdk
        .assets({ rom: Uint8Array.from(atob(zip), (c) => c.charCodeAt(0)) })
        .mount(document.getElementById('app'))
        .start();
      play.pause();
      play.resume();
      await play.destroy();
      return heard;
    }, rom);
    assert.deepStrictEqual(heard, ['gng', 'start', 'pause', 'resume', 'exit']);
  } else {
    console.log('GNG_ROM is not set: the game itself was not tested');
  }
  assert.deepStrictEqual(errors, []);
  await browser.close();
  server.close();
  console.log('engine test passed');
})().catch((e) => { console.error(e); process.exit(1); });
