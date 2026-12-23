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
    data: { url: data.url },
  }));
});

self.addEventListener('notificationclick', (event) => {
  event.notification.close();
  event.waitUntil(open(event.notification.data?.url));
});

async function open(address) {
  const home = new URL('/', self.location.origin);
  let url = new URL(address || '/', home);
  if (url.origin !== home.origin) url = home;

  const windows = await self.clients.matchAll({ type: 'window', includeUncontrolled: true });
  // Solo el tablero: una pantalla de aprobación abierta no se toca.
  const board = windows.find((w) => new URL(w.url).pathname === '/');
  if (board) {
    try {
      const focused = await board.focus();
      const tab = (u) => u.searchParams.get('tab') ?? 'tablero';
      // La pestaña se lee al cargar: si es otra, hay que navegar.
      if (tab(new URL(focused.url)) !== tab(url)) await focused.navigate(url.href);
      return;
    } catch {
      // No se pudo usar esa ventana: se abre otra.
    }
  }
  await self.clients.openWindow(url.href);
}
