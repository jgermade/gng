// Where short texts are kept: `localStorage`, or files in the folder of the game when another
// program shows the page. Both are read and written at once: the files are read before anything
// else, and written behind.

import { host } from './host.js';

/** The other files of the folder are not ours. */
const PREFIX = 'gng-';

async function openFolder(path) {
  let folder = await navigator.storage.getDirectory();
  for (const name of path.split('/')) folder = await folder.getDirectoryHandle(name, { create: true });
  const kept = new Map();
  for await (const [name, handle] of folder.entries()) {
    if (handle.kind === 'file' && name.startsWith(PREFIX)) kept.set(name, await (await handle.getFile()).text());
  }

  // One file at a time, with the last text that it was given.
  const waiting = new Set();
  let writing = null;
  async function write() {
    for (const name of waiting) {
      waiting.delete(name);
      try {
        if (kept.has(name)) {
          const stream = await (await folder.getFileHandle(name, { create: true })).createWritable();
          await stream.write(kept.get(name));
          await stream.close();
        } else await folder.removeEntry(name);
      } catch (error) {
        if (error.name !== 'NotFoundError') console.warn('gng: cannot keep', name, error);
      }
    }
    writing = null;
  }
  const change = (name) => {
    waiting.add(name);
    writing ??= write();
  };

  return {
    getItem: (name) => kept.get(name) ?? null,
    setItem(name, text) { if (kept.get(name) !== text) { kept.set(name, text); change(name); } },
    removeItem(name) { if (kept.delete(name)) change(name); },
    async written() { while (writing) await writing; },
  };
}

// Even to name `localStorage` is an error where it is forbidden, so it is not named before.
const local = {
  getItem: (name) => localStorage.getItem(name),
  setItem: (name, text) => localStorage.setItem(name, text),
  removeItem: (name) => localStorage.removeItem(name),
  written: async () => {},
};

export const storage = host ? await openFolder(host.folder).catch(() => local) : local;
