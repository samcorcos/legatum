// The native screens' paintings and research headlines (`crates/native/src/art.rs`) are the web phone's: the Rust test
// writes every answer to `native-art.json`, and this works each one out from the web's own tables.
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { itemIcon } from './data';
import { lead } from './mobile/pages/research/ResearchPage';
import type { Faction, ProductionItem, ResearchView, TechId } from './types';
import { techCardLine, techCardUnlocks } from './ui/techCardUnlocks';
import { itemArtUrl, unlockEntryArt } from './unlockArt';

interface Row<T> { factions: Faction[]; is: T }
interface Fixture {
  items: Row<{ item: ProductionItem; art: string; icon: string }>[];
  techs: Row<{ tech: TechId; unlocks: { item: ProductionItem; name: string }[]; art: string | null; icon: string; line: string | null; rows: [string, string | null, string[]][] }>[];
}
const fixture = JSON.parse(readFileSync(path.resolve(__dirname, '../../crates/native/tests/fixtures/native-art.json'), 'utf8')) as Fixture;

/** The file of a painting without its size: "unlocks/building-granary", "units/spearman". */
const slug = (url: string | null) => url && /((?:unlocks|units|resources)\/[a-z0-9-]+?)-(?:64|128|256)\.png/.exec(url)![1];
const none = { food: 0, production: 0, gold: 0, science: 0 };

describe('the native screens draw the web’s paintings', () => {
  it('beside every build', () => {
    for (const { factions, is } of fixture.items) for (const f of factions) {
      expect(slug(is.art), `${f} ${is.art}`).toBe(slug(itemArtUrl(is.item, f, 128)));
      expect(is.icon, `${f} ${is.icon}`).toBe(itemIcon(is.item, f));
    }
  });

  it('beside every technology, with the headline of its card', () => {
    for (const { factions, is } of fixture.techs) for (const f of factions) {
      const unlocks = is.unlocks.map((u) => ({ ...u, tech: is.tech, yields: none }));
      const entries = techCardUnlocks({ unlocks } as unknown as ResearchView, is.tech, f);
      const best = lead(entries, f);
      expect(slug(is.art), `${f} ${is.tech}`).toBe(best ? slug(unlockEntryArt(best.unlock?.item, best.label, best.tech, f, 128)) : null);
      if (!is.art) expect(is.icon, `${f} ${is.tech}`).toBe(best?.icon ?? 'milestone-six-techs');
      // Every line of the card, in its order, with its painting.
      const rows = entries.map((e) => [e.unlock ? `Unlocks ${e.label}` : techCardLine(e), slug(unlockEntryArt(e.unlock?.item, e.label, e.tech, f, 128))]);
      expect(is.rows.map(([line, art]) => [line, slug(art)]), `${f} ${is.tech}`).toEqual(rows);
      // What a line leaves out: a unit's notes as its card's slip has them, or the shortened rule in full (of "Reveals Iron on the map", only what follows).
      const notes = entries.map((e) => e.unlock ? [...(e.upgradeFrom ? [`From ${e.upgradeFrom}`] : []), ...e.notes]
        : techCardLine(e) === e.label ? []
          : (/^Reveals \w+ on the map(.*)$/.exec(e.label)?.[1] ?? e.label).split(' · ').filter(Boolean).map((l) => l[0]!.toUpperCase() + l.slice(1)));
      expect(is.rows.map(([, , said]) => said), `${f} ${is.tech}`).toEqual(notes);
      const head = entries[0];
      expect(is.line, `${f} ${is.tech}`).toBe(!head ? null : head.kind === 'Effect' ? techCardLine(head) : `Unlocks ${head.label}`);
    }
  });
});
