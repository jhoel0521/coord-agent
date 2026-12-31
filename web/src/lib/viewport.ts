import { useSyncExternalStore } from 'react';

const TEXT = /^(text|search|password|number|time|email|url|tel|)$/;

function writing(): boolean {
  const element = document.activeElement;
  if (element instanceof HTMLTextAreaElement) return true;
  return element instanceof HTMLInputElement && TEXT.test(element.type);
}

/**
 * La pantalla mide lo que queda visible. Android achica la página con el teclado; el iPhone la deja
 * igual y la desplaza: por eso se mira `visualViewport` y no `100vh`.
 */
export function trackViewport(app: HTMLElement): () => void {
  const view = window.visualViewport;
  if (!view) return () => {};
  const tallest = new Map<number, number>();
  let height = view.height;
  const measure = (): void => {
    // Con la página ampliada con los dedos, lo visible no es la pantalla.
    if (view.scale > 1.01) return;
    const width = Math.round(view.width);
    const full = Math.max(tallest.get(width) ?? 0, view.height);
    tallest.set(width, full);
    app.style.setProperty('--vv-height', `${view.height}px`);
    app.style.setProperty('--vv-top', `${view.offsetTop}px`);
    const keyboard = full - view.height > 120 && writing();
    app.toggleAttribute('data-keyboard', keyboard);
    if (keyboard && view.height !== height) {
      requestAnimationFrame(() => document.activeElement?.closest('.scroller') && document.activeElement.scrollIntoView({ block: 'nearest' }));
    }
    height = view.height;
  };
  measure();
  view.addEventListener('resize', measure);
  view.addEventListener('scroll', measure);
  document.addEventListener('focusin', measure);
  return () => {
    view.removeEventListener('resize', measure);
    view.removeEventListener('scroll', measure);
    document.removeEventListener('focusin', measure);
  };
}

export function useMedia(query: string): boolean {
  return useSyncExternalStore(
    (listener) => {
      const media = window.matchMedia(query);
      media.addEventListener('change', listener);
      return () => media.removeEventListener('change', listener);
    },
    () => window.matchMedia(query).matches,
    () => false,
  );
}

export const WIDE = '(min-width: 64rem)';
export const VERY_WIDE = '(min-width: 80rem)';
export const MOUSE = '(hover: hover) and (pointer: fine)';
