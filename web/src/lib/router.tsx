import type { AnchorHTMLAttributes, MouseEvent, RefObject } from 'react';
import { useEffect, useLayoutEffect } from 'react';
import { createStore, useStore } from './store';

export type Route =
  | { name: 'home' }
  | { name: 'chats'; archived: boolean }
  | { name: 'chat'; id: number; at: number | null }
  | { name: 'board'; project: string | null }
  | { name: 'pcs' }
  | { name: 'pc'; id: number }
  | { name: 'search'; q: string }
  | { name: 'settings' }
  | { name: 'login'; next: string }
  | { name: 'activate'; code: string }
  | { name: 'unknown' };

interface Entry {
  href: string;
  /** Identifica esta entrada del historial: con ella se recuerda por dónde iba la lista. */
  key: string;
  depth: number;
}

function read(): Entry {
  const state = (history.state ?? {}) as Partial<Entry>;
  return { href: location.pathname + location.search, key: state.key ?? 'inicio', depth: state.depth ?? 0 };
}

const entryStore = createStore<Entry>(
  typeof window === 'undefined' ? { href: '/', key: 'inicio', depth: 0 } : read(),
);

if (typeof window !== 'undefined') {
  history.scrollRestoration = 'manual';
  window.addEventListener('popstate', () => entryStore.set(read()));
}

export const useEntry = (): Entry => useStore(entryStore);

export function go(href: string, options: { replace?: boolean } = {}): void {
  const now = entryStore.get();
  if (href === now.href && !options.replace) return;
  const entry: Entry = options.replace
    ? { ...now, href }
    : { href, key: Math.random().toString(36).slice(2), depth: now.depth + 1 };
  history[options.replace ? 'replaceState' : 'pushState']({ key: entry.key, depth: entry.depth }, '', href);
  entryStore.set(entry);
}

/** Vuelve a donde estaba. Si la página se abrió directo aquí, va a `fallback`. */
export function goBack(fallback: string): void {
  if (entryStore.get().depth > 0) history.back();
  else go(fallback, { replace: true });
}

/** Solo direcciones de esta web: `volver` viene en la dirección y lo puede escribir cualquiera. */
export function safePath(path: string | null): string {
  if (!path) return '/';
  try {
    const url = new URL(path, location.origin);
    return url.origin === location.origin && !url.pathname.startsWith('/entrar') ? url.pathname + url.search : '/';
  } catch {
    return '/';
  }
}

export function parse(href: string): Route {
  const url = new URL(href, 'http://coord.invalid');
  const parts = url.pathname.split('/').filter(Boolean);
  const [place, id, extra] = parts;
  const q = url.searchParams;
  const number = (text: string | null | undefined): number | null => (text && /^\d+$/.test(text) ? Number(text) : null);

  if (!place) return { name: 'home' };
  if (extra) return { name: 'unknown' };
  if (id !== undefined) {
    const value = number(id);
    if (value !== null && place === 'chats') return { name: 'chat', id: value, at: number(q.get('en')) };
    if (value !== null && place === 'pcs') return { name: 'pc', id: value };
    return { name: 'unknown' };
  }
  switch (place) {
    case 'chats':
      return { name: 'chats', archived: q.get('ver') === 'archivados' };
    case 'tablero':
      return { name: 'board', project: q.get('proyecto') };
    case 'pcs':
      return { name: 'pcs' };
    case 'buscar':
      return { name: 'search', q: q.get('q') ?? '' };
    case 'ajustes':
      return { name: 'settings' };
    case 'entrar':
      return { name: 'login', next: q.get('volver') ?? '/' };
    case 'activar':
      return { name: 'activate', code: q.get('codigo') ?? '' };
    default:
      return { name: 'unknown' };
  }
}

export function Link({ href, onClick, ...rest }: AnchorHTMLAttributes<HTMLAnchorElement> & { href: string }) {
  const click = (event: MouseEvent<HTMLAnchorElement>): void => {
    onClick?.(event);
    if (event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
    event.preventDefault();
    go(href);
  };
  return <a href={href} onClick={click} {...rest} />;
}

const positions = new Map<string, number>();

/** Al volver con «atrás», la lista aparece en el mismo punto. `key` por defecto es la entrada del historial. */
export function useScrollMemory(ref: RefObject<HTMLElement | null>, name: string, perEntry = true): void {
  const { key } = useEntry();
  const id = perEntry ? `${key}:${name}` : name;
  useLayoutEffect(() => {
    if (ref.current) ref.current.scrollTop = positions.get(id) ?? 0;
  }, [id, ref]);
  useEffect(() => {
    const element = ref.current;
    if (!element) return;
    const save = (): void => void positions.set(id, element.scrollTop);
    element.addEventListener('scroll', save, { passive: true });
    return () => element.removeEventListener('scroll', save);
  }, [id, ref]);
}
