import { expect, it } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import { techCardLine, techCardUnlocks } from './techCardUnlocks';
import { techChip } from './techChip';

/** Rules whose picture says it all, or that no single figure can say. The slip and the details hold their words. */
const NO_FIGURE = [/^Units can embark/, /upgrade to/, /claims its best tile/, /need no Coal or Oil$/, /research it again/];

it('every rule on the tree has a short figure under its picture, or is on the list of those that need none', async () => {
  const bare: string[] = [];
  for (const faction of ['India', 'Egypt'] as const) {
    const client = new FixtureClient();
    await client.newGame(await client.standardSetup('42', faction, 'Byzantium', 'Ada', 'Bo'));
    const r = client.view(0).research;
    bare.push(...[false, true].flatMap((industry) => r.catalog.flatMap((t) => techCardUnlocks(r, t.tech, faction, industry)))
      .filter((entry) => entry.kind === 'Effect' && !techChip(entry)).map(techCardLine));
  }
  expect([...new Set(bare)].filter((line) => !NO_FIGURE.some((rule) => rule.test(line)))).toEqual([]);
});
