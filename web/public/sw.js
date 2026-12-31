// Solo avisos. No guarda páginas en caché, para no servir una versión vieja.
self.addEventListener('install', () => self.skipWaiting());
self.addEventListener('activate', (event) => event.waitUntil(self.clients.claim()));

self.addEventListener('push', (event) => {
  let data = {};
  try {
    data = event.data.json() ?? {};
  } catch {
    // Sin datos legibles igual se muestra un aviso.
  }
  event.waitUntil(self.registration.showNotification(data.title || 'Coord', {
    body: data.body || 'Hay algo para revisar en su tablero.',
    icon: '/icons/icon-192.png',
    badge: '/icons/badge-96.png',
    tag: data.tag || undefined,
    renotify: Boolean(data.tag),
    data: { path: data.path, url: data.url },
  }));
});

self.addEventListener('notificationclick', (event) => {
  event.notification.close();
  const { path, url } = event.notification.data ?? {};
  event.waitUntil(open(path || url));
});

async function open(address) {
  const home = new URL('/', self.location.origin);
  let url = new URL(address || '/', home);
  if (url.origin !== home.origin) url = home;

  const windows = await self.clients.matchAll({ type: 'window', includeUncontrolled: true });
  // Aprobar una PC o entrar no se interrumpe.
  const board = windows.find((w) => !/^\/(activar|entrar)\/?$/.test(new URL(w.url).pathname));
  if (board) {
    try {
      const focused = await board.focus();
      if (focused.url !== url.href) await focused.navigate(url.href);
      return;
    } catch {
      // No se pudo usar esa ventana: se abre otra.
    }
  }
  await self.clients.openWindow(url.href);
}
