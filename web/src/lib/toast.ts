import { createStore } from './store';

export interface ToastAction {
  label: string;
  run: () => void;
}

export interface Toast {
  id: number;
  text: string;
  tone: 'ok' | 'error';
  actions: ToastAction[];
}

export const toastStore = createStore<Toast | null>(null);
let count = 0;

export function toast(text: string, actions: ToastAction[] = [], tone: Toast['tone'] = 'ok'): void {
  toastStore.set({ id: ++count, text, tone, actions });
}

export const toastError = (text: string): void => toast(text, [], 'error');
