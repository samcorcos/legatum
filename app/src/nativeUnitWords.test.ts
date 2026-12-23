// The iPhone app introduces your first unit of a kind in the web plate's words (`mobile/moments/PhoneMoment.tsx`
// UnitPlate). The native engine carries them as this file: `npx vitest run src/nativeUnitWords.test.ts -u` writes it
// again when the words change. Each unit has the words most peoples share, then those of a people that differ.
import { expect, it } from 'vitest';
import { unitIntroCopy, unitIntroId } from './celebrate/unitIntroModel';
import { FACTIONS, UNIT_KINDS } from './data';
import { unitLines } from './mobile/moments/plateText';

it('the native first unit plate says what the web one says', async () => {
  const words: Record<string, { all: object; peoples?: Record<string, object> }> = {};
  for (const kind of UNIT_KINDS) {
    const each = FACTIONS.flatMap((faction) => {
      const id = unitIntroId(kind, faction);
      if (!id) return [];
      const copy = unitIntroCopy({ id, kind, faction });
      const stats = [{ icon: 'fortify', text: `${copy.stats.strength} strength` },
        { icon: 'mark-move', text: copy.aircraft ? `${copy.strikeRange} range` : `${copy.stats.moves} moves` },
        ...(!copy.aircraft && copy.stats.ranged > 0 ? [{ icon: 'unit-archer', text: `${copy.stats.ranged} range ${copy.stats.range}` }] : [])];
      return [{ faction, words: { id, name: copy.name, stats, line: unitLines(copy.summary, copy.description), guide: copy.guide } }];
    });
    if (!each.length) continue;
    const count = (w: object) => each.filter((e) => JSON.stringify(e.words) === JSON.stringify(w)).length;
    const all = each.map((e) => e.words).reduce((a, b) => (count(b) > count(a) ? b : a));
    const own = each.filter((e) => JSON.stringify(e.words) !== JSON.stringify(all));
    words[kind] = { all, ...(own.length ? { peoples: Object.fromEntries(own.map((e) => [e.faction, e.words])) } : {}) };
  }
  await expect(`${JSON.stringify(words, null, 1)}\n`).toMatchFileSnapshot('../../crates/native/src/moments/units.json');
});
