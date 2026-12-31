import { Clock, ClockAlert, Zap } from 'lucide-react';
import { LongText } from '../components/LongText';
import { ProgressBar } from '../components/ProgressBar';
import { StationStatus, StatusTag } from '../components/Status';
import { formatTime, timeAgo, toolName } from '../lib/format';
import type { Host, Station } from '../lib/types';

/** "las 14:01", o "el 22 dic, 14:01" si fue otro día. */
export function when(iso: string, tz: string, now: string): string {
  const text = formatTime(iso, tz, now);
  return text.includes(',') ? `el ${text}` : `las ${text}`;
}

export function Agent({ station: s, host, tz, now }: { station: Station; host?: Host; tz: string; now: string }) {
  const meta = [
    s.section,
    toolName(s.tool),
    [s.provider, s.model].filter(Boolean).join(' / '),
    host?.name,
    s.branch && `rama ${s.branch}`,
    s.profile && `perfil ${s.profile}`,
  ].filter(Boolean);

  const Answers = s.listening ? Zap : Clock;
  const late = s.late ? s.reported_at : null;
  const reported = s.reported_at ? `Reportó ${timeAgo(s.reported_at, now)}` : 'Todavía no reportó';

  return (
    <li className="grid gap-x-6 gap-y-2 p-3 md:grid-cols-[minmax(0,1fr)_20rem] xl:grid-cols-[minmax(0,1fr)_24rem_14rem_8rem] xl:items-center">
      <div className="min-w-0 break-words">
        <p className="text-sm font-semibold">{s.goal}</p>
        <p className="text-xs text-muted">{meta.join(' · ')}</p>
        {s.note && <LongText className="text-xs">{s.note}</LongText>}
        {/* Un servidor anterior no dice quién escucha. */}
        {s.listening !== undefined && (
          <p className="flex gap-1 text-xs text-muted">
            <Answers aria-hidden className="h-[1lh] w-4 shrink-0" />
            {s.listening ? 'Recibe respuestas al momento' : 'Verá la respuesta en su próximo reporte o cuando usted le escriba'}
          </p>
        )}
      </div>
      <div className="self-center">
        <ProgressBar done={s.done} total={s.total} label={`Avance de ${s.section}: ${s.goal}`} />
      </div>
      <div className="flex flex-wrap items-center gap-2 md:col-span-2 xl:col-span-1 xl:flex-col xl:items-start">
        <StationStatus status={s.status} />
        {late && <StatusTag tone="warn" icon={ClockAlert} label={`Atrasado desde ${when(late, tz, now)}`} />}
        <span className="text-xs text-muted tabular-nums xl:hidden">{reported}</span>
      </div>
      <p className="text-xs text-muted tabular-nums max-xl:hidden">{reported}</p>
    </li>
  );
}
