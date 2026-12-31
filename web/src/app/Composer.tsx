import type { KeyboardEvent, Ref } from 'react';
import { useImperativeHandle, useRef } from 'react';
import { useBoardState } from '../lib/board';
import type { ChatDraft } from '../lib/drafts';
import { ago, letters, timeOf } from '../lib/format';
import { enqueue } from '../lib/outbox';
import type { Station } from '../lib/types';
import { MOUSE, useMedia } from '../lib/viewport';
import { cx } from '../ui/cx';
import { ChatTextIcon, EarIcon, HourglassIcon, ListChecksIcon, PaperPlaneRightIcon, XIcon } from '../ui/icons';
import { GrowingText, Segments } from '../ui/parts';

const MAX_TEXT = 4000;
const MAX_TITLE = 120;

/** Cuándo va a leer lo que se le escriba. Aquí irá también si está abierto y cómo revivirlo. */
function WhenRead({ station }: { station: Station }) {
  const { board } = useBoardState();
  const away = station.late || station.status === 'done' || station.status === 'idle';
  const Glyph = station.listening ? EarIcon : HourglassIcon;
  return (
    <p className="flex min-w-0 items-center gap-1.5 text-small text-muted">
      <Glyph size={16} weight="bold" aria-hidden className={cx('shrink-0', station.listening && 'text-success')} />
      <span>
        {station.listening
          ? 'Está escuchando: lo lee en segundos.'
          : away
            ? `Lo leerá cuando vuelva.${station.reported_at ? ` Reportó ${ago(station.reported_at)}.` : ''}`
            : `Lo leerá en su próximo reporte${board ? `, cerca de las ${timeOf(board.clock.next)}` : ''}.`}
      </span>
    </p>
  );
}

export interface ComposerHandle {
  focus: () => void;
}

interface ComposerProps {
  station: Station;
  draft: ChatDraft;
  setDraft: (next: ChatDraft | null) => void;
  onSend: () => void;
  ref?: Ref<ComposerHandle>;
}

export function Composer({ station, draft, setDraft, onSend, ref }: ComposerProps) {
  const mouse = useMedia(MOUSE);
  const box = useRef<HTMLFormElement>(null);
  const task = draft.mode === 'task';
  const title = draft.title.trim();
  const text = draft.text.trim();
  const over = Math.max(letters(text) - MAX_TEXT, 0);
  const ready = (task ? title !== '' && letters(title) <= MAX_TITLE : text !== '') && over === 0;

  useImperativeHandle(ref, () => ({
    focus: () => box.current?.querySelector<HTMLElement>('[data-first]')?.focus(),
  }));

  const send = (): void => {
    if (!ready) return;
    enqueue({
      chat_id: station.id,
      kind: draft.mode,
      title: task ? title : null,
      text: text || null,
      reply_to: task ? null : (draft.replyTo?.id ?? null),
    });
    setDraft(null);
    onSend();
  };
  // En el celular se dicta en varias frases: ahí Enter hace un renglón.
  const onKeyDown = (event: KeyboardEvent): void => {
    if (event.key !== 'Enter' || event.nativeEvent.isComposing) return;
    if (event.ctrlKey || event.metaKey || (mouse && !event.shiftKey)) {
      event.preventDefault();
      send();
    }
  };

  return (
    <div className="composer safe-x safe-bottom shrink-0 pt-1">
      <WhenRead station={station} />
      <form
        ref={box}
        onSubmit={(event) => {
          event.preventDefault();
          send();
        }}
        className="mt-1.5 mb-3 rounded-lg border border-border bg-surface focus-within:border-focus focus-within:ring-1 focus-within:ring-focus"
      >
        {draft.replyTo && !task && (
          <div className="flex items-center gap-2 border-b border-hairline pl-3 text-small">
            <p className="min-w-0 flex-1 truncate">
              <span className="font-semibold">Contesta a: </span>
              {draft.replyTo.excerpt}
            </p>
            <button
              type="button"
              aria-label="No contestar a ese mensaje"
              onClick={() => setDraft({ ...draft, replyTo: null })}
              className="grid size-control shrink-0 place-items-center rounded-md hover:bg-raised"
            >
              <XIcon size={18} aria-hidden />
            </button>
          </div>
        )}
        {task && (
          <input
            data-first
            aria-label="Título de la tarea"
            placeholder="¿Qué hay que hacer?"
            maxLength={MAX_TITLE}
            value={draft.title}
            onChange={(event) => setDraft({ ...draft, title: event.target.value })}
            className="block min-h-12 w-full border-b border-hairline bg-transparent px-3 font-bold placeholder:font-normal focus-visible:outline-none"
          />
        )}
        <GrowingText
          bare
          data-first={task ? undefined : true}
          aria-label={task ? 'Detalle de la tarea' : `Mensaje para ${station.section}`}
          placeholder={task ? 'Detalle (opcional)' : 'Escriba un mensaje'}
          value={draft.text}
          onChange={(event) => setDraft({ ...draft, text: event.target.value })}
          onKeyDown={onKeyDown}
        />
        {over > 0 && (
          <p role="alert" className="px-3 text-small font-medium text-danger">
            Le sobran {over} letras.
          </p>
        )}
        {/* Mensaje y Tarea: el tercer lugar queda para los comandos. */}
        <div className="flex items-center gap-2 p-1.5">
          <Segments
            name={`modo-${station.id}`}
            label="Qué quiere enviar"
            value={draft.mode}
            onChange={(mode) => setDraft({ ...draft, mode })}
            options={[
              { value: 'message', label: 'Mensaje', icon: ChatTextIcon },
              { value: 'task', label: 'Tarea', icon: ListChecksIcon },
            ]}
          />
          <span className="flex-1 text-right text-small text-muted max-md:hidden">{mouse && 'Enter envía'}</span>
          <button
            type="submit"
            aria-label={task ? 'Enviar tarea' : 'Enviar mensaje'}
            disabled={!ready}
            // Que tocar el botón no cierre el teclado.
            onMouseDown={(event) => event.preventDefault()}
            className="ml-auto inline-flex min-h-control items-center gap-2 rounded-md bg-action px-4 font-semibold text-on-action hover:brightness-110 disabled:bg-raised disabled:text-muted disabled:brightness-100"
          >
            <PaperPlaneRightIcon size={20} weight="fill" aria-hidden />
            Enviar
          </button>
        </div>
      </form>
    </div>
  );
}
