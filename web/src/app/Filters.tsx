import { Select } from '../components/Select';
import { toolName } from '../lib/format';
import type { Board, Filter } from '../lib/types';

type Props = { board: Board; filter: Filter; onChange: (filter: Filter) => void };

// Select no admite "" como valor.
const ALL = '*';
const number = (value: string) => (value === ALL ? undefined : Number(value));

export function Filters({ board, filter, onChange }: Props) {
  const projects = [...new Set(board.stations.map((s) => s.project))].sort((a, b) => a.localeCompare(b, 'es'));
  const agents = board.stations
    .filter((s) => (!filter.project || s.project === filter.project) && (!filter.host || s.host_id === filter.host))
    .map((s) => ({ id: s.id, name: `${s.section} · ${toolName(s.tool)}`, project: s.project }))
    .map((a, _i, all) => ({
      ...a,
      // Dos agentes con la misma sección y herramienta se distinguen por el proyecto.
      name: all.filter((b) => b.name === a.name).length > 1 ? `${a.name} (${a.project})` : a.name,
    }));

  return (
    <div className="grid w-full grid-cols-1 gap-2 md:flex md:w-auto [&>*]:min-w-0 md:[&>*]:w-48">
      <Select
        label="Filtrar por proyecto"
        hideLabel
        value={filter.project ?? ALL}
        options={[{ value: ALL, label: 'Todos los proyectos' }, ...projects.map((p) => ({ value: p, label: p }))]}
        onValueChange={(v) => onChange({ host: filter.host, project: v === ALL ? undefined : v })}
      />
      <Select
        label="Filtrar por agente"
        hideLabel
        value={String(filter.station ?? ALL)}
        options={[{ value: ALL, label: 'Todos los agentes' }, ...agents.map((a) => ({ value: String(a.id), label: a.name }))]}
        onValueChange={(v) => onChange({ ...filter, station: number(v) })}
      />
      <Select
        label="Filtrar por PC"
        hideLabel
        value={String(filter.host ?? ALL)}
        options={[{ value: ALL, label: 'Todas las PCs' }, ...board.hosts.map((h) => ({ value: String(h.id), label: h.name }))]}
        onValueChange={(v) => onChange({ project: filter.project, host: number(v) })}
      />
    </div>
  );
}
