import { clsx } from 'clsx';
import { Check, Siren, Star } from 'lucide-react';
import { type ReactNode, useEffect, useRef, useState } from 'react';
import { Button } from '../components/Button';
import { Checkbox } from '../components/Checkbox';
import { EmptyState, ErrorNotice } from '../components/Notice';
import { StatusTag } from '../components/Status';
import { TextArea } from '../components/TextField';
import { toast } from '../components/Toast';
import { useAnswerDecision, useDeleteDecision } from '../lib/api';
import { timeAgo, toolName } from '../lib/format';
import { matchesFilter, type Board, type Decision, type Filter, type Station } from '../lib/types';

export type DecisionsProps = { board: Board; filter: Filter };

// Copia de la pregunta: si cambia en el servidor mientras la persona escribe, no se pierde nada.
type Snapshot = { d: Decision; station: Station };
// `chosen`: casillas marcadas en las preguntas múltiples.
type Draft = Snapshot & { text: string; chosen?: string[] };
type Attempt = Snapshot & { sending?: string; error?: string };

const DRAFTS = 'coord:borradores';
const MAX_ANSWER = 2000;

const isMultiple = (d: Decision) => !!d.multiple && d.options.length > 0;

/** La respuesta múltiple es texto: las opciones, una por renglón, y al final lo escrito. */
function composeAnswer(d: Decision, chosen: string[], text: string) {
  const labels = d.options.map((o) => o.label).filter((label) => chosen.includes(label));
  return [...labels, text.trim()].filter(Boolean).join('\n');
}

function parseAnswer(d: Decision) {
  const rest = d.answer?.split('\n') ?? [];
  const chosen: string[] = [];
  for (const { label } of d.options) {
    const at = rest.indexOf(label);
    if (at < 0) continue;
    chosen.push(label);
    rest.splice(at, 1);
  }
  return { chosen, text: rest.join('\n') };
}

function readDrafts(): Record<number, Draft> {
  try {
    return JSON.parse(sessionStorage.getItem(DRAFTS) ?? '{}');
  } catch {
    return {};
  }
}

const groups = [
  { title: 'Por responder', hint: null },
  { title: 'Respondidas', hint: 'Esperan que el agente las aplique. Puede cambiarlas hasta entonces.' },
  { title: 'Aplicadas', hint: null },
];
const groupOf = (d: Decision) => (d.applied_at ? 2 : d.answered_at ? 1 : 0);
const wrap = '[overflow-wrap:anywhere]';

export function Decisions({ board, filter }: DecisionsProps) {
  const answer = useAnswerDecision();
  const remove = useDeleteDecision();
  const [drafts, setDrafts] = useState(readDrafts);
  const [attempts, setAttempts] = useState<Record<number, Attempt>>({});
  const [writing, setWriting] = useState<Record<number, boolean>>({});
  const inFlight = useRef(new Set<number>());

  // El enlace del tablero es #decision-<id> y la tarjeta se monta después de cargar la página.
  useEffect(() => {
    const show = () => {
      if (!location.hash.startsWith('#decision-')) return;
      const card = document.getElementById(location.hash.slice(1));
      if (!card) return;
      // La cabecera queda fija arriba y taparía el comienzo de la tarjeta.
      card.style.scrollMarginTop = `${(document.querySelector('header')?.offsetHeight ?? 0) + 8}px`;
      card.scrollIntoView();
      card.focus({ preventScroll: true });
    };
    show();
    addEventListener('hashchange', show);
    return () => removeEventListener('hashchange', show);
  }, []);

  // Se guarda al momento, no en un efecto: la pantalla puede cerrarse mientras se envía.
  const saveDraft = (id: number, draft: Draft | null) => {
    const all = readDrafts();
    // En las múltiples, «nada marcado» también es un cambio que se guarda.
    if (draft && (draft.chosen || draft.text)) all[id] = draft;
    else delete all[id];
    try {
      sessionStorage.setItem(DRAFTS, JSON.stringify(all));
    } catch { /* sin almacenamiento, el borrador dura lo que la pantalla */ }
    setDrafts(all);
  };

  const forget = (id: number) =>
    setAttempts(({ [id]: _, ...rest }) => rest);

  const run = async ({ d, station }: Snapshot, sending: string, action: () => Promise<unknown>) => {
    if (inFlight.current.has(d.id)) return false;
    inFlight.current.add(d.id);
    const elementId = `decision-${d.id}`;
    const hadFocus = !!document.getElementById(elementId)?.contains(document.activeElement);
    setAttempts((all) => ({ ...all, [d.id]: { d, station, sending } }));
    let ok = false;
    try {
      await action();
      forget(d.id);
      ok = true;
    } catch (error) {
      setAttempts((all) => ({ ...all, [d.id]: { d, station, error: (error as Error).message } }));
    }
    inFlight.current.delete(d.id);
    // El botón deshabilitado suelta el foco: vuelve a la tarjeta, esté donde haya quedado.
    requestAnimationFrame(() => {
      if (hadFocus && document.activeElement === document.body) {
        document.getElementById(elementId)?.focus({ preventScroll: true });
      }
    });
    return ok;
  };

  const send = async (entry: Snapshot, text: string, written: boolean) => {
    const { id } = entry.d;
    if (text !== entry.d.answer) {
      const ok = await run(entry, text, () => answer.mutateAsync({ id, answer: text }));
      if (!ok) return;
      toast.success('Respuesta guardada', { id: 'respuesta', duration: 2500 });
    }
    if (written) {
      saveDraft(id, null);
      setWriting(({ [id]: _, ...rest }) => rest);
    }
  };

  const present = new Set(board.decisions.map((d) => d.id));
  const stations = new Map(board.stations.map((s) => [s.id, s]));
  const entries = board.decisions.flatMap((d) => {
    const station = stations.get(d.station_id);
    return station ? [{ d, station, gone: false }] : [];
  });
  // Las que ya no están pero tienen algo escrito o un error se siguen mostrando.
  const kept: Record<number, Snapshot> = { ...drafts, ...Object.fromEntries(Object.entries(attempts).filter(([, a]) => a.error)) };
  for (const { d, station } of Object.values(kept)) {
    const saved = drafts[d.id];
    const nothing = saved?.chosen && !composeAnswer(d, saved.chosen, saved.text) && !attempts[d.id]?.error;
    if (!present.has(d.id) && !nothing) entries.push({ d: { ...d, answer: null, answered_at: null, applied_at: null }, station, gone: true });
  }

  const shown = entries.filter((e) => matchesFilter(e.station, filter));
  // En lo que espera respuesta, primero los proyectos con algo urgente.
  const urgent = new Set(shown.filter((e) => e.d.urgent && groupOf(e.d) === 0).map((e) => e.station.project));
  const rank = (e: (typeof shown)[number]) => (groupOf(e.d) === 0 && urgent.has(e.station.project) ? 0 : 1);
  const visible = shown
    .sort((a, b) =>
      groupOf(a.d) - groupOf(b.d)
      || rank(a) - rank(b)
      || a.station.project.localeCompare(b.station.project, 'es')
      || Number(b.d.urgent) - Number(a.d.urgent)
      || a.d.created_at.localeCompare(b.d.created_at)
      || a.d.id - b.d.id);
  const count = (group: number) => visible.filter((e) => !e.gone && groupOf(e.d) === group).length;

  // Lista plana: al pasar de grupo, React mueve la misma tarjeta y conserva el foco y el cursor.
  const rows: ReactNode[] = [];
  if (!visible.some((e) => groupOf(e.d) === 0)) {
    rows.push(<EmptyState key="empty">No tiene preguntas por responder.</EmptyState>);
  }
  let lastGroup = -1;
  let lastProject = '';
  for (const entry of visible) {
    const { d, station, gone } = entry;
    const group = groupOf(d);
    if (group !== lastGroup) {
      rows.push(
        <div key={`g${group}`} className={clsx(rows.length > 0 && 'mt-4')}>
          <h2 className="text-xl font-semibold">{groups[group]!.title} <span className="tabular-nums">({count(group)})</span></h2>
          {groups[group]!.hint && <p className="text-muted">{groups[group]!.hint}</p>}
        </div>,
      );
      lastProject = '';
    }
    if (station.project !== lastProject) {
      rows.push(<h3 key={`p${group}-${station.project}`} className={clsx('mt-2 text-base font-semibold text-muted', wrap)}>{station.project}</h3>);
    }
    lastGroup = group;
    lastProject = station.project;

    const attempt = attempts[d.id];
    const sending = attempt?.sending;
    const saved = drafts[d.id];
    const draft = saved?.text ?? '';
    const multiple = isMultiple(d);
    const options = gone || group === 2 ? [] : d.options;
    const fieldOpen = !multiple && group !== 2 && (writing[d.id] || draft !== '' || (!gone && d.options.length === 0));
    const base = parseAnswer(d);
    const chosen = saved?.chosen ?? base.chosen;
    const text = saved ? saved.text : base.text;
    const composed = composeAnswer(d, chosen, text);
    const tooLong = composed.length > MAX_ANSWER;
    const unsent = !multiple ? draft : saved ? composeAnswer(d, saved.chosen ?? [], saved.text) : '';
    // Si queda igual a lo ya respondido no hay borrador y se ve lo del servidor.
    const edit = (nextChosen: string[], nextText: string) => {
      const same = nextText === base.text && composeAnswer(d, nextChosen, '') === composeAnswer(d, base.chosen, '');
      saveDraft(d.id, same ? null : { d, station, chosen: nextChosen, text: nextText });
    };
    const discard = () => {
      saveDraft(d.id, null);
      forget(d.id);
    };

    rows.push(
      <article
        key={d.id}
        id={`decision-${d.id}`}
        tabIndex={-1}
        aria-labelledby={`decision-${d.id}-title`}
        className="grid grid-cols-1 gap-3 rounded-md border border-hairline bg-surface p-3 lg:grid-cols-2 lg:gap-6"
      >
        <div className="flex min-w-0 flex-col gap-3">
        <div className="flex flex-wrap items-center gap-x-2 gap-y-1 text-xs text-muted">
          {d.urgent && group === 0 && <StatusTag tone="accent" icon={Siren} label="Urgente" />}
          <span className={wrap}>{station.section} · {toolName(station.tool)}</span>
          <span>Preguntó {timeAgo(d.created_at, board.now)}</span>
        </div>
        <h4 id={`decision-${d.id}-title`} className={clsx('text-base font-semibold', wrap)}>{d.question}</h4>
        {d.context && <p className={clsx('whitespace-pre-wrap', wrap)}>{d.context}</p>}
        {d.example && group !== 2 && (
          <div>
            <p className="text-xs font-medium text-muted">Ejemplo</p>
            <p className={clsx('font-mono text-data whitespace-pre-wrap', wrap)}>{d.example}</p>
          </div>
        )}

        </div>

        <div className="flex min-w-0 flex-col gap-3">
        {group > 0 && (
          <p className={clsx('flex gap-2 whitespace-pre-wrap', wrap)}>
            {d.answer !== null && <Check aria-hidden className="h-[1lh] w-4 shrink-0 text-ok" />}
            <span>{d.answer !== null ? <><strong>Su respuesta:</strong> {d.answer}</> : 'Se cerró sin su respuesta.'}</span>
          </p>
        )}
        {group === 2 && d.result && <p className={clsx('whitespace-pre-wrap', wrap)}><strong>El agente:</strong> {d.result}</p>}

        {gone && <ErrorNotice error={attempt?.error ?? 'Esta pregunta cambió o ya no está. Su texto sigue aquí para que lo copie.'} />}
        {!gone && attempt?.error && <ErrorNotice error={attempt.error} />}

        {!multiple && options.length > 0 && (
          <div className="flex flex-col gap-2" role="group" aria-label="Opciones">
            <p className="text-xs text-muted">{group === 0 ? 'Toque una opción para responder.' : 'Toque otra opción para cambiar su respuesta.'}</p>
            {options.map((option, index) => {
              const chosen = d.answer === option.label;
              return (
                <Button
                  key={index}
                  aria-pressed={chosen}
                  busy={sending === option.label}
                  disabled={sending !== undefined}
                  className={clsx(
                    'w-full',
                    group === 0 && option.recommended && '!border-accent !bg-[color-mix(in_oklab,var(--color-surface),var(--color-accent)_12%)] enabled:hover:!bg-[color-mix(in_oklab,var(--color-surface),var(--color-accent)_20%)]',
                    chosen && 'border-2 !border-ink',
                  )}
                  onClick={() => void send(entry, option.label, false)}
                >
                  <span className={clsx('flex min-w-0 flex-1 flex-col items-start gap-1 py-1 text-left', wrap)}>
                    <span className="font-semibold">{option.label}</span>
                    {option.detail && <span className="font-normal">{option.detail}</span>}
                    {(option.recommended || chosen) && (
                      <span className="flex flex-wrap gap-x-3 text-xs">
                        {chosen && <span className="inline-flex items-center gap-1"><Check aria-hidden className="size-3.5" />Elegida</span>}
                        {option.recommended && <span className="inline-flex items-center gap-1"><Star aria-hidden className="size-3.5" />Recomendada</span>}
                      </span>
                    )}
                  </span>
                </Button>
              );
            })}
          </div>
        )}

        {multiple && options.length > 0 && (
          <div className="flex flex-col gap-2" role="group" aria-label="Opciones">
            <p className="text-xs text-muted">Puede elegir varias.</p>
            {options.map((option, index) => (
              <Checkbox
                key={index}
                checked={chosen.includes(option.label)}
                disabled={sending !== undefined}
                className={clsx(group === 0 && option.recommended && '!border-accent !bg-[color-mix(in_oklab,var(--color-surface),var(--color-accent)_12%)] enabled:hover:!bg-[color-mix(in_oklab,var(--color-surface),var(--color-accent)_20%)]')}
                onCheckedChange={(on) => edit(on ? [...chosen, option.label] : chosen.filter((label) => label !== option.label), text)}
              >
                <span className="font-semibold">{option.label}</span>
                {option.detail && <span>{option.detail}</span>}
                {option.recommended && <span className="inline-flex items-center gap-1 text-xs font-medium"><Star aria-hidden className="size-3.5" />Recomendada</span>}
              </Checkbox>
            ))}
          </div>
        )}

        {multiple && !gone && group !== 2 && (
          <form
            className="flex flex-col gap-2"
            onSubmit={(event) => {
              event.preventDefault();
              if (composed && composed !== d.answer && !tooLong) void send(entry, composed, true);
            }}
          >
            <TextArea
              label="Agregar algo con sus palabras (opcional)"
              value={text}
              maxLength={MAX_ANSWER}
              error={tooLong ? `La respuesta pasa de ${MAX_ANSWER} caracteres. Acorte lo escrito o marque menos opciones.` : undefined}
              readOnly={sending !== undefined}
              onChange={(event) => edit(chosen, event.target.value)}
            />
            <Button type="submit" variant="primary" busy={sending === composed} disabled={sending !== undefined || !composed || composed === d.answer || tooLong} className="self-start">
              Enviar respuesta
            </Button>
          </form>
        )}
        {multiple && gone && unsent && <TextArea label="Lo que marcó y escribió" value={unsent} readOnly />}

        {fieldOpen && (
          <form
            className="flex flex-col gap-2"
            onSubmit={(event) => {
              event.preventDefault();
              if (draft.trim()) void send(entry, draft.trim(), true);
            }}
          >
            <TextArea
              label="Su respuesta con sus palabras"
              value={draft}
              maxLength={2000}
              readOnly={sending !== undefined}
              autoFocus={writing[d.id] && draft === ''}
              onChange={(event) => {
                saveDraft(d.id, { d, station, text: event.target.value });
                // Con el campo vacío sigue abierto.
                setWriting((all) => ({ ...all, [d.id]: true }));
              }}
            />
            {!gone && (
              <Button type="submit" variant="primary" busy={sending === draft.trim()} disabled={sending !== undefined || !draft.trim()} className="self-start">
                Enviar respuesta
              </Button>
            )}
          </form>
        )}
        {!multiple && !fieldOpen && !gone && group !== 2 && (
          <Button variant="ghost" className="self-start" onClick={() => setWriting((all) => ({ ...all, [d.id]: true }))}>
            Responder con sus palabras
          </Button>
        )}

        {group === 2 && unsent && <p className={clsx('whitespace-pre-wrap text-muted', wrap)}>Lo que escribió y no se envió: {unsent}</p>}
        {(gone || (group === 2 && unsent)) && <Button className="self-start" onClick={discard}>Descartar lo escrito</Button>}
        {group === 2 && (
          <Button
            className="self-start"
            busy={sending !== undefined}
            onClick={() => void run(entry, 'read', () => remove.mutateAsync(d.id)).then((ok) => { if (ok) saveDraft(d.id, null); })}
          >
            Leído
          </Button>
        )}
        {sending !== undefined && <p role="status" className="text-muted">Guardando…</p>}
        </div>
      </article>,
    );
  }

  return <div className="flex w-full flex-col gap-2">{rows}</div>;
}
