// Wakes on a ring, asks toron what it is about, and shows it. It keeps nothing.
addEventListener('push', ev => ev.waitUntil((async () => {
  const res = await fetch('need').catch(() => null), text = res?.ok ? await res.text() || 'That is settled by now.' : 'Something needs you.'
  await registration.showNotification('toron', { body: text, tag: 'needs', icon: 'icon.png' })
})()))
addEventListener('notificationclick', ev => {
  ev.notification.close()
  ev.waitUntil(clients.matchAll({ type: 'window' }).then(all => all[0]?.focus() ?? clients.openWindow('/')))
})
