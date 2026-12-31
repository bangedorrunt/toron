// What stood on the page when toron was last there, and the files it is made of: with these it opens while toron is
// away, and at once when it is there. Both stay in this browser, and go when this device is put out.
const FILES = ['/', 'app.css', 'app.js', 'touch.js', 'read.js', 'write.js', 'said.js', 'paint.js', 'like.js', 'had.js', 'icons.js', 'app.wasm', 'app.webmanifest', 'icon.svg', 'icon.png']

const base = () => new Promise((go, no) => {
  const r = indexedDB.open('toron', 1)
  r.onupgradeneeded = () => r.result.createObjectStore('had')
  r.onsuccess = () => go(r.result)
  r.onerror = () => no(r.error)
})
const on = async (how, use) => {
  const db = await base()
  try { return await new Promise((go, no) => { const r = use(db.transaction('had', how).objectStore('had')); r.onsuccess = () => go(r.result); r.onerror = () => no(r.error) }) } finally { db.close() }
}

export const had = {
  get: () => on('readonly', s => s.get('page')).catch(() => null),
  put: page => on('readwrite', s => s.put(page, 'page')).catch(() => {}),
  drop: () => on('readwrite', s => s.delete('page')).catch(() => {}),
}

// Keeps the files of the toron that is there now, all of one build or none.
export async function keeps(build) {
  if (!navigator.serviceWorker) return
  await navigator.serviceWorker.register('sw.js')
  if (!build || !globalThis.caches) return
  const kept = await caches.open('toron'), mark = await kept.match('build')
  if (mark && await mark.text() === build) return
  await kept.addAll(FILES.map(name => new Request(name, { cache: 'no-cache' })))
  const now = await (await fetch('/')).text()
  if (now.includes(`data-build="${build}"`)) await kept.put('build', new Response(build)); else await caches.delete('toron')
}
