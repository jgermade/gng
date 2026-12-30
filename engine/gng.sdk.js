// The game as an engine for other programs, with the contract of @wasm-gaming/engine-specs:
//
//   const play = await new GngSDK()
//     .assets({ rom: () => readZip() })
//     .storage({ namespace: 'ghoulsnghosts' })   // -> OPFS gng/ghoulsnghosts/
//     .mount(document.querySelector('#stage'))
//     .start();
//   play.pause(); play.resume(); await play.destroy();
//
// It is the same page as in the web, menu included, in a frame of its own: neither its styles and
// keys reach the program around, nor the other way.

import { EnginePlayBase, EngineSDKBase } from './engine-specs.js';

const ID = 'gng';

const SPEC = {
  config: {
    language: { enum: ['en', 'es'], description: 'Of the menu. Without it, the one of the browser', live: false },
  },
  options: {},
  assets: { rom: { allowedTypes: ['.zip'], description: 'The ZIP file of the ghouls ROM set', live: false } },
  storage: { namespace: { default: 'default', description: 'Folder of the saved games, inside of gng/', live: false } },
};

async function readRom(asset) {
  const value = typeof asset === 'function' ? await asset() : asset;
  if (value instanceof Uint8Array) return value;
  if (value instanceof ArrayBuffer) return new Uint8Array(value);
  throw new TypeError('gng: the ROM set is missing: assets({ rom }) takes its bytes, or a function that returns them');
}

/** The page, to be put in a frame without going to any address: so it also works without network. */
async function readPage() {
  const address = new URL('index.html', import.meta.url);
  const response = await fetch(address);
  if (!response.ok) throw new Error(`gng: cannot load the engine (${response.status})`);
  // The addresses of the page are from its folder, and there is no file to ask for.
  const head = `<head><base href="${new URL('.', address).href}"><style>#loader { display: none }</style>`;
  return (await response.text()).replace('<head>', () => head);
}

export class GngPlay extends EnginePlayBase {
  #target = null;
  #frame = null;
  /** What the page lets do, once it is ready. */
  #page = null;

  constructor(init, events) { super(SPEC, init, events); }

  async mounted(target) {
    // A frame that is moved begins again, so the game is brought back from its folder.
    const wasOpen = this.#frame !== null;
    if (wasOpen) await this.close();
    this.#target = target;
    if (wasOpen) await this.open();
  }

  async open() {
    if (!this.#target) throw new Error('gng: mount() it before start()');
    await this.close();
    const [{ rom }, { namespace }, { language }] = [await this.assets(), await this.storage(), await this.config()];
    if (!/^[\w+-][\w.+-]*$/.test(namespace.value)) throw new Error(`gng: "${namespace.value}" is not a name for a folder`);
    // An error in the ROM is known before anything is shown.
    const [bytes, page] = await Promise.all([readRom(rom.value), readPage()]);

    const frame = document.createElement('iframe');
    frame.title = "Ghouls'n Ghosts";
    frame.allow = 'autoplay; fullscreen; gamepad';
    frame.style.cssText = 'position: absolute; inset: 0; width: 100%; height: 100%; border: 0;';
    this.#frame = frame;
    try {
      this.#page = await new Promise((ready, failed) => {
        frame.gngHost = {
          folder: `${ID}/${namespace.value}`,
          language: language.value,
          rom: () => bytes,
          ready,
          failed,
          leave: () => this.emit('leave'),
        };
        frame.srcdoc = page;
        this.#target.append(frame);
        // Before there is anything in it: later it would take the place of what the menu has chosen.
        frame.focus();
      });
    } catch (error) {
      await this.close();
      throw error;
    }
  }

  /** Opens the menu of the game, which stops it. */
  pause() {
    if (!this.#page || this.#page.isPaused()) return;
    this.#page.pause();
    this.emit('pause', { owner: 'host' });
  }

  resume() {
    if (!this.#page?.isPaused()) return;
    this.#page.resume();
    this.emit('resume', { owner: 'host' });
  }

  async close() {
    const [frame, page] = [this.#frame, this.#page];
    this.#frame = null;
    this.#page = null;
    await page?.end();
    frame?.remove();
  }
}

/** It also emits `leave`, when the player chooses it in the menu. */
export class GngSDK extends EngineSDKBase {
  static id = ID;
  static version = '0.0.0-dev';
  static displayName = "Ghouls'n Ghosts";

  createPlay(init, events) { return new GngPlay(init, events); }
}

export default GngSDK;
