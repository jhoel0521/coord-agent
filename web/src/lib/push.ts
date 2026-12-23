// Avisos en este dispositivo: estado del navegador y suscripción.
import type { PushSubscribeInput } from './types';

export type PushState = 'ios' | 'unsupported' | 'blocked' | 'off' | 'on';

export async function pushState(): Promise<PushState> {
  // En iPhone y iPad sin instalar no existe PushManager: se mira antes.
  const apple = /iPad|iPhone|iPod/.test(navigator.userAgent) || (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1);
  if (apple && !matchMedia('(display-mode: standalone)').matches) return 'ios';
  if (!('serviceWorker' in navigator) || !('PushManager' in window) || !('Notification' in window)) return 'unsupported';
  if (Notification.permission === 'denied') return 'blocked';
  return (await currentSubscription()) && Notification.permission === 'granted' ? 'on' : 'off';
}

export async function currentSubscription(): Promise<PushSubscription | null> {
  // `ready` se quedaría esperando si nunca se registró.
  const registration = await navigator.serviceWorker.getRegistration();
  return (await registration?.pushManager.getSubscription()) ?? null;
}

function toBytes(base64url: string): Uint8Array<ArrayBuffer> {
  const binary = atob(base64url.replace(/-/g, '+').replace(/_/g, '/'));
  return Uint8Array.from(binary, (c) => c.charCodeAt(0));
}

/** null si la persona no dio permiso. */
export async function subscribe(key: string): Promise<{ subscription: PushSubscription; input: PushSubscribeInput } | null> {
  // El permiso se pide primero, todavía dentro del toque.
  if ((await Notification.requestPermission()) !== 'granted') return null;
  await navigator.serviceWorker.register('/sw.js');
  const registration = await navigator.serviceWorker.ready;
  const wanted = toBytes(key);
  let subscription = await registration.pushManager.getSubscription();
  const used = subscription?.options.applicationServerKey;
  if (subscription && used && String(new Uint8Array(used)) !== String(wanted)) {
    await subscription.unsubscribe();
    subscription = null;
  }
  subscription ??= await registration.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: wanted });
  const { endpoint, keys } = subscription.toJSON();
  return { subscription, input: { endpoint: endpoint!, keys: { p256dh: keys!.p256dh!, auth: keys!.auth! } } };
}
