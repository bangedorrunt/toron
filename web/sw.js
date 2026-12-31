// Opens the app while toron is away, with the files that `had.js` kept; wakes on a ring, asks toron what it is about,
// and shows it.
addEventListener('install', () => skipWaiting())

// Only one build is ever in `toron`, so its files can be served from there whenever the net is gone.
const kept = r => caches.match(r, { cacheName: 'toron' })
async function home(ev) {
  const live = await fetch(ev.request, { signal: AbortSignal.timeout(4000) }).catch(() => null)
  if (live && live.status < 500) return live
  return await kept('/') ?? live ?? Response.error()
}
addEventListener('fetch', ev => {
  const { request } = ev, at = new URL(request.url)
  if (request.method !== 'GET' || at.origin !== location.origin || at.search) return
  if (request.mode === 'navigate') { if (at.pathname === '/') ev.respondWith(home(ev)) }
  else if (/^\/\w+\.\w+$/.test(at.pathname)) ev.respondWith(kept(request).then(had => had ?? fetch(request)))
})

addEventListener('push', ev => ev.waitUntil((async () => {
  const res = await fetch('need').catch(() => null), text = res?.ok ? await res.text() || 'That is settled by now.' : 'Something needs you.'
  await registration.showNotification('toron', { body: text, tag: 'needs', icon: 'icon.png' })
})()))
addEventListener('notificationclick', ev => {
  ev.notification.close()
  ev.waitUntil(clients.matchAll({ type: 'window' }).then(all => all[0]?.focus() ?? clients.openWindow('/')))
})
