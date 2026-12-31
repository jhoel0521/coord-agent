import { MutationCache, QueryCache, QueryClient, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import type {
  AnswerInput, Board, CardsReadInput, HostDetail, HostInput, LoginInput, LoginRequest, ProjectOrderInput,
  PushSubscribeInput, PushTestInput, PushUnsubscribeInput, ResolveLoginInput, Session, SettingsInput,
} from './types';

export class ApiError extends Error {
  /** status 0: no hubo respuesta del servidor. */
  constructor(message: string, readonly status: number) {
    super(message);
    this.name = 'ApiError';
  }
}

async function request<T = void>(method: string, path: string, body?: unknown): Promise<T> {
  // Con ?demo en desarrollo no hace falta servidor. La versión de producción no incluye demo.ts.
  if (import.meta.env.DEV) {
    if (new URLSearchParams(location.search).has('demo')) {
      const { demoRequest } = await import('./demo');
      return (await demoRequest(method, path, body)) as T;
    }
  }

  const headers: Record<string, string> = { Accept: 'application/json' };
  const token = document.cookie.match(/(?:^|;\s*)XSRF-TOKEN=([^;]*)/)?.[1];
  if (token) headers['X-XSRF-TOKEN'] = decodeURIComponent(token);
  if (body !== undefined) headers['Content-Type'] = 'application/json';

  let response: Response;
  try {
    response = await fetch(`/api/ui${path}`, {
      method,
      headers,
      body: body === undefined ? undefined : JSON.stringify(body),
      credentials: 'same-origin',
      signal: AbortSignal.timeout(15_000),
    });
  } catch {
    throw new ApiError('No hay conexión con el servidor. Revise su internet y vuelva a intentarlo.', 0);
  }

  let data: unknown;
  try {
    data = await response.json();
  } catch {
    data = undefined;
  }

  if (response.ok) {
    if (data === undefined && method === 'GET') {
      throw new ApiError('El servidor no respondió como se esperaba. Vuelva a intentarlo en un momento.', response.status);
    }
    return data as T;
  }

  const message = (data as { message?: unknown } | undefined)?.message;
  if (response.status === 419) {
    throw new ApiError('La página estuvo abierta mucho tiempo. Vuelva a intentarlo.', 419);
  }
  if (response.status >= 500 || typeof message !== 'string' || message === '') {
    throw new ApiError('El servidor no pudo atender el pedido. Vuelva a intentarlo en un momento.', response.status);
  }
  throw new ApiError(message, response.status);
}

export function createQueryClient(): QueryClient {
  const onError = (error: Error) => {
    if (!(error instanceof ApiError)) return;
    if (error.status === 401) {
      client.setQueryData<Session>(['session'], { logged_in: false });
      client.removeQueries({ queryKey: ['board'] });
      client.removeQueries({ queryKey: ['host'] });
    }
    // Pedir la sesión otra vez renueva la cookie XSRF-TOKEN.
    if (error.status === 419) void client.invalidateQueries({ queryKey: ['session'] });
  };
  const client: QueryClient = new QueryClient({
    queryCache: new QueryCache({ onError }),
    mutationCache: new MutationCache({
      onError: (error, _vars, _result, mutation) => {
        // En el login un 401 es la contraseña mala; el 419 sí renueva la cookie.
        if (mutation.meta?.isLogin && error instanceof ApiError && error.status === 401) return;
        onError(error);
      },
    }),
    // 'always': sin red el pedido falla con un mensaje en vez de quedar en pausa.
    defaultOptions: {
      queries: { networkMode: 'always', retry: false },
      mutations: { networkMode: 'always' },
    },
  });
  return client;
}

export function useSession() {
  return useQuery({ queryKey: ['session'], queryFn: () => request<Session>('GET', '/session') });
}

/** Si un pedido falla, `data` conserva lo último que llegó: mire `data` antes que `isError`. */
export function useBoard() {
  return useQuery({
    queryKey: ['board'],
    queryFn: () => request<Board>('GET', '/board'),
    refetchInterval: 5000,
    refetchOnWindowFocus: 'always',
  });
}

/** Pedirlo le avisa al monitor que alguien mira esa PC. Con la pestaña oculta no se pide. */
export function useHostDetail(id: number) {
  return useQuery({
    queryKey: ['host', id],
    queryFn: () => request<HostDetail>('GET', `/hosts/${id}`),
    refetchInterval: 5000,
    refetchOnWindowFocus: 'always',
  });
}

export function useLogin() {
  const client = useQueryClient();
  return useMutation({
    meta: { isLogin: true },
    mutationFn: (input: LoginInput) => request('POST', '/login', input),
    onSuccess: () => client.setQueryData<Session>(['session'], { logged_in: true }),
  });
}

export function useLogout() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: () => request('POST', '/logout'),
    onSuccess: () => {
      client.setQueryData<Session>(['session'], { logged_in: false });
      client.removeQueries({ queryKey: ['board'] });
      client.removeQueries({ queryKey: ['host'] });
    },
  });
}

/** Acción que cambia el tablero. Se vuelve a pedir también si falla: un 409 significa que algo cambió. */
function useBoardAction<V>(mutationFn: (vars: V) => Promise<void>, scope?: { id: string }) {
  const client = useQueryClient();
  return useMutation({
    mutationFn,
    scope,
    onSettled: () => client.invalidateQueries({ queryKey: ['board'] }),
  });
}

export const useMarkCards = () =>
  useBoardAction((input: CardsReadInput) => request('POST', '/cards/read', input));

export const useAnswerDecision = () =>
  useBoardAction(({ id, ...input }: AnswerInput & { id: number }) =>
    request('POST', `/decisions/${id}/answer`, input));

export const useDeleteDecision = () => useBoardAction((id: number) => request('DELETE', `/decisions/${id}`));

export const useSaveSettings = () =>
  useBoardAction((input: SettingsInput) => request('PUT', '/settings', input));

// Con `scope` los cambios seguidos salen de a uno y no llegan cruzados.
export const useSaveProjectOrder = () =>
  useBoardAction((input: ProjectOrderInput) => request('PUT', '/project-order', input), { id: 'project-order' });

export const useUpdateHost = () =>
  useBoardAction(({ id, ...input }: HostInput & { id: number }) => request('PATCH', `/hosts/${id}`, input));

export const useRevokeCredential = () => useBoardAction((id: number) => request('DELETE', `/credentials/${id}`));

export const useRemoveStation = () => useBoardAction((id: number) => request('DELETE', `/stations/${id}`));

export const useReleaseLease = () => useBoardAction((id: number) => request('DELETE', `/leases/${id}`));

/** Pone primera una prueba que espera, o la devuelve a su lugar. */
export const useAdvanceLease = () =>
  useBoardAction(({ id, advance }: { id: number; advance: boolean }) =>
    request(advance ? 'POST' : 'DELETE', `/leases/${id}/next`));

export function useLoginRequest(code: string) {
  return useQuery({
    queryKey: ['login-request', code],
    queryFn: () => request<LoginRequest>('GET', `/logins/${encodeURIComponent(code)}`),
    enabled: code !== '',
    refetchOnWindowFocus: false,
  });
}

export function useResolveLogin() {
  return useMutation({
    mutationFn: ({ code, ...input }: ResolveLoginInput & { code: string }) =>
      request('POST', `/logins/${encodeURIComponent(code)}`, input),
  });
}

export function usePushSubscribe() {
  return useMutation({ mutationFn: (input: PushSubscribeInput) => request('POST', '/push', input) });
}

export function usePushUnsubscribe() {
  return useMutation({ mutationFn: (input: PushUnsubscribeInput) => request('DELETE', '/push', input) });
}

export function usePushTest() {
  return useMutation({ mutationFn: (input: PushTestInput) => request('POST', '/push/test', input) });
}
