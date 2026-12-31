import type { ReactNode } from 'react';
import { useEffect, useState } from 'react';
import { api, messageOf } from '../lib/api';
import { fullWhen, toolName } from '../lib/format';
import { Link, go } from '../lib/router';
import type { EventKind, SearchResult } from '../lib/types';
import { MOUSE, useMedia } from '../lib/viewport';
import { Button } from '../ui/Button';
import { ArchiveIcon, MagnifyingGlassIcon } from '../ui/icons';
import { Empty, Skeleton, Tag } from '../ui/parts';
import { Screen } from './Shell';

interface Found {
  q: string;
  results: SearchResult[];
  more: boolean;
}

/** Lo último que se buscó: al volver de un chat, la lista sigue ahí. */
let last: Found | null = null;

const KINDS: Record<EventKind, string> = {
  message: 'Mensaje',
  task: 'Tarea que usted dio',
  task_declined: 'Tarea rechazada',
  question: 'Pregunta',
  answer: 'Su respuesta',
  applied: 'Resultado',
  card_started: 'Empezó una tarea',
  card_done: 'Tarea terminada',
  card_important: 'Importante',
  card_read: 'Usted leyó',
  card_unread: 'Usted dejó sin leer',
  note: 'Nota',
  blocked: 'Bloqueo',
  test_killed: 'Prueba cortada',
};

function Marked({ text, q }: { text: string; q: string }) {
  const parts: ReactNode[] = [];
  const low = text.toLocaleLowerCase('es');
  const find = q.toLocaleLowerCase('es');
  // Pocas letras cambian de largo en minúscula; si pasa, se muestra sin marcar.
  if (low.length !== text.length) return <>{text}</>;
  let from = 0;
  for (let at = low.indexOf(find); at >= 0; at = low.indexOf(find, from)) {
    parts.push(text.slice(from, at), <mark key={at} className="rounded-sm bg-action-soft px-0.5 font-bold text-text underline decoration-action decoration-2 underline-offset-2">{text.slice(at, at + find.length)}</mark>);
    from = at + find.length;
  }
  parts.push(text.slice(from));
  return <>{parts}</>;
}

export function Search({ q }: { q: string }) {
  const [text, setText] = useState(q);
  const [found, setFound] = useState<Found | null>(last?.q === q ? last : null);
  const [error, setError] = useState<string | null>(null);
  const [turn, setTurn] = useState(0);
  const mouse = useMedia(MOUSE);
  const query = q.trim();
  const valid = query.length >= 2;

  // Se busca al dejar de escribir; la dirección cambia para poder volver o compartirla.
  useEffect(() => {
    const next = text.trim();
    if (next === query) return;
    const timer = setTimeout(() => go(next ? `/buscar?q=${encodeURIComponent(next)}` : '/buscar', { replace: true }), 350);
    return () => clearTimeout(timer);
  }, [text, query]);

  useEffect(() => {
    setError(null);
    if (!valid || last?.q === query) return;
    let alive = true;
    api<Omit<Found, 'q'>>('GET', `/search?q=${encodeURIComponent(query)}`).then(
      (r) => {
        if (!alive) return;
        last = { q: query, ...r };
        setFound(last);
      },
      (cause: unknown) => alive && setError(messageOf(cause)),
    );
    return () => {
      alive = false;
    };
  }, [query, valid, turn]);

  const current = found?.q === query ? found : null;
  return (
    <Screen title="Buscar">
      <form role="search" onSubmit={(event) => event.preventDefault()} className="sticky top-0 z-10 bg-bg pb-4">
        <label className="relative block">
          <span className="sr-only">Buscar en todos los chats</span>
          <MagnifyingGlassIcon size={20} aria-hidden className="absolute top-1/2 left-3 -translate-y-1/2 text-muted" />
          <input
            type="search"
            autoFocus={mouse || !q}
            enterKeyHint="search"
            maxLength={100}
            placeholder="Una palabra de cualquier chat"
            value={text}
            onChange={(event) => setText(event.target.value)}
            className="min-h-12 w-full rounded-md border border-border bg-surface pr-3 pl-10 focus-visible:border-focus"
          />
        </label>
      </form>
      <div aria-live="polite">
        {!valid && <Empty title="Busque en todos los chats">También en los archivados. Escriba al menos dos letras.</Empty>}
        {valid && error && (
          <Empty title="No se pudo buscar" action={<Button onClick={() => setTurn(turn + 1)}>Intentar de nuevo</Button>}>
            <p>{error}</p>
          </Empty>
        )}
        {valid && !error && !current && <Skeleton rows={3} />}
        {valid && !error && current && current.results.length === 0 && (
          <Empty title={`Nada con «${query}»`}>
            <p>Pruebe con menos letras. Las tildes cuentan: «catalogo» no encuentra «catálogo».</p>
          </Empty>
        )}
        {valid && !error && current && current.results.length > 0 && (
          <ul>
            {current.results.map((r) => (
              <li key={r.event_id} className="border-t border-hairline first:border-t-0">
                <Link href={`/chats/${r.chat_id}?en=${r.event_id}`} className="-mx-2 grid gap-1 rounded-md px-2 py-3 hover:bg-raised">
                  <span className="flex flex-wrap items-baseline justify-between gap-x-3 text-small text-muted">
                    <span>{KINDS[r.kind]}</span>
                    <time dateTime={r.at} className="tnum">
                      {fullWhen(r.at)}
                    </time>
                  </span>
                  <span className="line-clamp-3 wrap-anywhere">
                    <Marked text={r.excerpt} q={query} />
                  </span>
                  <span className="flex flex-wrap items-center gap-x-3 text-small text-muted">
                    <span>
                      <strong className="font-semibold text-text">{r.section}</strong> · {r.project} · {toolName(r.tool)} · {r.host}
                    </span>
                    {r.archived && <Tag icon={ArchiveIcon}>Archivado</Tag>}
                  </span>
                </Link>
              </li>
            ))}
          </ul>
        )}
        {valid && current?.more && <p className="py-4 text-center text-muted">Hay más. Agregue otra palabra para acercarse.</p>}
      </div>
    </Screen>
  );
}
