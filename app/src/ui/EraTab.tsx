import { eraName, eraWords } from '../data';
import { DARK_METAL, ERA_METAL, ROMAN, plaqueEra } from '../map/unitEra';

/** The era tab a military miniature wears on its base (map/unitEra.ts `drawEraPlaque`), for panels and cards: the numeral on the era's metal. */
export function EraTab({ era, named = false }: { era: number; named?: boolean }) {
  const e = plaqueEra(era);
  const dark = DARK_METAL.has(e);
  return (
    <span className="era-tab-wrap" title={eraWords(eraName(e))}>
      <span className="era-tab" style={{ background: ERA_METAL[e], color: dark ? 'var(--paper, #fbf6ea)' : 'var(--ink)' }} aria-hidden="true">{ROMAN[e]}</span>
      {named ? <span className="era-tab-name">{eraWords(eraName(e))}</span> : <span className="sr-only">{eraWords(eraName(e))}</span>}
    </span>
  );
}
