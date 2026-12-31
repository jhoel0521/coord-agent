import { useId, useRef, useState } from 'react';
import { api, ApiError, messageOf } from '../lib/api';
import { patchBoard, refreshBoard } from '../lib/board';
import type { AnswerDraft } from '../lib/drafts';
import { useDraft } from '../lib/drafts';
import { fullWhen, letters } from '../lib/format';
import type { Decision, Option } from '../lib/types';
import { Button } from '../ui/Button';
import { cx } from '../ui/cx';
import { CheckCircleIcon, CheckIcon, PaperPlaneRightIcon, StarIcon, WarningOctagonIcon } from '../ui/icons';
import { Disclosure, GrowingText, LongText, Notice, Tag } from '../ui/parts';

const MAX = 2000;
const NOTHING: AnswerDraft = { chosen: [], comment: '' };

const recommendedFirst = (options: Option[]): Option[] => [...options].sort((a, b) => Number(b.recommended) - Number(a.recommended));

/** La respuesta guarda una opción por renglón y debajo el comentario: aquí se vuelve a separar. */
export function splitAnswer(answer: string, options: Option[], multiple: boolean): AnswerDraft {
  const lines = answer.split('\n');
  const labels = new Set(options.map((o) => o.label));
  const chosen: string[] = [];
  while (lines[0] !== undefined && labels.has(lines[0]) && !chosen.includes(lines[0]) && (multiple || chosen.length === 0)) {
    chosen.push(lines[0]);
    lines.shift();
  }
  return { chosen, comment: lines.join('\n') };
}

function joinAnswer({ chosen, comment }: AnswerDraft, options: Option[]): string {
  return [...options.filter((o) => chosen.includes(o.label)).map((o) => o.label), comment.trim()].filter(Boolean).join('\n');
}

export function QuestionText({ question, urgent, multiple }: { question: string; urgent: boolean; multiple?: boolean }) {
  return (
    <div className="grid gap-1">
      {urgent && (
        <Tag icon={WarningOctagonIcon} tone="danger">
          Urgente
        </Tag>
      )}
      <p className="text-title font-bold whitespace-pre-wrap">{question}</p>
      {multiple && <p className="text-small text-muted">Puede elegir varias.</p>}
    </div>
  );
}

export function QuestionContext({ context, example }: { context?: string | null; example?: string | null }) {
  if (!context && !example) return null;
  return (
    <Disclosure label={context ? 'Ver el contexto' : 'Ver un ejemplo'}>
      <div className="grid gap-3 pb-2">
        {context && <p className="max-w-[68ch] whitespace-pre-wrap">{context}</p>}
        {example && (
          <p className="max-w-[68ch] whitespace-pre-wrap">
            <strong>Ejemplo: </strong>
            {example}
          </p>
        )}
      </div>
    </Disclosure>
  );
}

function OptionRow({ option, name, multiple, checked, onChange }: { option: Option; name: string; multiple: boolean; checked: boolean; onChange: () => void }) {
  return (
    <label
      className={cx(
        'flex min-h-control items-start gap-3 rounded-md border px-3 py-2 transition-colors duration-(--quick)',
        'has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-focus',
        checked ? 'border-action bg-action-soft ring-1 ring-action' : 'border-border bg-surface hover:bg-raised',
      )}
    >
      <input type={multiple ? 'checkbox' : 'radio'} name={name} checked={checked} onChange={onChange} className="sr-only" />
      <span
        aria-hidden
        className={cx(
          'mt-0.5 grid size-5 shrink-0 place-items-center border-2',
          multiple ? 'rounded-sm' : 'rounded-full',
          checked ? 'border-action bg-action text-on-action' : 'border-border',
        )}
      >
        {checked && <CheckIcon size={12} weight="bold" />}
      </span>
      <span className="min-w-0 flex-1">
        <span className="flex flex-wrap items-center gap-x-3">
          <span className="font-semibold">{option.label}</span>
          {option.recommended && (
            <Tag icon={StarIcon} tone={checked ? 'action' : 'normal'}>
              Recomendada
            </Tag>
          )}
        </span>
        {option.detail && <span className={cx('block', checked ? 'text-text' : 'text-muted')}>{option.detail}</span>}
      </span>
    </label>
  );
}

function AnswerForm({ decision, onDone, onCancel }: { decision: Decision; onDone: () => void; onCancel?: () => void }) {
  const before = decision.answer === null ? NOTHING : splitAnswer(decision.answer, decision.options, decision.multiple);
  // Lo ya respondido se copia una sola vez: no cambia mientras se edita.
  const [empty] = useState(before);
  const [draft, setDraft] = useDraft<AnswerDraft>(`pregunta:${decision.id}`, empty);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const id = useId();
  const options = recommendedFirst(decision.options);
  // Una opción que el agente ya no ofrece no cuenta.
  const chosen = draft.chosen.filter((label) => options.some((o) => o.label === label));
  const answer = joinAnswer({ ...draft, chosen }, options);
  const over = letters(answer) - MAX;

  const choose = (label: string): void => {
    if (!decision.multiple) setDraft({ ...draft, chosen: [label] });
    else setDraft({ ...draft, chosen: chosen.includes(label) ? chosen.filter((x) => x !== label) : [...chosen, label] });
  };

  const submit = async (): Promise<void> => {
    if (busy || !answer || over > 0) return;
    setBusy(true);
    setError(null);
    try {
      const saved = await api<Pick<Decision, 'answer' | 'answered_at'>>('POST', `/decisions/${decision.id}/answer`, { answer });
      onDone();
      setDraft(null);
      patchBoard((board) => ({ ...board, decisions: board.decisions.map((d) => (d.id === decision.id ? { ...d, ...saved } : d)) }));
    } catch (cause) {
      const offline = cause instanceof ApiError && cause.offline;
      setError(offline ? 'No se envió: no hay conexión. Su respuesta sigue guardada aquí.' : messageOf(cause));
    } finally {
      setBusy(false);
      void refreshBoard();
    }
  };

  return (
    <form
      className="grid gap-3"
      onSubmit={(event) => {
        event.preventDefault();
        void submit();
      }}
    >
      {options.length > 0 && (
        <fieldset className="grid gap-2">
          <legend className="sr-only">Opciones</legend>
          {options.map((option) => (
            <OptionRow
              key={option.label}
              option={option}
              name={id}
              multiple={decision.multiple}
              checked={chosen.includes(option.label)}
              onChange={() => choose(option.label)}
            />
          ))}
        </fieldset>
      )}
      <div className="grid gap-1.5">
        <label htmlFor={`${id}-c`} className="font-medium">
          {options.length ? 'Comentario (opcional)' : 'Su respuesta'}
        </label>
        <GrowingText
          id={`${id}-c`}
          value={draft.comment}
          onChange={(event) => setDraft({ ...draft, chosen, comment: event.target.value })}
          onKeyDown={(event) => {
            if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) void submit();
          }}
        />
      </div>
      {over > 0 && (
        <p role="alert" className="text-small font-medium text-danger">
          Le sobran {over} letras.
        </p>
      )}
      {error && (
        <Notice tone="danger" icon={WarningOctagonIcon}>
          {error}
        </Notice>
      )}
      <div className="flex flex-wrap justify-end gap-3">
        {onCancel && (
          <Button
            look="quiet"
            onClick={() => {
              setDraft(null);
              onCancel();
            }}
          >
            Dejar como estaba
          </Button>
        )}
        <Button type="submit" look="primary" icon={PaperPlaneRightIcon} busy={busy} disabled={!answer || over > 0} className="max-md:flex-1">
          {busy ? 'Enviando…' : 'Enviar respuesta'}
        </Button>
      </div>
    </form>
  );
}

/** Lo que la persona respondió, y lo que el agente hizo con eso. */
function Answered({ decision, fresh, onChange }: { decision: Decision; fresh: boolean; onChange: () => void }) {
  const { chosen, comment } = splitAnswer(decision.answer ?? '', decision.options, decision.multiple);
  return (
    <div className="grid gap-2">
      <Tag icon={CheckCircleIcon} tone="success">
        <span className={cx('inline-block', fresh && 'depart')}>
          Respondida{decision.answered_at ? ` ${fullWhen(decision.answered_at)}` : ''}
        </span>
      </Tag>
      <div className="rounded-md bg-raised px-3 py-2">
        {chosen.map((label) => (
          <p key={label} className="font-semibold">
            {label}
          </p>
        ))}
        {comment && <LongText text={comment} />}
      </div>
      {!decision.applied_at && (
        <div className="flex flex-wrap items-center justify-between gap-x-3">
          <p className="text-small text-muted">El agente todavía no la aplicó.</p>
          <Button look="quiet" className="-ml-3 px-3" onClick={onChange}>
            Cambiar respuesta
          </Button>
        </div>
      )}
    </div>
  );
}

/**
 * Una pregunta vigente. Se ve y funciona igual en «Para usted» y en el chat.
 * `grouped`: ya está bajo el título «Urgente», no hace falta repetirlo.
 */
export function Question({ decision, grouped = false, onAnswered }: { decision: Decision; grouped?: boolean; onAnswered?: () => void }) {
  const [editing, setEditing] = useState(false);
  const [fresh, setFresh] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const closed = decision.applied_at !== null;
  const showForm = !closed && (editing || decision.answer === null);
  return (
    <div ref={box} className="question grid gap-3">
      <div>
        <QuestionText question={decision.question} urgent={decision.urgent && !grouped && !closed && decision.answer === null} multiple={decision.multiple && showForm} />
        <QuestionContext context={decision.context} example={decision.example} />
      </div>
      {showForm ? (
        <AnswerForm
          key={decision.answer ?? ''}
          decision={decision}
          onDone={() => {
            setEditing(false);
            setFresh(true);
            onAnswered?.();
            // Sin el formulario la página se acorta: lo respondido tiene que seguir a la vista.
            requestAnimationFrame(() => (box.current?.closest('article') ?? box.current)?.scrollIntoView({ block: 'nearest' }));
          }}
          onCancel={decision.answer === null ? undefined : () => setEditing(false)}
        />
      ) : (
        decision.answer !== null && <Answered decision={decision} fresh={fresh} onChange={() => setEditing(true)} />
      )}
      {closed && decision.result && (
        <div>
          <p className="text-small font-medium text-muted">{decision.answer === null ? 'El agente la cerró' : 'Lo que hizo el agente'}</p>
          <LongText text={decision.result} />
        </div>
      )}
    </div>
  );
}
