import { clsx } from 'clsx';
import { Check, Clock, ExternalLink, Star, Undo2 } from 'lucide-react';
import { useState } from 'react';
import { Button } from '../components/Button';
import { StatusTag } from '../components/Status';
import { toast } from '../components/Toast';
import { useMarkCards } from '../lib/api';
import { toolName } from '../lib/format';
import type { Card as CardData, Host, Station } from '../lib/types';

/** Una tarjeta terminada y leída ya no se muestra. */
export const isShown = (card: CardData) => !(card.col === 'done' && card.read_at !== null);

/** Marcar como leídas, con aviso para deshacer. */
export function useRead() {
  const mark = useMarkCards();
  const send = (ids: number[], read: boolean) =>
    mark.mutateAsync({ ids, read }).then(
      () => true,
      (error: Error) => {
        toast.error(error.message);
        return false;
      },
    );
  // mutateAsync y no mutate: la tarjeta puede desaparecer antes de que llegue la respuesta.
  const read = async (ids: number[]) => {
    if (!(await send(ids, true))) return;
    toast(ids.length === 1 ? 'Tarjeta marcada como leída' : `${ids.length} tarjetas marcadas como leídas`, {
      action: { label: 'Deshacer', onClick: () => void send(ids, false) },
    });
  };
  return { read, unread: (ids: number[]) => void send(ids, false), busy: mark.isPending };
}

/** `detail`: dos agentes usan la misma sección y hay que decir además herramienta y PC. */
export function Card({ card, station, host, detail }: { card: CardData; station: Station; host?: Host; detail: boolean }) {
  const { read, unread, busy } = useRead();
  const [open, setOpen] = useState(false);
  const long = (card.summary?.length ?? 0) > 160;
  const isRead = card.read_at !== null;
  const who = [station.section, detail && toolName(station.tool), host?.name].filter(Boolean).join(' · ');
  const action = isRead ? 'Marcar sin leer' : 'Marcar como leída';
  const Icon = isRead ? Undo2 : Check;

  return (
    <article
      className={clsx(
        'flex flex-col gap-2 rounded-md border border-hairline p-3 break-words',
        // Leída: se apaga con el fondo y no con transparencia, para que el texto conserve el contraste.
        isRead ? 'border-dashed text-muted' : 'bg-surface',
      )}
    >
      {card.important && !isRead && (
        <div><StatusTag tone="accent" icon={Star} label="Importante" /></div>
      )}
      <div className="flex items-start gap-2">
        <h4 className={clsx('min-w-0 flex-1 text-sm', isRead ? 'font-medium' : 'font-semibold')}>{card.title}</h4>
        <Button
          variant="ghost"
          busy={busy}
          onClick={() => (isRead ? unread([card.id]) : void read([card.id]))}
          aria-label={`${action}: ${card.title}`}
          title={action}
          className="-my-2 -mr-2 w-11 shrink-0 !px-0 md:w-9"
        >
          <Icon aria-hidden className="size-4" />
        </Button>
      </div>
      {card.summary && (
        <p className={clsx('text-muted', long && !open && 'line-clamp-3')}>{card.summary}</p>
      )}
      {long && (
        <Button variant="link" aria-expanded={open} onClick={() => setOpen(!open)} className="-my-2 self-start">
          {open ? 'Ver menos' : 'Ver más'}
        </Button>
      )}
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted [overflow-wrap:anywhere]">
        <span>{who}</span>
        {card.section && card.section !== station.section && <span>{card.section}</span>}
        {card.eta && (
          <span className="inline-flex items-center gap-1 tabular-nums">
            <Clock aria-hidden className="size-4 shrink-0" />{card.eta}
          </span>
        )}
        {card.ref && (card.ref.startsWith('https://') ? (
          <a href={card.ref} target="_blank" rel="noreferrer" className="inline-flex min-h-11 items-center gap-1 underline hover:text-ink active:opacity-70 md:min-h-0">
            Referencia<ExternalLink aria-hidden className="size-4" />
          </a>
        ) : <span className="font-mono">{card.ref}</span>)}
      </div>
    </article>
  );
}
