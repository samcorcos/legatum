import type { Event, PlayerView } from '../types';

/**
 * What a renderer upload shows that `view` does not: the one place the 3D map's privacy rule is checked. The unit tests
 * call it on recorded uploads and mapSurface.spec.ts serializes it into the hosted page, so it uses nothing outside its body.
 *   - Terrain is exactly the view's explored tiles, with unexplored ones sent as null and no extra fields except its sorted natural
 *     `wonders` and optional sorted `resources` list. In `resources`, mineral deposits (`Stone`, `Copper`, `Iron`, `Coal`, `Niter`,
 *     `Silicon`) need the tile only explored (live or remembered, and already tech-revealed by `view`), while live-only entries (none
 *     yet; future `Fish`) need the tile explored and in sight now.
 *   - Shores and rivers follow explored tiles only (`shore`).
 *   - A unit stands on a tile in sight now.
 *   - A town is one the view lists on that explored tile, in sight or remembered: its size, its health, its owner's age and whether Walls
 *     stand are the view's, and its people are its owner's, or left out when the seat has not met them.
 *   - An improvement is the one the view lists on that explored tile, burnt if the view has it pillaged. Out of sight it has no level.
 *   - A camp or a ruin is one the view lists on that explored tile. A Royal Tomb stands on its holder's explored land, beside the city the
 *     view names for it, and one being built is as far on as that empire's public count.
 *   - A built wonder is the one the view lists on that tile, and one being built is as far on as the view says of its city. Both are public
 *     also on land the seat has not explored, so a row is the tile, the name and the stage and nothing else.
 *   - Fish swim on a tile in sight now where the view lists Fish.
 *   - Every caravan route is the summed load of matching `(path, era)` entries from the view's caravans and met tech-diffusion roads for this seat, and its road runs over explored tiles by the links the view has there.
 *   - A hex that caravans keep away from is explored. The seat's own events have a fight or a fallen town there or beside its town,
 *     or the view lists that town as attacked last turn or soldiers in sight beside it that are at War with its owner.
 *   - Border lines lie on explored tiles the view gives an owner, on the sides toward another's or unexplored land.
 *   - Roads lie on explored tiles only, and leave by the sides the view has there. So do rivers.
 *   - While a turn plays back (`before`, the seat's own view of the turn before), a town, a work, a camp, a ruin, a road
 *     and a unit may still be the one that view lists. Sight and terrain are the new view's.
 *   - Unit and city ids are ones the view itself lists, on that tile, and a unit's people are its owner's or left out.
 *   - A unit neither view lists may only be one that fell, on a tile in sight, by the seat's own events of this very turn (`told.events`).
 *   - While the claims of a turn still show (`told.last`, the seat's own view of the turn before, played back or not), a hex explored in
 *     both views may have its last owner in a border line.
 *   - Siege gear stands only by a unit the view lists with Siege, or by one that fell and had it in the seat's own view of the turn before
 *     (`told.seen`). A rival's is never finer than its public era allows.
 */
export function leaks(view: PlayerView, method: string, args: readonly unknown[], before?: PlayerView, told?: { events?: readonly Event[]; last?: PlayerView; seen?: PlayerView }, poseWidth?: number): string[] {
  const found: string[] = [];
  const { width, height, tiles, me } = view, views = before ? [view, before] : [view];
  const at = (p: { q: number; r: number }) => p.r * width + Math.floor(p.r / 2) + p.q;
  const seen = (tile: unknown, what: string) => {
    const t = tiles[tile as number];
    if (!t?.explored || !t.visible) found.push(`${what} on tile ${String(tile)} out of sight`);
  };
  // The board counts a hex's sides clockwise from the east, the engine the other way round.
  const sides = (bits = 0) => [0, 5, 4, 3, 2, 1].reduce((all, side, d) => (bits >> d & 1 ? all | 1 << side : all), 0);
  const seat = (value: unknown) => { if (value !== me) found.push(`${method} for seat ${String(value)}, not ${me}`); };
  const people = (owner: number) => view.players.find((p) => p.id === owner)?.faction;
  const geared = (u: { owner: number; siege?: boolean } | undefined, gear: string) => {
    const late = views.some((v) => (v.players.find((p) => p.id === u?.owner)?.era ?? 1) >= 3);
    return !!u?.siege && (u.owner === me || late || !['siege-tower', 'trebuchet'].includes(gear));
  };
  const unit = (row: { id: number; kind: string; faction: string | null; gear?: string }) => {
    const u = views.flatMap((v) => v.units).find((v) => v.id === row.id && v.kind === row.kind) ?? view.aircraft?.find((v) => v.id === row.id && v.kind === row.kind && v.owner === me);
    const fell = u ? undefined : told?.events?.find((e) => e.type === 'UnitDestroyed' && e.unit === row.id && e.unit_kind === row.kind);
    if (fell?.type === 'UnitDestroyed') {
      seen(at(fell.at), `fallen unit ${row.id}`);
      if (row.faction !== null && row.faction !== people(fell.owner)) found.push(`fallen unit ${row.id} of ${row.faction}, the events have ${String(people(fell.owner))}`);
      const { seen: old } = told!, had = old?.me === me && old.turn === view.turn - 1 ? old.units.find((v) => v.id === row.id && v.kind === row.kind) : undefined;
      if (row.gear !== undefined && !geared(had, row.gear)) found.push(`fallen unit ${row.id} with ${row.gear}`);
      return;
    }
    if (!u) { found.push(`${row.kind} ${row.id} is not in the view`); return; }
    if ('pos' in u) seen(at(u.pos), `unit ${row.id}`);
    if (row.faction !== null && row.faction !== people(u.owner)) found.push(`unit ${row.id} of ${row.faction}, the view has ${String(people(u.owner))}`);
    if (row.gear !== undefined && !geared(u, row.gear)) found.push(`unit ${row.id} with ${row.gear}`);
  };
  const unmet = (owner: number) => {
    const team = view.players.find((p) => p.id === owner)?.team, { met, relations } = view.diplomacy ?? {};
    return !view.finished && team !== view.team && !!met && !met.includes(team!) && !relations!.some((r) => !r.queued &&
      (r.state === 'War' || r.state === 'Alliance' || r.guarantee_until > 0) && [r.a, r.b].includes(team!) && [r.a, r.b].includes(view.team));
  };
  const city = ([tile, id, tier, era, faction, walls, , burnt, color, population]: [number, number, number, number, string | null, number, number, number, number[], number]) => {
    const known = tiles[tile]?.explored ? views.flatMap((v) => v.cities.filter((c) => c.id === id && at(c.pos) === tile)) : [];
    if (!known.length) { found.push(`city ${id} is not on tile ${tile}`); return; }
    if (!known.some((c) => tier === [4, 8, 13].filter((from) => c.population >= from).length)) found.push(`city ${id} of size ${tier}`);
    if (!known.some((c) => population === Math.min(255, c.population))) found.push(`city ${id} of ${population} people`);
    if (!known.some((c) => views.some((v) => v.players.some((p) => p.id === c.owner && p.era === era)))) found.push(`city ${id} of age ${era}`);
    if (faction !== null && !known.some((c) => people(c.owner) === faction && !unmet(c.owner))) found.push(`city ${id} of ${faction}`);
    const stands = (walls >= 1 && walls <= 4) || walls >= 9;
    if (!known.some((c) => c.walls === stands) || (walls > 5 && known.every((c) => unmet(c.owner)))) found.push(`city ${id} with Walls ${walls}`);
    if (!known.some((c) => (burnt > 0) === (c.hp < c.max_hp * 0.98))) found.push(`city ${id} burnt ${burnt}`);
    if (known.every((c) => unmet(c.owner)) && color.some((c) => c !== 136)) found.push(`the colour of the unmet empire of city ${id}`);
  };
  // At the middle of every hex the water is the view's own, and an unexplored hex only follows its explored neighbours.
  // A river lies within reach of an explored hex that has one. The scale is shoreField.ts's: two units a texel.
  const shore = (size: ArrayLike<number>, [x0, y0, w, h]: ArrayLike<number> & Iterable<number>, texels: Uint8Array) => {
    const hexW = 36 * Math.sqrt(3), center = (i: number) => {
      const row = Math.floor(i / width);
      return [(i % width + (row & 1) / 2 + 0.5) * hexW / 2, (row * 54 + 36) / 2];
    };
    if (size[0] !== Math.ceil(hexW * (width + 0.5) / 2) || size[1] !== Math.ceil((54 * (height - 1) + 72) / 2)) { found.push('shores of another map'); return; }
    const near = (i: number) => {
      const row = Math.floor(i / width), odd = row & 1;
      return [[0, 1], [0, -1], [-1, odd - 1], [-1, odd], [1, odd - 1], [1, odd]].map(([dr, dc]) => [row + dr!, i % width + dc!])
        .filter(([r, c]) => r! >= 0 && r! < height && c! >= 0 && c! < width).map(([r, c]) => tiles[r! * width + c!]!);
    };
    const rivers = tiles.flatMap((t, i) => t.explored && t.river ? [center(i)] : []);
    tiles.forEach((t, i) => {
      const [x, y] = center(i).map(Math.floor) as [number, number];
      if (x < x0! || y < y0! || x >= x0! + w! || y >= y0! + h!) return;
      const at = ((y - y0!) * w! + x - x0!) * 4;
      const side = (is: (u: typeof t) => boolean) => {
        if (t.explored) return is(t);
        const known = near(i).filter((u) => u.explored);
        return known.filter(is).length * 2 >= known.length;
      };
      if (texels[at]! > 128 !== side((u) => u.terrain !== 'Coast' && u.terrain !== 'Ocean')) found.push(`shore of tile ${i}`);
      if (texels[at + 2]! > 127 !== side((u) => u.terrain !== 'Ocean')) found.push(`depth of the sea at tile ${i}`);
    });
    const strays = new Set<string>();
    for (let at = 1; at < texels.length; at += 4) {
      if (texels[at]! <= 128) continue;
      const x = x0! + (at >> 2) % w! + 0.5, y = y0! + Math.floor((at >> 2) / w!) + 0.5;
      if (!rivers.some((r) => Math.hypot(r[0]! - x, r[1]! - y) < 26)) strays.add(`${x >> 5},${y >> 5}`);
    }
    for (const at of strays) found.push(`a river near ${at} that no explored tile has`);
  };
  const tomb = (v: PlayerView, tile: number, kind: string) => (kind === 'Tomb' ? v.royal_tombs : v.tomb_sites)?.some((g) => {
    const done = (v.players.find((p) => p.id === g.of)?.tomb_turns ?? 0) / 15;
    return v.tiles[tile]!.owner === g.holder && [[1, 0], [0, 1], [-1, 1], [-1, 0], [0, -1], [1, -1]].some(([q, r]) => at({ q: g.at.q + q!, r: g.at.r + r! }) === tile)
      && (kind === 'Tomb' || kind === `TombStage${[0.1, 0.4, 0.75].filter((from) => done >= from).length}`);
  });
  if (method === 'update_shores') {
    const [size, place, texels] = args as [Uint32Array, Uint32Array, Uint8Array];
    shore(size, place, texels);
    return found;
  }
  if (method === 'update') {
    const sent = JSON.parse(args[0] as string) as { seat: number; size: number[]; tiles: unknown[]; wonders?: [number, string][]; resources?: [number, string][] };
    seat(sent.seat);
    if (sent.size[0] !== width || sent.size[1] !== height || sent.tiles.length !== tiles.length) return [...found, 'terrain of another map'];
    const extra = Object.keys(sent).filter((k) => !['format', 'seat', 'size', 'tiles', 'wonders', 'resources'].includes(k));
    if (extra.length) found.push('terrain fields ' + extra.join());
    tiles.forEach((t, i) => {
      const known = t.explored ? JSON.stringify([t.terrain, t.visible, sides(t.river)]) : 'null';
      if (JSON.stringify(sent.tiles[i]) !== known) found.push(`terrain of tile ${i}: ${JSON.stringify(sent.tiles[i])}, the view has ${known}`);
    });
    const known = tiles.flatMap((t, i) => t.explored && t.wonder ? [[i, t.wonder]] : []);
    if (JSON.stringify(sent.wonders ?? []) !== JSON.stringify(known)) found.push(`natural wonders ${JSON.stringify(sent.wonders)}, the view has ${JSON.stringify(known)}`);
    const drawn = new Set(['Stone', 'Copper', 'Iron', 'Coal', 'Niter', 'Silicon']);
    const liveOnly = new Set<string>();
    const knownResources = tiles.flatMap((t, i) => t.explored && t.resource && drawn.has(t.resource) && (!liveOnly.has(t.resource) || t.visible) ? [[i, t.resource]] : []);
    if (JSON.stringify(sent.resources ?? []) !== JSON.stringify(knownResources)) found.push(`resources ${JSON.stringify(sent.resources)}, the view has ${JSON.stringify(knownResources)}`);
    return found;
  }
  if (method === 'update_roads') {
    const sent = args[0] as Uint8Array;
    if (sent.length !== tiles.length) return ['roads of another map'];
    tiles.forEach((t, i) => { if (!views.some((v) => sent[i] === (t.explored ? sides(v.tiles[i]!.road) : 0))) found.push(`road on tile ${i}`); });
    return found;
  }
  if (method === 'update_borders') {
    const sent = args[0] as Uint8Array;
    if (sent.length !== tiles.length) return ['borders of another map'];
    const last = told?.last?.me === me && told.last.turn === view.turn - 1 ? told.last : undefined;
    const owners = (i: number) => [tiles[i]!.owner ?? null, ...(last?.tiles[i]?.explored ? [last.tiles[i]!.owner ?? null] : [])];
    // A line lies on an explored hex somebody owns, toward a hex that is unexplored or not the same owner's.
    tiles.forEach((t, i) => {
      if (!sent[i]) return;
      const row = Math.floor(i / width), col = i % width, odd = row & 1;
      const next = [[1, 0], [odd, 1], [odd - 1, 1], [-1, 0], [odd - 1, -1], [odd, -1]].map(([x, y]) => col + x! < 0 || col + x! >= width || row + y! < 0 || row + y! >= height ? -1 : (row + y!) * width + col + x!);
      const drawn = (side: number) => views.some((v) => v.tiles[i]!.owner != null && views.some((o) => !o.tiles[next[side]!]?.explored || o.tiles[next[side]!]!.owner !== v.tiles[i]!.owner));
      const claimed = (side: number) => !!last && owners(i).some((o) => o !== null && (!tiles[next[side]!]?.explored || owners(next[side]!).some((n) => n !== o)));
      if (!t.explored || next.some((_, side) => sent[i]! >> side & 1 && !drawn(side) && !claimed(side))) found.push(`border on tile ${i}`);
    });
    return found;
  }
  if (method === 'pose_units') {
    // unitPoses.ts sends `POSE_WIDTH` numbers a unit, the second its tile. The caller passes it: this function also runs without its imports.
    if (!poseWidth) return ['no width for the poses'];
    const rows = args[0] as Float32Array;
    for (let i = 1; i < rows.length; i += poseWidth) seen(rows[i], 'a unit placed');
    return found;
  }
  const [owner, rows, shut] = JSON.parse(args[0] as string) as [number, unknown[], number[]?];
  seat(owner);
  if (method === 'update_caravans') for (const tile of shut ?? []) {
    const town = view.cities.find((c) => at(c.pos) === tile);
    const near = (p?: { q: number; r: number } | null) => {
      if (!p || !town) return !!p && at(p) === tile;
      const q = p.q - town.pos.q, r = p.r - town.pos.r;
      return Math.max(Math.abs(q), Math.abs(r), Math.abs(q + r)) <= 1;
    };
    const fought = told?.events?.some((e) => e.type === 'Battle' ? near(e.at) || !e.air_strike && near(e.attacker_at)
      : e.type === 'CityRazed' || e.type === 'CityLiberated' ? near(e.at) : e.type === 'CityCaptured' && e.city === town?.id);
    // A War counts once it is on, between empires the seat has met. Seat 255 is the barbarians, who fight everyone but the Celts.
    const foes = (a: number, b: number) => {
      if (a === b) return false;
      const other = a === 255 ? b : b === 255 ? a : undefined, { legacy, relations } = view.diplomacy ?? { legacy: true };
      if (!legacy && [a, b].some((id) => id !== 255 && unmet(id))) return false;
      if (other !== undefined) return people(other) !== 'Celts' || !!view.rule_experiments?.faction_rules_off?.includes('celts_barbarian_peace');
      const [x, y] = [a, b].map((id) => view.players.find((p) => p.id === id)?.team);
      return x !== y && (!!legacy || !!relations?.some((r) => r.state === 'War' && !r.queued && (r.a === x && r.b === y || r.a === y && r.b === x)));
    };
    const camped = !!town && view.units.some((u) => u.military && u.hp > 0 && at(u.pos) !== tile && near(u.pos) && foes(u.owner, town.owner));
    if (!tiles[tile]?.explored || !fought && !camped && !town?.detail?.attacked_last_turn) found.push(`caravans kept away from tile ${tile} for nothing the view shows`);
  }
  for (const row of rows) {
    if (method === 'update_units') unit(row as { id: number; kind: string; faction: string | null });
    else if (method === 'update_cities') city(row as Parameters<typeof city>[0]);
    else if (method === 'update_improvements') {
      const site = row as { tile: number; kind: string; upgraded?: boolean; pillaged: boolean };
      const t = tiles[site.tile];
      if (!t?.explored || !views.some((v) => { const last = v.tiles[site.tile]!.improvement; return last?.kind === site.kind && !!last.pillaged === site.pillaged; })) found.push(`${site.kind} on tile ${site.tile} is not what the view has there`);
      else if (site.upgraded && (!t!.visible || t!.owner !== me)) found.push(`more about the ${site.kind} on tile ${site.tile} than the view tells`);
    } else if (method === 'update_sites') {
      const { tile, kind } = row as { tile: number; kind: string }, t = tiles[tile];
      if (!t?.explored || !views.some((v) => kind === 'Ruin' ? v.tiles[tile]!.ruin : kind === 'Camp' ? v.barbarian_camps?.some((c) => at(c.pos) === tile) : tomb(v, tile, kind))) found.push(`${kind} on tile ${tile} is not in the view`);
    } else if (method === 'update_fish') {
      seen(row, 'fish');
      if (tiles[row as number]?.resource !== 'Fish') found.push(`fish on tile ${String(row)} that the view does not have`);
    } else if (method === 'update_caravans') {
      const { path, load, era, ...more } = row as { path: number[]; load: number; era: number };
      const same = (c: { path: number[]; era: number }) => c.era === era && c.path.join() === path.join();
      const expected = (view.caravans ?? []).filter(same).reduce((n, c) => n + c.load, 0)
        + (view.scholars ?? []).filter((s) => same(s) && !unmet(s.from)).length;
      if (!expected || load !== expected || Object.keys(more).length) found.push(`a caravan the view does not have, from tile ${path[0]}`);
      path.forEach((tile, k) => {
        const step = path[k + 1], t = tiles[tile], col = tile % width, row = Math.floor(tile / width), odd = row & 1;
        const next = [[1, 0], [odd, 1], [odd - 1, 1], [-1, 0], [odd - 1, -1], [odd, -1]].map(([x, y]) => (row + y!) * width + col + x!);
        if (!t?.explored || step !== undefined && !(sides(t.road) >> next.indexOf(step) & 1)) found.push(`a caravan off the known roads on tile ${tile}`);
      });
    } else if (method === 'update_landmarks') {
      const [tile, building, stage, ...more] = row as [number, string, number?, ...unknown[]];
      const site = (v: PlayerView) => v.cities.some((c) => {
        const own = c.detail?.producing, on = own?.kind === 'Wonder' ? { ...own, done: c.detail!.production_stored / c.detail!.production_cost! } : c.construction && { ...c.construction, done: c.construction.progress / 1000 };
        return on?.building === building && at(on.tile) === tile && [0.1, 0.4, 0.75].filter((from) => on.done >= from).length === stage;
      });
      if (!views.some((v) => stage === undefined ? v.tiles[tile]?.landmark?.building === building : site(v))) found.push(`${building} on tile ${tile} is not in the view`);
      if (more.length) found.push(`more about the ${building} on tile ${tile} than its stage`);
    } else found.push(`${method} is not checked`);
  }
  return found;
}
