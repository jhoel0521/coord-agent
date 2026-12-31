import { useCallback, useEffect, useState } from 'react';
import { saved } from './store';

const PREFIX = 'coord:borrador:';
const KEEP_DAYS = 60;

interface Saved<T> {
  at: number;
  value: T;
}

export interface ChatDraft {
  mode: 'message' | 'task';
  title: string;
  text: string;
  replyTo: { id: number; excerpt: string } | null;
}

export interface AnswerDraft {
  chosen: string[];
  comment: string;
}

export const emptyChatDraft: ChatDraft = { mode: 'message', title: '', text: '', replyTo: null };

function store<T>(key: string, value: T | null): void {
  saved.write(PREFIX + key, value === null ? null : ({ at: Date.now(), value } satisfies Saved<T>));
}

/** Lo que se está escribiendo, guardado en este dispositivo. `null` lo borra. */
export function useDraft<T>(key: string, empty: T): [T, (next: T | null) => void] {
  const load = (): T => saved.read<Saved<T> | null>(PREFIX + key, null)?.value ?? empty;
  const [state, setState] = useState(() => ({ key, value: load() }));
  let current = state;
  if (state.key !== key) {
    current = { key, value: load() };
    setState(current);
  }
  const update = useCallback(
    (next: T | null) => {
      store(key, next);
      setState({ key, value: next ?? empty });
    },
    [key, empty],
  );
  // La misma pregunta puede estar abierta en otra ventana.
  useEffect(() => {
    const onStorage = (event: StorageEvent): void => {
      if (event.key === PREFIX + key && !document.hasFocus()) setState({ key, value: load() });
    };
    window.addEventListener('storage', onStorage);
    return () => window.removeEventListener('storage', onStorage);
  });
  return [current.value, update];
}

export function pruneDrafts(): void {
  const oldest = Date.now() - KEEP_DAYS * 86_400_000;
  for (const key of saved.keys(PREFIX)) {
    if ((saved.read<Saved<unknown> | null>(key, null)?.at ?? 0) < oldest) saved.write(key, null);
  }
}

/** Al salir de la cuenta no queda nada escrito en este dispositivo. */
export function forgetEverything(): void {
  for (const key of saved.keys('coord:')) saved.write(key, null);
}
