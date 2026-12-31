import type { ReactNode } from 'react';
import { useEffect, useRef, useState } from 'react';
import { chatPath, readCards, readChat } from '../lib/actions';
import { messageOf } from '../lib/api';
import { ago, plural, safeUrl, shortWhen } from '../lib/format';
import { enqueue } from '../lib/outbox';
import type { Pending } from '../lib/pending';
import { isOpen, pendingOf } from '../lib/pending';
import { Link, go } from '../lib/router';
import { toast, toastError } from '../lib/toast';
import type { Board, Card, Id } from '../lib/types';
import { Button, buttonClass } from '../ui/Button';
import { cx } from '../ui/cx';
import { ArrowBendUpLeftIcon, ArrowSquareOutIcon, CaretDownIcon, CheckIcon, PaperPlaneRightIcon, ScissorsIcon, WarningIcon, WarningOctagonIcon } from '../ui/icons';
import { Empty, GrowingText, LongText, Tag } from '../ui/parts';
import { useDraft } from '../lib/drafts';
import { ConnectHelp } from './Chats';
import { Overview } from './Overview';
import { Question } from './Question';
import { Screen } from './Shell';
import { Who } from './Who';

type Group = 'urgent' | 'question' | 'killed' | 'card' | 'messages';
const GROUPS: { id: Group; title: string }[] = [
  { id: 'urgent', title: 'Urgente' },
  { id: 'question', title: 'Preguntas' },
  { id: 'killed', title: 'Pruebas cortadas' },
  { id: 'card', title: 'Importante' },
  { id: 'messages', title: 'Mensajes' },
];
const groupOf = (p: Pending): Group => (p.type === 'question' && p.decision.urgent ? 'urgent' : p.type);

/** Respondidas hace poco: siguen en su lugar, para ver qué se envió y poder cambiarlo. */
const RECENT = 10 * 60_000;
const answered = new Map<Id, number>();
/** La que la persona abrió a mano, si no es la primera. */
let chosen: string | null = null;

const box = 'appear rounded-lg border bg-surface p-4';

function Shut({ board, item, onOpen }: { board: Board; item: Extract<Pending, { type: 'question' }>; onOpen: () => void }) {
  const { decision, station } = item;
  const best = decision.options.find((o) => o.recommended);
  return (
    <button type="button" aria-expanded={false} onClick={onOpen} className={cx(box, 'grid w-full gap-3 border-border text-left hover:bg-raised')}>
      <Who board={board} station={station} lit after={<Since at={decision.created_at} />} />
      <span className="flex items-end gap-3">
        <span className="min-w-0 flex-1">
          <span className="line-clamp-4 font-bold">{decision.question}</span>
          {best && <span className="text-small text-muted">Recomienda: {best.label}</span>}
        </span>
        <span className="flex shrink-0 items-center gap-1 text-small font-semibold">
          Responder
          <CaretDownIcon size={16} weight="bold" aria-hidden />
        </span>
      </span>
    </button>
  );
}

function Since({ at }: { at: string | null }) {
  if (!at) return null;
  return (
    <time dateTime={at} title={ago(at)} className="tnum shrink-0 text-small text-muted">
      {shortWhen(at)}
    </time>
  );
}

const ChatLink = ({ to, children = 'Abrir el chat' }: { to: string; children?: ReactNode }) => (
  <Link href={to} className={buttonClass('quiet', 'max-md:px-3')}>
    {children}
  </Link>
);

function OpenQuestion({ board, item, onAnswered }: { board: Board; item: Extract<Pending, { type: 'question' }>; onAnswered: () => void }) {
  const { decision, station } = item;
  const waiting = isOpen(decision);
  return (
    <article className={cx(box, 'grid gap-4', waiting ? 'border-action' : 'border-hairline')}>
      <Link href={chatPath(station.id, decision.event_id)} className="-m-2 rounded-md p-2 hover:bg-raised">
        <Who board={board} station={station} lit={waiting} after={<Since at={decision.created_at} />} />
      </Link>
      <Question grouped decision={decision} onAnswered={onAnswered} />
    </article>
  );
}

function ImportantCard({ board, item }: { board: Board; item: Extract<Pending, { type: 'card' | 'killed' }> }) {
  const { card, station } = item;
  const [busy, setBusy] = useState(false);
  const link = safeUrl(card.ref);
  return (
    <article className={cx(box, 'grid gap-3 border-border')}>
      <Who board={board} station={station} lit after={<Since at={card.updated_at} />} />
      <div>
        {card.killed ? (
          <Tag icon={ScissorsIcon} tone="danger">
            Prueba cortada
          </Tag>
        ) : (
          <Tag icon={WarningIcon} tone="warning">
            {card.col === 'done' ? 'Importante · Terminado' : card.col === 'doing' ? 'Importante · En marcha' : 'Importante · Por hacer'}
          </Tag>
        )}
        <p className="font-bold">{card.title}</p>
        {card.summary && <LongText text={card.summary} />}
        {link && (
          <a href={link} target="_blank" rel="noreferrer" className="inline-flex min-h-control items-center gap-1.5 underline underline-offset-4">
            Abrir el enlace <ArrowSquareOutIcon size={18} aria-label="(se abre aparte)" />
          </a>
        )}
      </div>
      <div className="flex flex-wrap justify-end gap-2">
        <ChatLink to={chatPath(station.id, card.event_id)} />
        <Button
          icon={CheckIcon}
          busy={busy}
          onClick={() => {
            setBusy(true);
            void readCards([card]).finally(() => setBusy(false));
          }}
        >
          Marcar como leído
        </Button>
      </div>
    </article>
  );
}

function Messages({ board, item }: { board: Board; item: Extract<Pending, { type: 'messages' }> }) {
  const { station, messages } = item;
  const [writing, setWriting] = useState(false);
  const [text, setText] = useDraft<string>(`respuesta:${station.id}`, '');
  const [busy, setBusy] = useState(false);
  const last = messages.at(-1);
  if (!last) return null;
  const open = writing || text !== '';

  const read = async (say: string): Promise<void> => {
    setBusy(true);
    try {
      await readChat(station.id, last.id);
      toast(say, [{ label: 'Ver', run: () => go(chatPath(station.id, last.id)) }]);
    } catch (error) {
      toastError(`No se marcó como leído. ${messageOf(error)}`);
    } finally {
      setBusy(false);
    }
  };
  const reply = (): void => {
    if (!text.trim()) return;
    enqueue({ chat_id: station.id, kind: 'message', title: null, text: text.trim(), reply_to: last.id });
    setText(null);
    setWriting(false);
    void read(`Respuesta guardada en el chat de ${station.section}.`);
  };

  return (
    <article className={cx(box, 'grid gap-3 border-border')}>
      <Who board={board} station={station} lit after={<Since at={messages[0]?.at ?? null} />} />
      <ul className="grid gap-3">
        {messages.map((message) => (
          <li key={message.id}>
            {message.reply_to !== null && (
              <Tag icon={ArrowBendUpLeftIcon}>Le contestó</Tag>
            )}
            <LongText text={message.text} />
          </li>
        ))}
      </ul>
      {open && (
        <form
          className="grid gap-3"
          onSubmit={(event) => {
            event.preventDefault();
            reply();
          }}
        >
          <GrowingText
            aria-label={`Contestar a ${station.section}`}
            placeholder="Escriba su mensaje"
            autoFocus={writing}
            value={text}
            onChange={(event) => setText(event.target.value || null)}
          />
          <div className="flex flex-wrap justify-end gap-3">
            <Button
              look="quiet"
              onClick={() => {
                setText(null);
                setWriting(false);
              }}
            >
              Cancelar
            </Button>
            <Button type="submit" look="primary" icon={PaperPlaneRightIcon} disabled={!text.trim()}>
              Enviar mensaje
            </Button>
          </div>
        </form>
      )}
      {/* Los tres botones entran en un renglón de 360 px. */}
      {!open && (
        <div className="flex flex-wrap justify-end gap-2 max-md:[&_svg]:hidden">
          <ChatLink to={chatPath(station.id, messages[0]?.id)}>Ver chat</ChatLink>
          <Button icon={CheckIcon} busy={busy} onClick={() => void read(`Leído. Quedó en el chat de ${station.section}.`)}>
            Leído
          </Button>
          <Button icon={ArrowBendUpLeftIcon} onClick={() => setWriting(true)}>
            Contestar
          </Button>
        </div>
      )}
    </article>
  );
}

export function ForYou({ board }: { board: Board }) {
  const [, redraw] = useState(0);
  useEffect(() => {
    for (const [id, at] of answered) if (Date.now() - at > RECENT) answered.delete(id);
  }, []);
  const items = pendingOf(board, new Set(answered.keys()));
  const waiting = items.filter((p) => p.type !== 'question' || isOpen(p.decision)).length;
  const firstQuestion = items.find((p) => p.type === 'question' && isOpen(p.decision))?.key;
  // Si la que se abrió a mano ya no está, vuelve a abrirse la primera.
  const openKey = items.some((p) => p.key === chosen && p.type === 'question' && isOpen(p.decision)) ? chosen : firstQuestion;
  const important = items.filter((p) => p.type === 'card').map((p) => p.card);
  const opened = useRef<HTMLDivElement>(null);

  const draw = (item: Pending): ReactNode => {
    switch (item.type) {
      case 'question':
        if (isOpen(item.decision) && item.key !== openKey) {
          return (
            <Shut
              board={board}
              item={item}
              onOpen={() => {
                chosen = item.key;
                redraw((n) => n + 1);
                requestAnimationFrame(() => opened.current?.scrollIntoView({ block: 'nearest', behavior: 'smooth' }));
              }}
            />
          );
        }
        return (
          <div ref={item.key === openKey ? opened : undefined}>
            <OpenQuestion board={board} item={item} onAnswered={() => answered.set(item.decision.id, Date.now())} />
          </div>
        );
      case 'killed':
      case 'card':
        return <ImportantCard board={board} item={item} />;
      case 'messages':
        return <Messages board={board} item={item} />;
    }
  };

  return (
    <Screen title="Para usted" wide>
      <div className="xl:grid xl:grid-cols-[minmax(0,46rem)_20rem] xl:gap-10">
        <div className="grid max-w-[46rem] content-start gap-8">
          {board.stations.length === 0 && (
            <Empty title="Todavía no hay agentes">
              <ConnectHelp />
            </Empty>
          )}
          {waiting === 0 && board.stations.length > 0 && (
            <Empty
              title="Nada lo espera ahora"
              action={
                <Link href="/chats" className={buttonClass('plain')}>
                  Ver los chats
                </Link>
              }
            />
          )}
          {GROUPS.map(({ id, title }) => {
            const own = items.filter((p) => groupOf(p) === id);
            if (!own.length) return null;
            return (
              <section key={id} aria-labelledby={`g-${id}`} className="grid gap-3">
                <div className="flex min-h-8 items-center gap-2">
                  {id === 'urgent' && <WarningOctagonIcon size={20} weight="fill" aria-hidden className="text-danger" />}
                  <h2 id={`g-${id}`} className="text-title font-bold">
                    {title}
                  </h2>
                  <span className="tnum text-muted" aria-label={plural(own.length, 'pendiente', 'pendientes')}>
                    {own.length}
                  </span>
                  {id === 'card' && important.length > 1 && <ReadAll cards={important} className="-mr-3 ml-auto" />}
                </div>
                {own.map((item) => (
                  <div key={item.key}>{draw(item)}</div>
                ))}
              </section>
            );
          })}
        </div>
        <Overview board={board} />
      </div>
    </Screen>
  );
}

export function ReadAll({ cards, className }: { cards: Card[]; className?: string }) {
  const [busy, setBusy] = useState(false);
  return (
    <Button
      look="quiet"
      className={cx('px-3 text-small', className)}
      busy={busy}
      onClick={() => {
        setBusy(true);
        void readCards(cards).finally(() => setBusy(false));
      }}
    >
      Marcar todo como leído
    </Button>
  );
}
