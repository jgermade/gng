// Remembers the ROM on this device, so that it is only asked for once.
// Everything here is optional: private windows may refuse storage.

const open = () => new Promise((resolve, reject) => {
  const request = indexedDB.open('gng', 1);
  request.onupgradeneeded = () => request.result.createObjectStore('files');
  request.onsuccess = () => resolve(request.result);
  request.onerror = () => reject(request.error);
});

async function run(mode, action) {
  try {
    const db = await open();
    return await new Promise((resolve, reject) => {
      const request = action(db.transaction('files', mode).objectStore('files'));
      request.onsuccess = () => resolve(request.result);
      request.onerror = () => reject(request.error);
    });
  } catch {
    return undefined;
  }
}

export const recall = () => run('readonly', (s) => s.get('rom'));
export const remember = (bytes) => run('readwrite', (s) => s.put(bytes, 'rom'));
export const forget = () => run('readwrite', (s) => s.delete('rom'));
