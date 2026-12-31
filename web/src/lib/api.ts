type Method = 'GET' | 'POST' | 'PUT' | 'PATCH' | 'DELETE';

const NO_CONNECTION = 'No hay conexión con Coord.';

export class ApiError extends Error {
  /** 0 si el pedido no llegó o la respuesta no es de Coord. */
  readonly status: number;

  constructor(status: number, message: string) {
    super(message);
    this.status = status;
  }

  /** Conviene repetir el mismo pedido más tarde. */
  get offline(): boolean {
    return this.status === 0 || this.status >= 500;
  }
}

export function messageOf(error: unknown): string {
  if (error instanceof ApiError) return error.offline ? NO_CONNECTION : error.message;
  return 'Algo falló. Intente de nuevo.';
}

function csrf(): string | null {
  const found = document.cookie.split('; ').find((c) => c.startsWith('XSRF-TOKEN='));
  return found ? decodeURIComponent(found.slice('XSRF-TOKEN='.length)) : null;
}

async function send(method: Method, path: string, body?: unknown): Promise<Response> {
  const headers: Record<string, string> = { Accept: 'application/json' };
  if (method !== 'GET') {
    // La cookie llega con cualquier respuesta: en una ventana nueva todavía no está.
    if (!csrf()) await fetch('/api/ui/session', { headers, signal: AbortSignal.timeout(15_000) });
    headers['Content-Type'] = 'application/json';
    headers['X-XSRF-TOKEN'] = csrf() ?? '';
  }
  return fetch(`/api/ui${path}`, {
    method,
    headers,
    body: method === 'GET' ? undefined : JSON.stringify(body ?? {}),
    credentials: 'same-origin',
    cache: 'no-store',
    signal: AbortSignal.timeout(15_000),
  });
}

export async function api<T>(method: Method, path: string, body?: unknown): Promise<T> {
  let response: Response;
  let json: unknown;
  try {
    response = await send(method, path, body);
    if (response.status === 419) {
      await fetch('/api/ui/session', { signal: AbortSignal.timeout(15_000) });
      response = await send(method, path, body);
    }
    json = await response.json();
  } catch {
    throw new ApiError(0, NO_CONNECTION);
  }
  if (!response.ok) {
    const message = (json as { message?: unknown } | null)?.message;
    throw new ApiError(response.status, typeof message === 'string' ? message : 'Algo falló. Intente de nuevo.');
  }
  return json as T;
}
