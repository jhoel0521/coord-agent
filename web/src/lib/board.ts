import { ApiError, api } from './api';
import { createStore, useStore } from './store';
import type { Board, Id, Station } from './types';

const EVERY = 5_000;

export interface BoardState {
  board: Board | null;
  /** Hora de este dispositivo en que llegó lo último. */
  since: number | null;
  offline: boolean;
  error: string | null;
  signedOut: boolean;
}

const initial: BoardState = { board: null, since: null, offline: false, error: null, signedOut: false };
export const boardStore = createStore<BoardState>(initial);
export const useBoardState = (): BoardState => useStore(boardStore);

let timer: ReturnType<typeof setTimeout> | undefined;
let running = false;
let current: Promise<void> | null = null;
let again = false;

async function load(): Promise<void> {
  try {
    const board = await api<Board>('GET', '/board');
    // Mientras viajaba hubo un cambio: esto ya es viejo y viene otro detrás.
    if (again) return;
    boardStore.set({ board, since: Date.now(), offline: false, error: null, signedOut: false });
  } catch (error) {
    if (error instanceof ApiError && error.status === 401) {
      stopBoard();
      boardStore.set({ ...initial, signedOut: true });
    } else {
      const offline = !(error instanceof ApiError) || error.offline;
      boardStore.set((s) => ({ ...s, offline, error: offline ? null : (error as ApiError).message }));
    }
  }
}

/** Pide el tablero ya. Si hay un pedido en curso, hace otro al terminar: el de ahora puede ser anterior al cambio. */
export function refreshBoard(): Promise<void> {
  if (current) {
    again = true;
    return current;
  }
  clearTimeout(timer);
  const start = Date.now();
  current = (async () => {
    do {
      again = false;
      await load();
    } while (again);
  })().finally(() => {
    current = null;
    if (running && !document.hidden) timer = setTimeout(refreshBoard, Math.max(1_000, EVERY - (Date.now() - start)));
  });
  return current;
}

function onVisibility(): void {
  if (document.hidden) clearTimeout(timer);
  else void refreshBoard();
}

function onOffline(): void {
  boardStore.set((s) => ({ ...s, offline: true }));
}

const onOnline = (): void => void refreshBoard();

export function startBoard(): void {
  if (running) return;
  running = true;
  document.addEventListener('visibilitychange', onVisibility);
  window.addEventListener('offline', onOffline);
  window.addEventListener('online', onOnline);
  void refreshBoard();
}

export function stopBoard(): void {
  running = false;
  clearTimeout(timer);
  document.removeEventListener('visibilitychange', onVisibility);
  window.removeEventListener('offline', onOffline);
  window.removeEventListener('online', onOnline);
}

/** Adelanta en pantalla un cambio que el servidor ya aceptó, sin esperar la próxima consulta. */
export function patchBoard(change: (board: Board) => Board): void {
  boardStore.set((s) => (s.board ? { ...s, board: change(s.board) } : s));
}

export const stationOf = (board: Board, id: Id): Station | undefined => board.stations.find((s) => s.id === id);
export const hostName = (board: Board, id: Id): string => board.hosts.find((h) => h.id === id)?.name ?? 'PC';
