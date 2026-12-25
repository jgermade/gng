// Remembers the ROM on this device, so that it is only asked for once: a file in the private
// folder that the browser gives to the site (OPFS). Browsers that cannot write there from a page,
// and pages without https, use IndexedDB, as the first versions did.
// Everything here is optional: private windows may refuse storage.

// The folder of the site is shared with everything else in the same address.
const FOLDER = 'gng';
const FILE = 'rom.zip';

const folder = async (options) => (await navigator.storage.getDirectory()).getDirectoryHandle(FOLDER, options);

const files = {
  async read() {
    const file = await (await (await folder()).getFileHandle(FILE)).getFile();
    return file.size ? new Uint8Array(await file.arrayBuffer()) : undefined;
  },
  async write(bytes) {
    const handle = await (await folder({ create: true })).getFileHandle(FILE, { create: true });
    // What there was stays until it closes.
    const stream = await handle.createWritable();
    await stream.write(bytes);
    await stream.close();
  },
  async remove() { await (await navigator.storage.getDirectory()).removeEntry(FOLDER, { recursive: true }); },
};

const open = () => new Promise((resolve, reject) => {
  const request = indexedDB.open('gng', 1);
  request.onupgradeneeded = () => request.result.createObjectStore('files');
  request.onsuccess = () => resolve(request.result);
  request.onerror = () => reject(request.error);
});

async function run(mode, action) {
  const db = await open();
  try {
    return await new Promise((resolve, reject) => {
      const request = action(db.transaction('files', mode).objectStore('files'));
      request.onsuccess = () => resolve(request.result);
      request.onerror = () => reject(request.error);
    });
  } finally {
    db.close();
  }
}

const database = {
  read: () => run('readonly', (s) => s.get('rom')),
  write: (bytes) => run('readwrite', (s) => s.put(bytes, 'rom')),
  remove: () => run('readwrite', (s) => s.delete('rom')),
};

const nothing = () => undefined;

export async function remember(bytes) {
  try {
    await files.write(bytes);
    await database.remove().catch(nothing);
  } catch {
    // An older file must not win over this one.
    await files.remove().catch(nothing);
    await database.write(bytes).catch(nothing);
  }
  // Asks the browser not to delete it when it needs space.
  await navigator.storage?.persist?.().catch(nothing);
}

export async function recall() {
  const file = await files.read().catch(nothing);
  if (file) return file;
  const old = await database.read().catch(nothing);
  if (old) await remember(old);
  return old;
}

export async function forget() {
  await Promise.all([files.remove().catch(nothing), database.remove().catch(nothing)]);
}
