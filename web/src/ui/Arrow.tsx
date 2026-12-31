import { cx } from './cx';

/** La flecha del logo, sola. */
const ARROW = 'M-50 -58L50 0L-50 58L-22 0Z';

/**
 * Un agente. Encendida cuando la necesita a la persona: el color va siempre junto a un texto
 * que dice lo mismo, porque la flecha sola no se anuncia.
 */
export function AgentMark({ lit = false, className }: { lit?: boolean; className?: string }) {
  return (
    <span
      aria-hidden
      className={cx(
        'grid size-10 shrink-0 place-items-center rounded-md transition-colors duration-(--base)',
        lit ? 'bg-action text-on-action' : 'bg-raised text-text',
        className,
      )}
    >
      <svg viewBox="-64 -64 128 128" className="size-1/2 fill-current">
        <path d={ARROW} />
      </svg>
    </span>
  );
}

const PLACES = [
  [286, 0],
  [168, -67],
  [168, 67],
  [50, -106],
  [50, 106],
] as const;

/** Los agentes de un proyecto en formación, hasta cinco. Adelante, encendidos, los que esperan algo. */
export function Formation({ total, lit }: { total: number; lit: number }) {
  const shown = PLACES.slice(0, Math.min(total, PLACES.length));
  const columns = shown.length > 3 ? 0 : shown.length > 1 ? 118 : 236;
  return (
    <svg aria-hidden viewBox={`${columns - 8} -172 ${352 - columns} 344`} className="h-7 w-auto shrink-0">
      {shown.map(([x, y], index) => (
        <path
          key={index}
          d={ARROW}
          transform={`translate(${x} ${y})`}
          className={cx('transition-colors duration-(--base)', index < lit ? 'fill-action' : 'fill-text')}
        />
      ))}
    </svg>
  );
}

/** Hileras de la formación de la entrada, de adelante hacia atrás. */
const RANKS = [1, 2, 3, 4, 5, 6].flatMap((size, rank) =>
  Array.from({ length: size }, (_, i) => ({ rank, x: -rank * 118, y: (i - (size - 1) / 2) * 134 })),
);

/** Todos los agentes en formación sobre la tinta, con uno encendido adelante. Solo adorna la entrada. */
export function Fleet({ leaving, className }: { leaving: boolean; className?: string }) {
  return (
    <svg aria-hidden viewBox="-644 -396 698 792" className={className}>
      {RANKS.map(({ rank, x, y }) => (
        <g key={`${rank}:${y}`} transform={`translate(${x} ${y})`}>
          <path
            d={ARROW}
            style={{ animationDelay: `${(5 - rank) * 45}ms` }}
            className={cx('join', rank === 0 ? 'fill-shell-action' : rank === 1 ? 'fill-shell-text' : 'fill-shell-raised', rank === 0 && leaving && 'lead')}
          />
        </g>
      ))}
    </svg>
  );
}

const SYMBOL_BACK =
  'M0 -164L100 -106L0 -48L28 -106ZM0 48L100 106L0 164L28 106ZM118 -125L218 -67L118 -9L146 -67ZM118 9L218 67L118 125L146 67Z';

/** El símbolo de la marca (`brand/simbolo.svg`). Desde 32 px. */
export function CoordSymbol({ onShell = false, className }: { onShell?: boolean; className?: string }) {
  return (
    <svg viewBox="-12 -180 360 360" role="img" aria-label="Coord" className={className}>
      <path d={SYMBOL_BACK} className={onShell ? 'fill-shell-text' : 'fill-text'} />
      <path d="M236 -58L336 0L236 58L264 0Z" className={onShell ? 'fill-shell-action' : 'fill-action'} />
    </svg>
  );
}

const WORD =
  'M504.7 96.5Q479.5 96.5 460.3 84.9Q441 73.3 430.1 51.9Q419.2 30.4 419.2 0.3Q419.2 -29.4 429.8 -51.1Q440.5 -72.8 459.7 -84.6Q479 -96.5 505 -96.5Q540.3 -96.5 559.8 -78.9Q579.3 -61.4 585.3 -29.9L550 -28.1Q546.6 -46.3 535.4 -56.7Q524.2 -67.1 505 -67.1Q489.4 -67.1 477.9 -58.8Q466.5 -50.4 460.3 -35.4Q454 -20.3 454 0.3Q454 21.1 460.4 36Q466.8 51 478.2 59Q489.6 67.1 504.7 67.1Q525.3 67.1 536.6 55.8Q547.9 44.5 551 24.7L586.4 26.5Q582.7 48.1 572.3 63.8Q561.9 79.6 544.9 88Q527.9 96.5 504.7 96.5ZM670.1 95.4Q649.5 95.4 634.1 86.5Q618.6 77.5 610.1 61.1Q601.7 44.7 601.7 22.9Q601.7 0.8 610.1 -15.5Q618.6 -31.7 634.1 -40.7Q649.5 -49.7 670.1 -49.7Q690.6 -49.7 706 -40.7Q721.3 -31.7 729.8 -15.5Q738.2 0.8 738.2 22.9Q738.2 44.7 729.8 61.1Q721.3 77.5 706 86.5Q690.6 95.4 670.1 95.4ZM670.1 68.4Q686.2 68.4 694.9 56.4Q703.6 44.5 703.6 22.9Q703.6 1.6 694.9 -10.5Q686.2 -22.6 670.1 -22.6Q654 -22.6 645.1 -10.5Q636.3 1.6 636.3 22.9Q636.3 44.5 645.1 56.4Q654 68.4 670.1 68.4ZM822.2 95.4Q801.6 95.4 786.2 86.5Q770.7 77.5 762.3 61.1Q753.8 44.7 753.8 22.9Q753.8 0.8 762.3 -15.5Q770.7 -31.7 786.2 -40.7Q801.6 -49.7 822.2 -49.7Q842.7 -49.7 858.1 -40.7Q873.4 -31.7 881.8 -15.5Q890.3 0.8 890.3 22.9Q890.3 44.7 881.8 61.1Q873.4 77.5 858.1 86.5Q842.7 95.4 822.2 95.4ZM822.2 68.4Q838.3 68.4 847 56.4Q855.7 44.5 855.7 22.9Q855.7 1.6 847 -10.5Q838.3 -22.6 822.2 -22.6Q806.1 -22.6 797.2 -10.5Q788.4 1.6 788.4 22.9Q788.4 44.5 797.2 56.4Q806.1 68.4 822.2 68.4ZM914 92.3L914 -46.5L945.2 -46.5L946.5 -8.1L943.6 -8.6Q946.7 -28.6 955.4 -37.6Q964.1 -46.5 979.2 -46.5L992 -46.5L992 -17.9L979 -17.9Q968.3 -17.9 961.3 -14.8Q954.3 -11.7 950.8 -5.1Q947.2 1.6 947.2 12.2L947.2 92.3ZM1065 95.4Q1047.3 95.4 1034.5 86.6Q1021.6 77.7 1014.6 61.4Q1007.6 45 1007.6 22.9Q1007.6 0.8 1014.6 -15.6Q1021.6 -32 1034.6 -40.8Q1047.6 -49.7 1065 -49.7Q1079.6 -49.7 1090.6 -43.7Q1101.7 -37.7 1107.4 -26.8L1107.4 -92.3L1140.7 -92.3L1140.7 92.3L1109 92.3L1108.2 71.8Q1102.5 82.9 1091 89.2Q1079.6 95.4 1065 95.4ZM1075.2 68.4Q1085.6 68.4 1092.7 63.2Q1099.9 58 1103.6 47.7Q1107.4 37.4 1107.4 22.9Q1107.4 8.1 1103.6 -2.1Q1099.9 -12.2 1092.7 -17.4Q1085.6 -22.6 1075.2 -22.6Q1060.1 -22.6 1051.1 -10.5Q1042.1 1.6 1042.1 22.9Q1042.1 43.7 1051.1 56Q1060.1 68.4 1075.2 68.4Z';

/** Símbolo y nombre (`brand/logo.svg`). */
export function CoordLogo({ onShell = false, className }: { onShell?: boolean; className?: string }) {
  return (
    <svg viewBox="-12 -180 1179 360" role="img" aria-label="Coord" className={className}>
      <path d={SYMBOL_BACK + WORD} className={onShell ? 'fill-shell-text' : 'fill-text'} />
      <path d="M236 -58L336 0L236 58L264 0Z" className={onShell ? 'fill-shell-action' : 'fill-action'} />
    </svg>
  );
}
