import { readFileSync, readdirSync } from 'node:fs';
import { expect, it } from 'vitest';
import { hexAt, tileIndex } from './hex';
import { reachTiles } from './map/reach';
import { planTurns, previewRoute } from './path';
import { currentGame } from './test/currentSave.mjs';
import { FixtureClient } from './test/fixtureEngine';

it('the engine accepts every route previewed on reachable tiles in saved games', () => {
  const folder = new URL('../../crates/wasm/tests/fixtures/saves/', import.meta.url);
  const client = new FixtureClient();
  let checked = 0;
  for (const name of readdirSync(folder).filter((n) => /^p89[234]-.*\.current\.legatum$/.test(n))) {
    const { game } = JSON.parse(readFileSync(new URL(name, folder), 'utf8'));
    client.load(currentGame(game));
    const first = client.view(0);
    if (first.finished) continue;
    const human = first.players.find((p) => p.alive && p.is_human);
    const view = client.view(human?.id ?? 0);
    for (const u of view.units.filter((unit) => unit.owner === view.me)) {
      const reach = reachTiles(view, u);
      expect(reach.has(tileIndex(u.pos, view.width, view.height))).toBe(false);
      for (const i of reach) {
        const to = hexAt(i, view.width);
        const { path, crossed } = previewRoute(view, u.pos, to, [], u.id);
        const label = `${name}, unit ${u.id} to tile ${i}`;
        expect(path?.at(-1), label).toEqual(to);
        if (!path) throw new Error(label);
        const pass = (h: typeof to) => crossed?.some((c) => c.q === h.q && c.r === h.r) ?? false;
        expect(planTurns(view, path, u.pos, u.max_moves, pass, u), label).toHaveLength(path.length);
        expect(client.validate(view.me, [{ type: 'MoveUnitPath', unit: u.id, to, path, stop_on_block: false }]), label).toEqual([]);
        checked++;
      }
    }
  }
  expect(checked).toBeGreaterThan(100);
});
