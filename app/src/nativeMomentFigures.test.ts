// What stands on the iPhone app's technology plate is what stands on the web's (`UnlockPlate`,
// `mobile/moments/PhoneMoment.tsx`: the card's first item), for every people and technology. The native test reads it
// from this file: `npx vitest run src/nativeMomentFigures.test.ts -u` writes it again when a card changes.
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { expect, it } from 'vitest';
import type { Faction, ProductionItem, ResearchView, TechId } from './types';
import { techCardUnlocks } from './ui/techCardUnlocks';
import { unlockEntryArt } from './unlockArt';

interface Tech { factions: Faction[]; is: { tech: TechId; unlocks: { item: ProductionItem; name: string }[] } }
const { techs } = JSON.parse(readFileSync(path.resolve(__dirname, '../../crates/native/tests/fixtures/native-art.json'), 'utf8')) as { techs: Tech[] };
const none = { food: 0, production: 0, gold: 0, science: 0 };

it('the native technology plate stands the web’s first item', async () => {
  const figures: Partial<Record<Faction, Partial<Record<TechId, string>>>> = {};
  for (const { factions, is } of techs) for (const faction of factions) {
    const unlocks = is.unlocks.map((u) => ({ ...u, tech: is.tech, yields: none }));
    const first = techCardUnlocks({ unlocks } as unknown as ResearchView, is.tech, faction).find((e) => e.unlock);
    const art = first && unlockEntryArt(first.unlock!.item, first.label, first.tech, faction, 128);
    const slug = art && /((?:unlocks|units)\/[a-z0-9-]+?)-(?:64|128|256)\.png/.exec(art)?.[1];
    if (slug) (figures[faction] ??= {})[is.tech] = slug;
  }
  const sorted = <T,>(o: Record<string, T>) => Object.fromEntries(Object.entries(o).sort(([a], [b]) => a.localeCompare(b)));
  const rows = sorted(Object.fromEntries(Object.entries(figures).map(([f, row]) => [f, sorted(row)])));
  await expect(`${JSON.stringify(rows, null, 1)}\n`).toMatchFileSnapshot('../../crates/native/src/moments/figures.json');
});
