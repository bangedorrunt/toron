// Opens the app while toron is away, with the files that `had.js` kept; wakes on a ring, asks toron what it is about,
// and shows it.
addEventListener('install', () => skipWaiting())

// Pages that were opened with what was kept get all their files from there, so that no two builds meet.
const apart = new Set()
const kept = r => caches.match(r, { cacheName: 'toron' })
async function home(ev) {
  const live = await fetch(ev.request, { signal: AbortSignal.timeout(4000) }).catch(() => null)
  if (live && live.status < 500) return live
  const had = await kept('/')
  if (had) apart.add(ev.resultingClientId)
  return had ?? live ?? Response.error()
}
addEventListener('fetch', ev => {
  const { request } = ev, at = new URL(request.url)
  if (request.method !== 'GET' || at.origin !== location.origin || at.search) return
  if (request.mode === 'navigate') { if (at.pathname === '/') ev.respondWith(home(ev)) }
  else if (apart.has(ev.clientId) && /^\/\w+\.\w+$/.test(at.pathname)) ev.respondWith(kept(request).then(had => had ?? fetch(request)))
})

addEventListener('push', ev => ev.waitUntil((async () => {
  const res = await fetch('need').catch(() => null), text = res?.ok ? await res.text() || 'That is settled by now.' : 'Something needs you.'
  await registration.showNotification('toron', { body: text, tag: 'needs', icon: 'icon.png' })
})()))
addEventListener('notificationclick', ev => {
  ev.notification.close()
  ev.waitUntil(clients.matchAll({ type: 'window' }).then(all => all[0]?.focus() ?? clients.openWindow('/')))
})
