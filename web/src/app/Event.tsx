import type { ReactNode } from 'react';
import { memo, useState } from 'react';
import { readCards } from '../lib/actions';
import { fullWhen, safeUrl, timeOf } from '../lib/format';
import type { Outgoing } from '../lib/outbox';
import { discard, retry } from '../lib/outbox';
import type { Card, ChatEvent, Decision, Id } from '../lib/types';
import { Button } from '../ui/Button';
import { cx } from '../ui/cx';
import type { Icon } from '../ui/icons';
import {
  ArrowBendUpLeftIcon,
  ArrowSquareOutIcon,
  CaretDownIcon,
  CheckCircleIcon,
  CheckIcon,
  ChecksIcon,
  ClockIcon,
  EyeIcon,
  EyeSlashIcon,
  HandPalmIcon,
  ListChecksIcon,
  NotePencilIcon,
  PlayCircleIcon,
  QuestionIcon,
  ScissorsIcon,
  WarningCircleIcon,
  WarningIcon,
  WifiSlashIcon,
  XCircleIcon,
} from '../ui/icons';
import { Disclosure, LongText, Tag } from '../ui/parts';
import { Question, QuestionContext, QuestionText } from './Question';

export interface EventContext {
  /** Hechos cargados, para mostrar a qué contesta cada uno. */
  known: ReadonlyMap<Id, ChatEvent>;
  decisions: ReadonlyMap<Id, Decision>;
  /** Tareas importantes o terminadas sin leer, por su último hecho. */
  unread: ReadonlyMap<Id, Card>;
  /** Tareas que el agente todavía no tomó. */
  untaken: ReadonlySet<Id>;
  declined: ReadonlySet<Id>;
  finished: ReadonlySet<Id>;
  archived: boolean;
  onJump: (id: Id) => void;
  onReply: (event: ChatEvent) => void;
}

const Hour = ({ at }: { at: string }) => (
  <time dateTime={at} title={fullWhen(at)} className="tnum shrink-0 text-small text-muted">
    {timeOf(at)}
  </time>
);

const quoteOf = (event: ChatEvent): string => (event.title ?? event.text ?? '').replace(/\s+/g, ' ');

/** A qué contesta. Al tocarlo va a ese punto del chat. */
function Quote({ to, context }: { to: Id | null; context: EventContext }) {
  if (to === null) return null;
  const original = context.known.get(to);
  return (
    <button
      type="button"
      onClick={() => context.onJump(to)}
      className="-ml-2 flex min-h-control max-w-full items-center gap-2 rounded-md px-2 text-left text-small text-muted hover:bg-raised hover:text-text"
    >
      <ArrowBendUpLeftIcon size={16} weight="bold" aria-hidden className="shrink-0" />
      <span className="sr-only">Contesta a: </span>
      <span className="truncate">{original ? quoteOf(original) : 'Ver a qué contesta'}</span>
    </button>
  );
}

function FromAgent({ children }: { children: ReactNode }) {
  return <div className="max-w-[44rem]">{children}</div>;
}

function FromPerson({ children, below, faded }: { children: ReactNode; below: ReactNode; faded?: boolean }) {
  return (
    <div className="ml-auto grid w-fit max-w-[min(88%,36rem)] grid-cols-[minmax(0,1fr)] justify-items-end gap-1">
      <div className={cx('max-w-full rounded-lg rounded-br-sm bg-raised px-4 py-2.5', faded && 'border border-dashed border-border bg-transparent')}>{children}</div>
      <div className="flex flex-wrap items-center justify-end gap-x-3 text-right">{below}</div>
    </div>
  );
}

/** Enviado, Recibido o Contestado. Una tarea dice además si la tomó. */
function Delivery({ event, context }: { event: ChatEvent; context: EventContext }) {
  const task = event.kind === 'task';
  if (task && context.declined.has(event.id)) return <Tag icon={XCircleIcon} tone="danger">Rechazada</Tag>;
  if (task && context.finished.has(event.id)) return <Tag icon={CheckCircleIcon} tone="success">Terminada</Tag>;
  if (event.answered_at) {
    return (
      <Tag icon={ChecksIcon} tone="success">
        {task ? 'Tomada' : 'Contestado'} {timeOf(event.answered_at)}
      </Tag>
    );
  }
  const step = event.delivered_at ? (
    <Tag icon={ChecksIcon}>Recibido {timeOf(event.delivered_at)}</Tag>
  ) : (
    <Tag icon={CheckIcon}>Enviado</Tag>
  );
  if (!task) return step;
  return (
    <>
      <Tag icon={ClockIcon} tone="warning">
        Sin tomar
      </Tag>
      {step}
    </>
  );
}

function PersonBody({ kind, title, text }: { kind: string; title: string | null; text: string | null }) {
  return (
    <>
      {kind === 'task' && <Tag icon={ListChecksIcon}>Tarea</Tag>}
      {title && <p className="font-bold">{title}</p>}
      {text && <LongText text={text} />}
    </>
  );
}

const LINES: Partial<Record<ChatEvent['kind'], { icon: Icon; say: string; tone: string }>> = {
  card_started: { icon: PlayCircleIcon, say: 'Empezó', tone: 'text-info' },
  card_done: { icon: CheckCircleIcon, say: 'Terminó', tone: 'text-success' },
  card_important: { icon: WarningIcon, say: 'Importante', tone: 'text-warning' },
  card_read: { icon: EyeIcon, say: 'Usted leyó', tone: 'text-muted' },
  card_unread: { icon: EyeSlashIcon, say: 'Usted dejó sin leer', tone: 'text-muted' },
  note: { icon: NotePencilIcon, say: 'Nota', tone: 'text-muted' },
};

/** Un cambio de tarea o una nota: un renglón, con su detalle al tocar. */
function Line({ event, context }: { event: ChatEvent; context: EventContext }) {
  const [open, setOpen] = useState(false);
  const look = LINES[event.kind];
  if (!look) return null;
  const Glyph = look.icon;
  const card = context.unread.get(event.id);
  const link = safeUrl(event.data?.ref);
  const note = event.kind === 'note';
  const extra = Boolean((!note && event.text) || event.data?.eta || event.data?.section || link || event.reply_to);
  const line = (
    <>
      <Glyph size={20} weight="bold" aria-hidden className={cx('mt-0.5 shrink-0', look.tone)} />
      <span className="min-w-0 flex-1 wrap-anywhere">
        <span className="font-semibold">{look.say}: </span>
        {note ? event.text : event.title}
        {card && <span className="ml-2 text-small font-semibold whitespace-nowrap text-warning">Sin leer</span>}
      </span>
      {extra && (
        <CaretDownIcon size={16} weight="bold" aria-hidden className={cx('mt-1 shrink-0 text-muted transition-transform duration-(--quick)', open && 'rotate-180')} />
      )}
      <Hour at={event.at} />
    </>
  );
  const shape = 'flex w-full items-start gap-3 rounded-md py-2 text-left';
  return (
    <div className="max-w-[44rem]">
      {extra ? (
        <button type="button" aria-expanded={open} onClick={() => setOpen(!open)} className={cx(shape, 'min-h-control hover:bg-raised')}>
          {line}
        </button>
      ) : (
        <div className={shape}>{line}</div>
      )}
      {open && (
        <div className="grid gap-1 pb-2 pl-8">
          {event.text && !note && <LongText text={event.text} />}
          {event.data?.section && <p className="text-small text-muted">Parte: {event.data.section}</p>}
          {event.data?.eta && <p className="text-small text-muted">Tiempo estimado: {event.data.eta}</p>}
          {link && (
            <a href={link} target="_blank" rel="noreferrer" className="inline-flex min-h-control w-fit items-center gap-1.5 underline underline-offset-4">
              Abrir el enlace <ArrowSquareOutIcon size={18} aria-label="(se abre aparte)" />
            </a>
          )}
          <Quote to={event.reply_to} context={context} />
        </div>
      )}
      {card && (
        <div className="pb-2 pl-8">
          <Button icon={CheckIcon} onClick={() => void readCards([card])}>
            Marcar como leído
          </Button>
        </div>
      )}
    </div>
  );
}

function PastQuestion({ event }: { event: ChatEvent }) {
  const { options = [], context, example, urgent = false } = event.data ?? {};
  return (
    <div className="grid gap-1">
      <QuestionText question={event.text ?? ''} urgent={urgent} />
      <QuestionContext context={context} example={example} />
      {options.length > 0 && (
        <Disclosure label="Ver las opciones">
          <ul className="grid gap-1 pb-2">
            {options.map((option) => (
              <li key={option.label}>
                {option.label}
                {option.recommended && <span className="text-small text-muted"> (recomendada)</span>}
                {option.detail && <span className="block text-small text-muted">{option.detail}</span>}
              </li>
            ))}
          </ul>
        </Disclosure>
      )}
    </div>
  );
}

function AgentNote({ icon, tone, title, at, children }: { icon: Icon; tone: 'danger' | 'warning' | 'success'; title: string; at: string; children: ReactNode }) {
  return (
    <FromAgent>
      <div className="flex items-center justify-between gap-3">
        <Tag icon={icon} tone={tone}>
          {title}
        </Tag>
        <Hour at={at} />
      </div>
      {children}
    </FromAgent>
  );
}

export const EventRow = memo(function EventRow({ event, context }: { event: ChatEvent; context: EventContext }) {
  const text = event.text ?? '';
  switch (event.kind) {
    case 'message':
      if (event.author === 'person') {
        return (
          <FromPerson
            below={
              <>
                <Hour at={event.at} />
                <Delivery event={event} context={context} />
              </>
            }
          >
            <Quote to={event.reply_to} context={context} />
            <PersonBody kind="message" title={null} text={text} />
          </FromPerson>
        );
      }
      return (
        <FromAgent>
          <Quote to={event.reply_to} context={context} />
          <LongText text={text} />
          <div className="-mt-1 flex items-center gap-2">
            <Hour at={event.at} />
            {!context.archived && (
              <button
                type="button"
                onClick={() => context.onReply(event)}
                className="flex min-h-control items-center gap-1.5 rounded-md px-3 text-small font-medium text-muted hover:bg-raised hover:text-text"
              >
                <ArrowBendUpLeftIcon size={16} weight="bold" aria-hidden />
                Contestar
              </button>
            )}
          </div>
        </FromAgent>
      );
    case 'task':
      return (
        <FromPerson
          below={
            <>
              <Hour at={event.at} />
              <Delivery event={event} context={context} />
            </>
          }
        >
          <PersonBody kind="task" title={event.title} text={event.text} />
        </FromPerson>
      );
    case 'answer':
      return (
        <FromPerson
          below={
            <>
              <Hour at={event.at} />
              <Tag icon={CheckIcon}>Respuesta</Tag>
            </>
          }
        >
          <Quote to={event.reply_to} context={context} />
          <LongText text={text} />
        </FromPerson>
      );
    case 'question': {
      const decision = context.archived ? undefined : context.decisions.get(event.data?.decision_id ?? -1);
      const waiting = decision && decision.answer === null && !decision.applied_at;
      return (
        <div className={cx('max-w-[44rem] rounded-lg border bg-surface p-4', waiting ? 'border-action' : 'border-hairline')}>
          <div className="mb-2 flex items-center justify-between gap-3">
            <Tag icon={QuestionIcon} tone={waiting ? 'action' : 'normal'}>
              {waiting ? 'Espera su respuesta' : 'Pregunta'}
            </Tag>
            <Hour at={event.at} />
          </div>
          {decision ? <Question decision={decision} /> : <PastQuestion event={event} />}
        </div>
      );
    }
    case 'applied':
      return (
        <AgentNote icon={event.data?.closed ? XCircleIcon : CheckCircleIcon} tone={event.data?.closed ? 'warning' : 'success'} title={event.data?.closed ? 'Cerró la pregunta' : 'Aplicó su respuesta'} at={event.at}>
          <Quote to={event.reply_to} context={context} />
          <LongText text={text} />
        </AgentNote>
      );
    case 'task_declined':
      return (
        <AgentNote icon={XCircleIcon} tone="danger" title="No puede hacer la tarea" at={event.at}>
          <Quote to={event.reply_to} context={context} />
          <LongText text={text} />
        </AgentNote>
      );
    case 'blocked':
      return (
        <AgentNote icon={HandPalmIcon} tone="warning" title="Bloqueado" at={event.at}>
          <LongText text={text} />
        </AgentNote>
      );
    case 'test_killed':
      return (
        <AgentNote icon={ScissorsIcon} tone="danger" title="Prueba cortada" at={event.at}>
          <p className="font-semibold">{event.title}</p>
          <LongText text={text} />
        </AgentNote>
      );
    default:
      return <Line event={event} context={context} />;
  }
});

/** Lo que todavía no llegó al servidor. */
export function OutgoingRow({ item, onEdit }: { item: Outgoing; onEdit: () => void }) {
  return (
    <FromPerson
      faded={item.state !== 'sending' && item.state !== 'sent'}
      below={
        item.state === 'failed' ? (
          <>
            <Tag icon={WarningCircleIcon} tone="danger">
              No se envió. {item.error}
            </Tag>
            <span className="flex gap-2">
              <Button look="quiet" className="px-3" onClick={onEdit}>
                Corregir
              </Button>
              <Button className="px-3" onClick={() => retry(item.client_id)}>
                Reintentar
              </Button>
            </span>
          </>
        ) : item.state === 'waiting' ? (
          <>
            <Tag icon={WifiSlashIcon} tone="warning">
              Sin enviar. Sale solo al volver la conexión.
            </Tag>
            <Button look="quiet" className="px-3" onClick={() => discard(item.client_id)}>
              Descartar
            </Button>
          </>
        ) : (
          <Tag icon={ClockIcon}>Enviando…</Tag>
        )
      }
    >
      <PersonBody kind={item.kind} title={item.title} text={item.text} />
    </FromPerson>
  );
}
