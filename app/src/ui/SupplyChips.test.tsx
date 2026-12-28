// @vitest-environment happy-dom
// The top-bar strategic supply chip and tooltip (pillar 5: no hidden math). "1/6" is spare over
// supplied; a shortage is never colour alone and the tooltip names every deposit, user, held build and idle user.
import { renderToStaticMarkup } from 'react-dom/server';
import { expect, it } from 'vitest';
import type { SupplyView } from '../types';
import { heldEntries, levyUntil, usedEntries } from '../resources';
import { SupplyIcon, SupplyTip, depositRows, spareText, supplyChip, supplyFraction, supplySummary, takenText } from './SupplyChips';

const iron = (over: Partial<SupplyView> = {}): SupplyView => ({
  resource: 'Iron', revealed: true, revealed_by: 'IronWorking',
  supplied: { total: 6, parts: [['Iron near Lugano, with a Mine', 3], ['Iron near Bern', 3]] },
  used: { total: 5, parts: [['Forge in Lugano', 1], ['Pikeman ×4', 4]] },
  idle: [], held: [], spare: 1, ...over,
});

it('reads spare over supplied and says what is spare', () => {
  expect(supplyFraction(iron())).toBe('1/6');
  expect(supplySummary(iron())).toBe('Iron: 5 of 6 at work, 1 to spare');
});

it('says how many buildings or units are idle when short, and never calls demand "in use" or a negative spare', () => {
  const short = iron({ supplied: { total: 6, parts: [['Iron near Bern', 6]] }, used: { total: 8, parts: [['Pikeman ×8', 8]] }, idle: ['Pikeman', 'Pikeman'], spare: -2 });
  expect(supplySummary(short)).toBe('Iron: needs 8, supplies 6, so 2 buildings or units are idle');
  expect(supplySummary({ ...short, idle: ['Pikeman'] })).toContain('1 building or unit is idle');
  const html = renderToStaticMarkup(<SupplyTip s={short} />);
  expect(html).toContain('Needs 8, supplies 6');
  expect(html).toContain('Short by 2');
  // "Short by 2" already says there is none to spare.
  expect(html).not.toContain('Spare');
  expect(html).not.toMatch(/in use|−2/);
});

it('the tooltip header reads "2 of 2 Iron at work, 2 idle"', () => {
  const short = iron({ supplied: { total: 2, parts: [['Iron near Bern', 2]] }, used: { total: 4, parts: [['Pikeman ×4', 4]] }, idle: ['Pikeman', 'Pikeman'], spare: -2 });
  const title = document.createElement('div');
  title.innerHTML = renderToStaticMarkup(<SupplyTip s={short} />);
  expect(title.querySelector('.bd-title')!.textContent).toBe('2 of 2 Iron at work, 2 idle');
});

it('with no deposit says to bring one inside the borders', () => {
  const none = iron({ supplied: { total: 0, parts: [] }, used: { total: 0, parts: [] }, spare: 0 });
  expect(supplySummary(none)).toBe('Iron: no deposit inside your borders yet');
  const tip = document.createElement('div');
  tip.innerHTML = renderToStaticMarkup(<SupplyTip s={none} />);
  // Having none is said once: no "0 of 0", no empty list of users and no Spare row. The fix names only the deposit,
  // as a Mine adds supply only on one. The foot is the rule's first sentence: the Guide has the rest.
  expect([...tip.querySelector('.supply-tip')!.children].map((e) => e.textContent)).toEqual([
    'No Iron yet',
    'No Iron deposit inside your borders yet. Bring one inside to get Iron.',
    'Each Iron deposit inside your borders supplies 2 Iron, 3 with a Mine.',
  ]);
  expect(tip.querySelector('.supply-tip')!.lastElementChild!.textContent).toBe('Each Iron deposit inside your borders supplies 2 Iron, 3 with a Mine.');
});

it('an unrevealed resource says what reveals it', () => {
  expect(supplySummary(iron({ revealed: false }))).toBe('Iron: revealed by Iron Working');
});

it('the tooltip lists deposits, what needs them, held builds and idle buildings or units', () => {
  const html = renderToStaticMarkup(<SupplyTip s={iron({
    used: { total: 7, parts: [['Forge in Lugano', 1], ['Pikeman ×6', 6]] }, idle: ['Pikeman', 'Forge in Bern'], held: ['Forge in Bern'], spare: -2,
  })} />);
  for (const text of ['Iron near Lugano, with a Mine', 'Iron near Bern', 'Forge in Lugano', 'Pikeman ×6', 'Saved for the Forge in Bern', 'Idle, newest first:', 'Idle buildings yield nothing, and idle units fight 25% weaker until supply returns.', 'Short by 2']) {
    expect(html).toContain(text);
  }
  expect(html.replace(/<[^>]*>/g, '')).not.toMatch(/stockpile|stored|a turn|\busers?\b/i);
});

it('says what the spare can still pay for in the current era', () => {
  const text = (html: string) => html.replace(/<[^>]*>/g, '');
  const classical = text(renderToStaticMarkup(<SupplyTip s={iron()} era={1} />));
  const medieval = text(renderToStaticMarkup(<SupplyTip s={iron({ spare: 3 })} era={2} />));
  expect(classical).toContain('Enough for one more of these: Phalangites, Composite Archers, Cataphracts, Forges or Siege.');
  expect(medieval).toContain('Enough for 3 more Pikemen, Crossbowmen, Knights, Universities, Forges or Siege, in any mix.');
  const none = text(renderToStaticMarkup(<SupplyTip s={iron({ spare: 0 })} era={2} />));
  expect(none).toContain('Spare0Bring another Iron deposit inside your borders');
});

it('lists where the supply goes, unit by kind and building by city, each with a way to show it on the map', () => {
  const view = {
    me: 0, players: [{ id: 0, faction: 'Athens' }],
    cities: [{ id: 1, owner: 0, name: 'Bern', pos: { q: 2, r: 2 } }, { id: 2, owner: 0, name: 'Lugano', pos: { q: 5, r: 3 } }],
    units: [
      { id: 10, owner: 0, kind: 'Pikeman', pos: { q: 1, r: 1 } },
      { id: 11, owner: 0, kind: 'Pikeman', pos: { q: 3, r: 1 } },
      { id: 12, owner: 0, kind: 'Spearman', pos: { q: 4, r: 1 }, siege: true },
      { id: 13, owner: 1, kind: 'Pikeman', pos: { q: 9, r: 9 } },
    ],
    aircraft: [],
  } as unknown as PlayerView;
  const s = iron({ used: { total: 4, parts: [['Forge in Lugano', 1], ['Pikeman ×2', 2], ['Spearman with Siege', 1]] }, held: ['Forge in Bern'], spare: 1 });
  const used = usedEntries(view, s);
  expect(used.map((e) => [e.label, e.count, e.targets.map((t) => `${t.kind}${t.id}`).join(' ')])).toEqual([
    ['Forge in Lugano', 1, 'city2'], ['Pikemen', 2, 'unit10 unit11'], ['Spearman with Siege', 1, 'unit12'],
  ]);
  expect(heldEntries(view, s)[0].targets).toEqual([{ kind: 'city', id: 1, hex: { q: 2, r: 2 } }]);
  const host = document.createElement('div');
  host.innerHTML = renderToStaticMarkup(<SupplyTip s={s} used={{ users: used, held: heldEntries(view, s) }} view={view} era={2} />);
  expect(host.querySelector('.supply-used .bd-title')!.textContent).toBe('Where your Iron goes');
  const rows = [...host.querySelectorAll('.supply-user')].map((r) => r.textContent);
  expect(rows).toEqual(['Forge in Lugano1Show on map', 'Pikemen2Show next on map', 'Spearman with Siege1Show on map', 'Saved for the Forge in Bern1Show on map']);
  // In a shortage, the idle ones are counted on their own row (and found first), not in a second list.
  const short = usedEntries({ ...view, units: view.units.map((u) => (u.id === 11 ? { ...u, unsupplied: 'Iron' } : u)) } as PlayerView, { ...s, idle: ['Pikeman'], spare: -1 });
  expect(short[1]).toMatchObject({ label: 'Pikemen', idle: 1 });
  expect(short[1].targets[0].id).toBe(11);
  host.innerHTML = renderToStaticMarkup(<SupplyTip s={{ ...s, idle: ['Pikeman'], spare: -1 }} used={{ users: short, held: [] }} view={view} era={2} />);
  expect(host.querySelector('.supply-user')!.parentElement!.textContent).toContain('Pikemen, 1 idle2');
  expect(host.textContent).not.toContain('Idle, newest first');
  host.innerHTML = renderToStaticMarkup(<SupplyTip s={iron({ used: { total: 0, parts: [] } })} used={{ users: [], held: [] }} view={view} />);
  expect(host.textContent).toContain('Nothing uses your Iron yet.');
});

it('the top bar chip shows painted art from 24 px up, so Iron and Coal read apart without their names', () => {
  const iron = renderToStaticMarkup(<SupplyIcon resource="Iron" size={24} />);
  const coal = renderToStaticMarkup(<SupplyIcon resource="Coal" size={24} />);
  for (const [markup, name] of [[iron, 'Iron'], [coal, 'Coal']]) {
    expect(markup).toContain('supply-art');
    expect(markup).toContain('width="24"');
    expect(markup).toContain(`alt="${name}"`);
  }
  expect(iron).not.toBe(coal.replace('Coal', 'Iron'));
});

it('uses painted medallions in small chips too, including the new late resources', () => {
  for (const resource of ['Iron', 'Niter', 'Oil', 'Silicon', 'Steel', 'Machines']) {
    const chip = renderToStaticMarkup(<SupplyIcon resource={resource} size={16} />);
    expect(chip).toContain('supply-art');
    expect(chip).toContain(`alt="${resource}"`);
  }
  expect(renderToStaticMarkup(<SupplyTip s={iron()} />)).toContain('amt-iron');
});

it('each idle entry with a place offers Show on map; one without a place does not', () => {
  const html = renderToStaticMarkup(<SupplyTip s={iron({ used: { total: 7, parts: [['Pikeman ×7', 7]] }, idle: ['Pikeman', 'Forge in Bern'], spare: -1 })}
    idleEntries={[{ label: 'Pikeman', hex: null }, { label: 'Forge in Bern', hex: { q: 1, r: 2 } }]} />);
  expect(html.match(/Show on map/g)).toHaveLength(1);
  expect(html).toContain('Forge in Bern</span><button');
});

// ---- Each era is defined by its resource: the era chip, the missing alert, who holds the deposits ----
import type { Order, PlayerView, Resource } from '../types';
import { SupplyChips, chipSupplies, holdersText, isMissing, missingText } from './SupplyChips';
import { depositHolders, eraResource, idleEntries, lackedResources, listEmpires, needText, unitNeed } from '../resources';
import { hexAt } from '../hex';
import { placeName } from '../empires';

const supplyOf = (resource: Resource, over: Partial<SupplyView> = {}): SupplyView => ({
  resource, revealed: true, revealed_by: null, supplied: { total: 0, parts: [] }, used: { total: 0, parts: [] }, idle: [], held: [], spare: 0, ...over,
});

/** A view of seat 0 in `era` (0-based), with a city, these supplies, and tiles that hold deposits for the holder lines. */
function eraView(era: number, supply: SupplyView[], tiles: { resource: Resource; owner: number | null }[] = [], units: Partial<PlayerView['units'][number]>[] = [], cities = [{ id: 1, owner: 0, name: 'Astra', pos: { q: 0, r: 0 } }]): PlayerView {
  return {
    me: 0, width: 8, height: 8, research: { era, known: [] },
    players: [
      { id: 0, name: 'Ada', faction: 'India', team: 0, era: era + 1, alive: true },
      { id: 1, name: 'AI 2', faction: 'Byzantium', team: 1, era: 3, alive: true },
      { id: 2, name: 'AI 3', faction: 'Celts', team: 2, era: 3, alive: true },
    ],
    supply, units, cities,
    tiles: tiles.map((t) => ({ explored: true, visible: true, terrain: 'Plains', resource: t.resource, owner: t.owner })),
  } as unknown as PlayerView;
}

it('the era table gives each era its resource', () => {
  expect(([0, 1, 2, 3, 4, 5, 6, 7, 8] as const).map(eraResource)).toEqual([null, 'Iron', 'Iron', 'Niter', 'Coal', 'Oil', 'Oil', 'Oil', 'Silicon']);
});

it('there is no supply chip before the first city', () => {
  expect(chipSupplies(eraView(0, [supplyOf('Iron')], [], [], []))).toEqual([]);
  expect(chipSupplies(eraView(0, [supplyOf('Iron')])).map((s) => s.resource)).toEqual(['Iron']);
});

it('the era comes from the research view, 0-based, not the public player era', () => {
  const view = eraView(2, [supplyOf('Iron'), supplyOf('Niter')]);
  view.players[0].era = 4; // a lagging or ahead public value must not matter
  expect(chipSupplies(view).map((s) => s.resource)).toEqual(['Iron', 'Niter']);
});

it('the top bar shows only revealed resources: no chip for one the viewer cannot see yet', () => {
  const all = ['Iron', 'Niter', 'Coal', 'Oil', 'Silicon'].map((r) => supplyOf(r as Resource, { revealed: r === 'Iron' || r === 'Niter', supplied: { total: 2, parts: [[`${r} near Bern`, 2]] }, used: { total: 1, parts: [] }, spare: 1 }));
  expect(chipSupplies(eraView(3, all)).map((s) => s.resource)).toEqual(['Iron', 'Niter']);
  expect(chipSupplies(eraView(4, all)).map((s) => s.resource)).toEqual(['Iron', 'Niter']);
  const hiddenNiter = all.map((s) => s.resource === 'Niter' ? { ...s, revealed: false } : s);
  expect(chipSupplies(eraView(4, hiddenNiter)).map((s) => s.resource)).toEqual(['Iron']);
  const html = renderToStaticMarkup(<SupplyChips view={eraView(4, hiddenNiter)} />);
  expect(html).not.toContain('revealed by');
  expect(html).not.toContain('supply-coal');
});

it('an Industrial empire gives Iron, Niter, Coal and Oil separate chips with spare over total', () => {
  const supplies = [
    supplyOf('Iron', { supplied: { total: 9, parts: [] }, used: { total: 8, parts: [] }, held: ['University in Pylos'], spare: 0 }),
    supplyOf('Niter', { supplied: { total: 3, parts: [] }, used: { total: 1, parts: [] }, spare: 2 }),
    supplyOf('Coal', { supplied: { total: 4, parts: [] }, used: { total: 5, parts: [] }, idle: ['Industrial Infantry'], spare: -1 }),
    supplyOf('Oil', { supplied: { total: 2, parts: [] }, used: { total: 1, parts: [] }, spare: 1 }),
    supplyOf('Silicon', { revealed: false }),
  ];
  const view = eraView(4, supplies);
  expect(chipSupplies(view).map((s) => s.resource)).toEqual(['Iron', 'Niter', 'Coal', 'Oil']);
  const root = document.createElement('div');
  root.innerHTML = renderToStaticMarkup(<SupplyChips view={view} />);
  expect(root.querySelectorAll('.supply-stat')).toHaveLength(4);
  expect(root.querySelector('.supply-iron')?.classList.contains('supply-short')).toBe(false);
  expect(root.querySelector('.supply-coal')?.classList.contains('supply-era')).toBe(true);
  expect(root.querySelector('.supply-coal')?.classList.contains('supply-short')).toBe(true);
  expect(root.querySelector('[data-testid="supply-Iron"]')?.textContent).toBe('0/9');
  expect(root.querySelector('[data-testid="supply-Niter"]')?.textContent).toBe('2/3');
  expect(root.querySelector('[data-testid="supply-Coal"]')?.textContent).toBe('0/4');
  expect(root.querySelector('[data-testid="supply-Oil"]')?.textContent).toBe('1/2');
  expect(root.textContent).not.toContain('Your other supplies');
});

it('the era resource is missing when none is supplied and something waits on it', () => {
  const view = eraView(3, [], [], [{ id: 1, owner: 0, kind: 'Pikeman', upgrade_need: 'Niter', upgrade_supply_blocker: 'No Niter to spare' }]);
  view.research.known.push('Gunpowder');
  expect(isMissing(view, supplyOf('Niter'))).toBe(true);
  expect(isMissing(eraView(3, []), supplyOf('Niter'))).toBe(false);
  expect(isMissing(eraView(3, []), supplyOf('Niter', { held: ['Bank in Bern'] }))).toBe(true);
  expect(isMissing(eraView(3, []), supplyOf('Niter', { used: { total: 1, parts: [] }, idle: ['Bank in Bern'] }))).toBe(true);
  expect(isMissing(eraView(3, []), supplyOf('Niter', { supplied: { total: 2, parts: [] }, held: ['Bank in Bern'] }))).toBe(false);
  expect(isMissing(eraView(3, []), supplyOf('Niter', { revealed: false, held: ['Bank in Bern'] }))).toBe(false);
});

it('keeps a revealed 0/0 supply neutral when only future upgrades could use it', () => {
  const view = eraView(4, [supplyOf('Niter'), supplyOf('Oil')], [], [
    { id: 1, owner: 0, kind: 'Pikeman', upgrade_need: 'Niter', upgrade_supply_blocker: 'No Niter to spare' },
    { id: 2, owner: 0, kind: 'Cavalry', upgrade_need: 'Oil', upgrade_supply_blocker: 'No Oil to spare' },
  ]);
  const container = document.createElement('div');
  container.innerHTML = renderToStaticMarkup(<SupplyChips view={view} />);
  for (const resource of ['niter', 'oil']) {
    const chip = container.querySelector(`.supply-${resource}`);
    expect(chip).not.toBeNull();
    expect(chip?.classList.contains('supply-short')).toBe(false);
    expect(chip?.querySelector('.supply-alert')).toBeNull();
  }
  view.research.known.push('Gunpowder', 'Combustion');
  expect(isMissing(view, supplyOf('Niter'))).toBe(true);
  expect(isMissing(view, supplyOf('Oil'))).toBe(true);
  container.innerHTML = renderToStaticMarkup(<SupplyChips view={view} />);
  expect(container.querySelector('.supply-niter')?.classList.contains('supply-short')).toBe(true);
  expect(container.querySelector('.supply-oil')?.classList.contains('supply-short')).toBe(true);
});

it('counts unmet deposit holders without naming them or counting their deposits as separate empires', () => {
  const view = eraView(3, [], [1, 1, 2].map((owner) => ({ resource: 'Niter', owner })));
  view.team = 0;
  view.diplomacy = { met: [], relations: [] } as unknown as PlayerView['diplomacy'];
  expect(holdersText(view, 'Niter')).toBe('2 unknown empires hold 3 Niter deposits you have seen.');
  view.diplomacy!.met = [1];
  expect(holdersText(view, 'Niter')).toBe('Byzantium and an unknown empire hold 3 Niter deposits you have seen.');
});

it('the missing alert names who needs it and who holds the deposits you have seen', () => {
  expect(missingText('Niter')).toBe('Missing Niter: your gunpowder units and Banks need it.');
  expect(missingText(eraResource(8)!)).toBe(`Missing ${eraResource(8)}: your Future units need it.`);
  const view = eraView(3, [], [{ resource: 'Niter', owner: 1 }, { resource: 'Niter', owner: 1 }, { resource: 'Niter', owner: 2 }, { resource: 'Niter', owner: null }, { resource: 'Iron', owner: 1 }, { resource: 'Niter', owner: 0 }]);
  const survey = depositHolders(view, 'Niter');
  expect(survey).toMatchObject({ empires: ['Byzantium', 'Celts'], held: 3, unclaimed: 1, nearestUnclaimed: hexAt(3, 8) });
  expect(survey.nearest).not.toBeNull();
  const place = placeName(view, hexAt(3, 8));
  expect(place).toMatch(/ of Astra$/);
  expect(holdersText(view, 'Niter')).toBe(`One Niter deposit is unclaimed, ${place}. Byzantium and the Celts hold 3 other Niter deposits.`);
  expect(holdersText(eraView(3, [], [{ resource: 'Niter', owner: 2 }]), 'Niter')).toBe('The Celts hold 1 Niter deposit you have seen.');
  expect(holdersText(eraView(3, [], [{ resource: 'Niter', owner: 1 }]), 'Niter')).toBe('Byzantium holds 1 Niter deposit you have seen.');
  expect(holdersText(eraView(3, [], [{ resource: 'Niter', owner: null }, { resource: 'Niter', owner: null }]), 'Niter')).toMatch(/^2 Niter deposits are unclaimed, the nearest one .*Astra\.$/);
  expect(holdersText(eraView(3, [], [{ resource: 'Niter', owner: null }]), 'Niter')).toMatch(/^One Niter deposit is unclaimed, .*Astra\.$/);
  expect(holdersText(eraView(3, []), 'Niter')).toBe('You have seen no Niter deposit yet. Explore for one.');
  expect(listEmpires(['Celts', 'Sparta', 'Mongols'])).toBe('the Celts, Sparta and the Mongols');
});

it('the chip shows the alert mark and the tooltip leads with the missing line when the era resource is missing', () => {
  const view = eraView(3, [supplyOf('Niter', { used: { total: 1, parts: [['Bank in Bern', 1]] }, idle: ['Bank in Bern'], spare: -1 })], [{ resource: 'Niter', owner: 1 }]);
  const html = renderToStaticMarkup(<SupplyChips view={view} />);
  expect(html).toContain('supply-missing');
  expect(html).toContain('Missing Niter');
  expect(html).toContain('data-testid="supply-Niter"');
  expect(html).toContain('supply-era');
  const calm = renderToStaticMarkup(<SupplyChips view={eraView(3, [supplyOf('Niter', { supplied: { total: 2, parts: [['Niter near Bern', 2]] }, used: { total: 1, parts: [['Bank in Bern', 1]] }, spare: 1 })])} />);
  expect(calm).not.toContain('supply-missing');
  expect(calm).not.toContain('supply-short');
});

it('lacked resources are the revealed ones with none supplied, or short', () => {
  const lacked = lackedResources([supplyOf('Iron'), supplyOf('Niter', { revealed: false }), supplyOf('Coal', { supplied: { total: 2, parts: [] }, idle: ['Factory in Bern'] })]);
  expect([...lacked].sort()).toEqual(['Coal', 'Iron']);
});

it('the missing tooltip is titled "Missing Niter", not "0 of 0 Niter at work", and offers Show on map to the nearest deposit', () => {
  const s = supplyOf('Niter', { used: { total: 1, parts: [['Bank in Bern', 1]] }, idle: ['Bank in Bern'], spare: -1 });
  const html = renderToStaticMarkup(<SupplyTip s={s} missing={{ users: 'Your gunpowder units and Banks need it.', holders: 'Byzantium holds 1 Niter deposit you have seen.', target: { q: 3, r: 1 } }} />);
  expect(html).toContain('Missing Niter, 1 idle');
  expect(html).not.toMatch(/0 of 0|at work/);
  // One red paragraph: the title counts the idle, and what idling costs comes after the numbers.
  expect(html.match(/supply-short-note/g)).toHaveLength(1);
  expect(html).not.toContain('Short of Niter');
  expect(html.indexOf('25% weaker')).toBeGreaterThan(html.indexOf('Short by 1'));
  expect(html).toContain('Your gunpowder units and Banks need it.');
  // Who holds the deposits is its own line, not in red.
  expect(html).toContain('<div class="bd-note supply-missing-note">Byzantium holds 1 Niter deposit you have seen.');
  expect(html).toContain('Show on map');
  // It says which ones are idle, and having none is said once: who holds the deposits is the step.
  expect(html).toContain('What needs Niter');
  expect(html).not.toContain('Where your Niter goes');
  expect(html).toContain('Bank in Bern');
  expect(html).not.toContain('No Niter deposit inside your borders yet');
  const unseen = renderToStaticMarkup(<SupplyTip s={s} missing={{ users: 'x', holders: 'You have seen no Niter deposit yet. Explore for one.', target: null }} />);
  expect(unseen).not.toContain('Show on map');
  // Missing only for an upgrade: nothing to list and nothing to sum.
  const upgrade = renderToStaticMarkup(<SupplyTip s={supplyOf('Niter')} missing={{ users: 'x', holders: 'y', target: { q: 3, r: 1 } }} />);
  expect(upgrade).toContain('Missing Niter');
  expect(upgrade).not.toMatch(/Where your|What needs|Nothing uses|Spare/);
});

it('names occupation and pillage on the affected deposit and clears each reason when supply returns', () => {
  const row = (blocked: boolean, pillaged: boolean, supply: number) => depositRows(iron({
    deposits: [{ hex: { q: 1, r: 2 }, city: null, mined: !pillaged, blocked, pillaged, supply }],
    supplied: { total: supply, parts: [['Iron', supply]] },
  }), { cities: [] }).parts[0];
  expect(row(true, false, 0)).toEqual(['Iron with a Mine, in your land (occupied by the enemy)', 0]);
  expect(row(true, true, 0)).toEqual(['Iron, in your land (pillaged and occupied by the enemy)', 0]);
  expect(row(false, true, 2)).toEqual(['Iron, in your land (pillaged)', 2]);
  expect(row(false, false, 3)).toEqual(['Iron with a Mine, in your land', 3]);
});

it('deposit labels name the resource’s own works', () => {
  const oil = supplyOf('Oil', { supplied: { total: 3, parts: [['Oil near Lugano, with an Oil Well', 3]] } });
  expect(renderToStaticMarkup(<SupplyTip s={oil} />)).toContain('with an Oil Well');
  const empty = document.createElement('div');
  empty.innerHTML = renderToStaticMarkup(<SupplyTip s={supplyOf('Oil')} />);
  expect(empty.textContent).toContain('Bring one inside to get Oil.');
  expect(empty.textContent).toContain('with an Oil Well');
});

it('the Oil shortage names aircraft and routes an idle plane to its hangar city', () => {
  const oil = supplyOf('Oil', { used: { total: 1, parts: [['Bomber', 1]] }, idle: ['Bomber'], spare: -1 });
  const view = eraView(5, [oil]);
  view.aircraft = [{ id: 900, owner: 0, kind: 'Bomber', city: 1, hp: 100, unsupplied: 'Oil' }];
  expect(missingText('Oil')).toContain('aircraft');
  expect(idleEntries(view, oil)).toEqual([{ label: 'Bomber', hex: view.cities[0].pos }]);
  expect(renderToStaticMarkup(<SupplyTip s={oil} idleEntries={idleEntries(view, oil)} />)).toContain('Show on map');
});

it('the build card reads aircraft Oil from the generated core rules', () => {
  expect(unitNeed('Fighter')).toBe('Oil');
  expect(unitNeed('Bomber')).toBe('Oil');
  expect(needText(unitNeed('Bomber')!)).toBe('Uses 1 Oil');
});

// #1656: the Levy's row stays in the table so the sum reconciles, and the advice blames the Levy, not a missing Mine.
const levied = (resource: 'Coal' | 'Oil', until: number | null) => {
  const s: SupplyView = {
    resource, revealed: true, revealed_by: null,
    supplied: { total: 0, parts: [[`${resource} near Lucerne, with a Mine`, 3], [`${resource} near Lucerne, with a Mine`, 3], ['Given up for the Levy until turn 170', -6]] },
    deposits: [{ hex: { q: 3, r: 4 }, city: 1, mined: true, supply: 3 }, { hex: { q: 5, r: 4 }, city: 1, mined: true, supply: 3 }],
    used: { total: 2, parts: [['Cavalry ×2', 2]] }, idle: ['Cavalry', 'Cavalry'], held: [], spare: -2,
  };
  const view = { cities: [], me: 0, players: [{ id: 0, faction: 'Switzerland', levy: until === null ? null : { until, resources: [resource] } }] } as unknown as Parameters<typeof SupplyTip>[0]['view'];
  return { s, view };
};

it.each(['Coal', 'Oil'] as const)('under a Levy the %s table keeps the Levy row and the advice names the Levy', (resource) => {
  const { s, view } = levied(resource, 169);
  const b = depositRows(s, view);
  expect(b.parts.map(([, v]) => v)).toEqual([3, 3, -6]);
  expect(b.parts.reduce((n, [, v]) => n + v, 0)).toBe(b.total);
  const tip = document.createElement('div');
  tip.innerHTML = renderToStaticMarkup(<SupplyTip s={s} view={view} missing={{ users: 'Cavalry need it.', holders: `The Levy takes all your ${resource} until turn 170.`, target: null }} />);
  expect(tip.textContent).toContain('Given up for the Levy until turn 170−6');
  expect(tip.textContent).toContain(`The Levy takes all your ${resource} until turn 170.`);
  expect(tip.textContent).not.toMatch(/Bring (a|an|another) .* deposit/);
  expect(supplySummary({ ...s, idle: [] }, levyUntil(view!, s))).toBe(`${resource}: the Levy takes all your ${resource} until turn 170`);
  expect(spareText({ ...s, idle: [] }, 6, 'Switzerland', levyUntil(view!, s))).toBe(`The Levy takes all your ${resource} until turn 170.`);
});

it('once the Levy ends the ordinary shortage advice returns', () => {
  const { s, view } = levied('Coal', null);
  expect(levyUntil(view!, s)).toBeNull();
  expect(spareText({ ...s, supplied: { total: 6, parts: s.supplied.parts.slice(0, 2) }, spare: 0 }, 6, 'Switzerland', levyUntil(view!, s))).toBe('Bring another Coal deposit inside your borders, or build a Mine on one for +1 Coal.');
});

it('under a Levy an import-only supply keeps its signed rows and the advice names the Levy', () => {
  const { s: base, view } = levied('Coal', 169);
  const s: SupplyView = { ...base, deposits: undefined, supplied: { total: 0, parts: [['Imported from Rome (20 turns)', 2], ['Given up for the Levy until turn 170', -2]] } };
  expect(levyUntil(view!, s)).toBe(170);
  const b = depositRows(s, view);
  expect(b.parts.map(([, v]) => v)).toEqual([2, -2]);
  const tip = document.createElement('div');
  tip.innerHTML = renderToStaticMarkup(<SupplyTip s={s} view={view} />);
  expect(tip.textContent).toContain('Imported from Rome (20 turns)+2');
  expect(tip.textContent).toContain('Given up for the Levy until turn 170−2');
  expect(tip.textContent).not.toMatch(/Bring (a|an|another) .* deposit/);
  expect(spareText({ ...s, idle: [] }, 6, 'Switzerland', levyUntil(view!, s))).toBe('The Levy takes all your Coal until turn 170.');
  // Once the Levy ends the import supplies again and the ordinary advice returns.
  const { view: after } = levied('Coal', null);
  expect(levyUntil(after!, { ...s, supplied: { total: 2, parts: s.supplied.parts.slice(0, 1) } })).toBeNull();
});

it('a supply leased out in full says so, and names the Mine that would add some', () => {
  const { s: base, view } = levied('Coal', null);
  const s: SupplyView = { ...base, idle: [], spare: 0, supplied: { total: 0, parts: [['Coal near Bern', 2], ['Exported to Rome (20 turns)', -2]] } };
  expect(supplySummary(s, levyUntil(view!, s))).toBe('Coal: all of it is leased out');
  // The missing alert names the lease; with no source at all it says who holds the deposits.
  expect(takenText(view!, s)).toBe('All your Coal is leased out.');
  expect(takenText(view!, { ...s, supplied: { total: 0, parts: [] } })).toBeNull();
  expect(spareText(s, 6, 'Switzerland', levyUntil(view!, s))).toBe('Bring another Coal deposit inside your borders, or build a Mine on one for +1 Coal.');
});

it('a Levy with nothing to take keeps the ordinary no-source advice', () => {
  const { s: base, view } = levied('Coal', 169);
  const s: SupplyView = { ...base, deposits: undefined, supplied: { total: 0, parts: [] } };
  expect(levyUntil(view!, s)).toBeNull();
  expect(spareText({ ...s, idle: [] }, 6, 'Switzerland', levyUntil(view!, s))).toBe('Bring a Coal deposit inside your borders.');
});

it('top-bar supply chips and tooltips reflect builds, upgrades, Siege, buys, and disbands queued this turn (#3347)', () => {
  const musket = { kind: 'Unit' as const, unit: 'Musketman' as const };
  const granary = { kind: 'Building' as const, building: 'Granary' as const };
  const bank = { kind: 'Building' as const, building: 'Bank' as const };
  const makeView = (niterSpare = 2, ironSpare = 2, bernProducing: typeof musket | typeof bank | null = null, held: string[] = []): PlayerView => ({
    me: 0, width: 8, height: 8,
    economy: { gold: 500, gold_per_turn: { total: 10, parts: [] }, science_per_turn: { total: 10, parts: [] } },
    research: { era: 3, known: ['IronWorking', 'Gunpowder'] },
    players: [{ id: 0, name: 'Ada', faction: 'India', team: 0, era: 4, alive: true }],
    supply: [
      supplyOf('Iron', { supplied: { total: 4, parts: [['Iron near Bern', 4]] }, used: { total: 2, parts: [['Pikeman ×2', 2]] }, spare: ironSpare }),
      supplyOf('Niter', { supplied: { total: 2, parts: [['Niter near Bern', 2]] }, used: { total: 0, parts: [] }, held, spare: niterSpare }),
    ],
    units: [
      { id: 10, owner: 0, kind: 'Pikeman', pos: { q: 1, r: 0 }, upgrade_to: 'Musketman', upgrade_need: 'Niter', upgrade_cost: 80, upgrade_breakdown: { total: 80, parts: [['Base upgrade Gold', 80]] } },
      { id: 11, owner: 0, kind: 'Pikeman', pos: { q: 2, r: 0 }, upgrade_to: 'Musketman', upgrade_need: 'Niter', upgrade_cost: 80, upgrade_breakdown: { total: 80, parts: [['Base upgrade Gold', 80]] } },
      { id: 12, owner: 0, kind: 'Pikeman', pos: { q: 3, r: 0 }, upgrade_to: 'Musketman', upgrade_need: 'Niter', upgrade_cost: 80, upgrade_breakdown: { total: 80, parts: [['Base upgrade Gold', 80]] }, siege_offer: { price: { total: 60, parts: [['Siege', 60]] }, blocker: null } },
    ],
    cities: [
      { id: 1, owner: 0, name: 'Bern', pos: { q: 0, r: 0 }, detail: { producing: bernProducing, options: [{ item: musket, supply_need: 'Niter', resource_blocker: null, buy_cost: 120 }, { item: bank, supply_need: 'Niter', resource_blocker: null, buy_cost: 150 }, { item: granary, supply_need: null, resource_blocker: null, buy_cost: 80 }] } },
      { id: 2, owner: 0, name: 'Zurich', pos: { q: 4, r: 0 }, detail: { producing: null, options: [{ item: musket, supply_need: 'Niter', resource_blocker: null, buy_cost: 120 }] } },
      { id: 3, owner: 0, name: 'Geneva', pos: { q: 6, r: 0 }, detail: { producing: null, options: [{ item: musket, supply_need: 'Niter', resource_blocker: null, buy_cost: 120 }] } },
    ],
    tiles: [],
  }) as unknown as PlayerView;

  const view = makeView();
  // Queuing 2 cities to build Musketmen drops Niter from 2/2 -> 1/2 -> 0/2.
  const oneBuild: Order[] = [{ type: 'SetProductionQueue', city: 1, queue: [musket] }];
  const twoBuilds: Order[] = [...oneBuild, { type: 'SetProductionQueue', city: 2, queue: [musket] }];
  const renderChips = (orders: Order[], errors: { index: number; message: string }[] = []) => {
    const root = document.createElement('div');
    root.innerHTML = renderToStaticMarkup(<SupplyChips view={view} orders={orders} errors={errors} />);
    return root;
  };
  expect(renderChips([]).querySelector('[data-testid="supply-Niter"]')?.textContent).toBe('2/2');
  expect(renderChips(oneBuild).querySelector('[data-testid="supply-Niter"]')?.textContent).toBe('1/2');
  const zeroRoot = renderChips(twoBuilds);
  expect(zeroRoot.querySelector('[data-testid="supply-Niter"]')?.textContent).toBe('0/2');
  expect(zeroRoot.querySelector('[data-testid="supply-Niter"]')?.getAttribute('data-spare')).toBe('0');
  expect(zeroRoot.querySelector('.supply-niter')?.classList.contains('supply-short')).toBe(true);

  // Hover summary and tooltip breakdown explain both queued builds and show 0 spare.
  const niterChip = supplyChip(view, view.supply![1]!, twoBuilds, []);
  expect(niterChip.summary).toContain('2 queued this turn, 0 to spare');
  const tipHtml = renderToStaticMarkup(niterChip.tip);
  expect(tipHtml).toContain('Queued: Musketman in Bern');
  expect(tipHtml).toContain('Queued: Musketman in Zurich');
  expect(tipHtml).toContain('<span>Spare</span><span>0</span>');
  expect(tipHtml.replace(/<[^>]*>/g, '')).not.toMatch(/stockpile|stored|a turn|\busers?\b/i);

  // Rejected orders do not consume supply.
  expect(renderChips(twoBuilds, [{ index: 1, message: 'No Niter to spare' }]).querySelector('[data-testid="supply-Niter"]')?.textContent).toBe('1/2');

  // Queuing 2 Pikeman -> Musketman upgrades commits 2 Niter (2/2 -> 0/2) and frees 2 Iron (2/4 -> 4/4).
  const twoUpgrades: Order[] = [{ type: 'UpgradeUnit', unit: 10 }, { type: 'UpgradeUnit', unit: 11 }];
  const upRoot = renderChips(twoUpgrades);
  expect(upRoot.querySelector('[data-testid="supply-Niter"]')?.textContent).toBe('0/2');
  expect(upRoot.querySelector('[data-testid="supply-Iron"]')?.textContent).toBe('4/4');
  const ironChip = supplyChip(view, view.supply![0]!, twoUpgrades, []);
  expect(ironChip.summary).toContain('2 freed this turn, 4 to spare');
  expect(renderToStaticMarkup(ironChip.tip)).toContain('Upgrading Pikeman to Musketman');

  // Equipping Siege takes 1 Iron; disbanding a Pikeman frees 1 Iron.
  const siegeAndDisband: Order[] = [{ type: 'UpgradeSiege', unit: 12 }, { type: 'DisbandUnit', unit: 10 }];
  expect(renderChips(siegeAndDisband).querySelector('[data-testid="supply-Iron"]')?.textContent).toBe('2/4');

  // Removing Siege frees 1 Iron, which another unit's Siege can take in the same turn.
  const siegeView = { ...view, units: view.units.map((u) => u.id === 12 ? { ...u, siege: true } : u) } as PlayerView;
  const removal = supplyChip(siegeView, siegeView.supply![0]!, [{ type: 'RemoveSiege', unit: 12 }], []);
  expect(removal.fraction).toBe('3/4');
  expect(renderToStaticMarkup(removal.tip)).toContain('Removing Siege from');
  expect(supplyChip(siegeView, siegeView.supply![0]!, [{ type: 'RemoveSiege', unit: 12 }, { type: 'UpgradeSiege', unit: 10 }], []).fraction).toBe('2/4');

  // Switching a city off a start-of-turn held build frees its supply and removes the stale held row.
  const heldView = makeView(1, 2, musket, ['Musketman in Bern']);
  const switchOff: Order[] = [{ type: 'SetProductionQueue', city: 1, queue: [granary] }];
  const freedChip = supplyChip(heldView, heldView.supply![1]!, switchOff, []);
  expect(freedChip.fraction).toBe('2/2');
  expect(renderToStaticMarkup(freedChip.tip)).not.toContain('Saved for the Musketman in Bern');

  // Buying a Building the city is already constructing does not double-count supply.
  const bankHeldView = makeView(1, 2, bank, ['Bank in Bern']);
  const buyActiveBank: Order[] = [{ type: 'BuyItem', city: 1, item: bank }];
  expect(supplyChip(bankHeldView, bankHeldView.supply![1]!, buyActiveBank, []).fraction).toBe('1/2');
  // Buying a Unit while also building one takes 1 extra supply.
  const buyMusket: Order[] = [{ type: 'BuyItem', city: 1, item: musket }];
  expect(supplyChip(heldView, heldView.supply![1]!, buyMusket, []).fraction).toBe('0/2');
});

it('distinguishes an unguarded Occupied outpost deposit from an enemy-blocked tile, both with and without demand', () => {
  const outpostPos = { q: 5, r: 5 };
  const baseView = {
    me: 0,
    team: 0,
    width: 12,
    height: 12,
    players: [{ id: 0, team: 0, faction: 'Switzerland' }],
    tiles: [],
    cities: [{ id: 2, owner: 0, name: 'Lausanne', pos: outpostPos, detail: { options: [] } }],
    units: [],
    aircraft: [],
    research: { era: 2, known: ['IronWorking'] },
  } as unknown as PlayerView;
  const s = iron({
    deposits: [{ hex: outpostPos, city: 2, mined: true, blocked: false, unguarded_outpost: true, supply: 0 }],
    supplied: { total: 0, parts: [['Iron near Lausanne (outpost needs garrison)', 0]] },
    used: { total: 0, parts: [] },
    idle: [],
    held: [],
    spare: 0,
  });
  const rows = depositRows(s, baseView);
  expect(rows.parts).toEqual([['Iron with a Mine, Lausanne (outpost needs a garrison)', 0]]);
  expect(rows.parts[0][0]).not.toContain('enemy');

  // Without demand: hover summary and spare advice name garrisoning Lausanne (never "no deposit inside your borders yet").
  expect(supplySummary(s, null, baseView)).toBe('Iron: garrison Lausanne with one of your military units to use its Iron');
  expect(spareText(s, 2, 'Switzerland', null, baseView)).toBe('Garrison Lausanne with one of your military units to use its Iron.');
  const idleTipHtml = renderToStaticMarkup(<SupplyTip s={s} view={baseView} era={2} />);
  expect(idleTipHtml).toContain('Garrison Lausanne with one of your military units to use its Iron.');
  expect(idleTipHtml).not.toContain('no deposit inside your borders yet');

  // With demand (missing resource): chip summary and expanded tip tell the player to garrison Lausanne,
  // never contradicting with "You have seen no Iron deposit yet. Explore for one."
  const shortSupply: SupplyView = {
    ...s,
    used: { total: 1, parts: [['Pikeman ×1', 1]] },
    idle: ['Pikeman'],
    spare: -1,
  };
  const chip = supplyChip(baseView, shortSupply);
  expect(chip.missing).toBe(true);
  expect(chip.summary).toContain('Garrison Lausanne with one of your military units to use its Iron.');
  expect(chip.summary).not.toContain('You have seen no Iron deposit yet');
  const tipHtml = renderToStaticMarkup(chip.tip);
  expect(tipHtml).toContain('Garrison Lausanne with one of your military units to use its Iron.');
  expect(tipHtml).toContain('outpost needs a garrison');
  expect(tipHtml).not.toContain('You have seen no Iron deposit yet');
});

it('explains both enemy occupation and missing garrison when a contested deposit belongs to an unguarded outpost', () => {
  const outpostPos = { q: 5, r: 5 };
  const minePos = { q: 3, r: 7 };
  const baseView = {
    me: 0,
    team: 0,
    width: 12,
    height: 12,
    players: [{ id: 0, team: 0, faction: 'Switzerland' }],
    tiles: [],
    cities: [{ id: 2, owner: 0, name: 'Lausanne', pos: outpostPos, detail: { options: [] } }],
    units: [],
    aircraft: [],
    research: { era: 2, known: ['IronWorking'] },
  } as unknown as PlayerView;
  const contested = iron({
    deposits: [{ hex: minePos, city: 2, mined: true, blocked: true, unguarded_outpost: true, supply: 0 }],
    supplied: { total: 0, parts: [['Iron near Lausanne (enemy on tile)', 0]] },
    used: { total: 0, parts: [] },
    idle: [],
    held: [],
    spare: 0,
  });

  // Deposit row shows both causes.
  const rows = depositRows(contested, baseView);
  expect(rows.parts[0][0]).toContain('(occupied by the enemy; outpost needs a garrison)');

  // Without demand: hover summary and spare advice name clearing the enemy and garrisoning Lausanne.
  const expectedAdvice = 'Clear the enemy from the Iron deposit near Lausanne and garrison Lausanne with one of your military units.';
  expect(supplySummary(contested, null, baseView)).toBe(
    'Iron: clear the enemy from the Iron deposit near Lausanne and garrison Lausanne with one of your military units',
  );
  expect(spareText(contested, 2, 'Switzerland', null, baseView)).toBe(expectedAdvice);
  const idleTipHtml = renderToStaticMarkup(<SupplyTip s={contested} view={baseView} era={2} />);
  expect(idleTipHtml).toContain(expectedAdvice);
  expect(idleTipHtml).not.toContain('Bring an Iron deposit inside your borders');
  expect(idleTipHtml).not.toContain('no deposit inside your borders yet');

  // With demand (missing resource): chip summary and expanded tip name both steps + Show on map,
  // never contradicting with "You have seen no Iron deposit yet. Explore for one."
  const shortContested: SupplyView = {
    ...contested,
    used: { total: 1, parts: [['Pikeman ×1', 1]] },
    idle: ['Pikeman'],
    spare: -1,
  };
  const chip = supplyChip(baseView, shortContested);
  expect(chip.missing).toBe(true);
  expect(chip.summary).toContain(expectedAdvice);
  expect(chip.summary).not.toContain('You have seen no Iron deposit yet');
  expect(chip.tip.props.missing?.target).toEqual(minePos);
  const tipHtml = renderToStaticMarkup(chip.tip);
  expect(tipHtml).toContain(expectedAdvice);
  expect(tipHtml).toContain('occupied by the enemy; outpost needs a garrison');
  expect(tipHtml).toContain('Show on map');
  expect(tipHtml).not.toContain('You have seen no Iron deposit yet');

  // Prefers an unblocked unguarded outpost when both exist.
  const mixed: SupplyView = {
    ...contested,
    deposits: [
      { hex: minePos, city: 2, mined: true, blocked: true, unguarded_outpost: true, supply: 0 },
      { hex: outpostPos, city: 2, mined: true, blocked: false, unguarded_outpost: true, supply: 0 },
    ],
  };
  expect(spareText(mixed, 2, 'Switzerland', null, baseView)).toBe(
    'Garrison Lausanne with one of your military units to use its Iron.',
  );
});

it('pairs two contested outposts strictly with the targeted mine city and prefers 1-step recoveries', () => {
  const lausannePos = { q: 1, r: 10 };
  const lausanneMine = { q: -2, r: 10 };
  const genevaPos = { q: 8, r: 4 };
  const genevaMine = { q: 9, r: 5 };
  const twoCityView = {
    me: 0,
    team: 0,
    width: 16,
    height: 16,
    players: [{ id: 0, team: 0, faction: 'Switzerland' }],
    tiles: [],
    cities: [
      { id: 2, owner: 0, name: 'Lausanne', pos: lausannePos, detail: { options: [] } },
      { id: 3, owner: 0, name: 'Geneva', pos: genevaPos, detail: { options: [] } },
    ],
    units: [],
    aircraft: [],
    research: { era: 2, known: ['IronWorking'] },
  } as unknown as PlayerView;

  const twoContested = iron({
    deposits: [
      { hex: lausanneMine, city: 2, mined: true, blocked: true, unguarded_outpost: true, supply: 0 },
      { hex: genevaMine, city: 3, mined: true, blocked: true, unguarded_outpost: true, supply: 0 },
    ],
    supplied: {
      total: 0,
      parts: [
        ['Iron near Lausanne (enemy on tile)', 0],
        ['Iron near Geneva (enemy on tile)', 0],
      ],
    },
    used: { total: 0, parts: [] },
    idle: [],
    held: [],
    spare: 0,
  });

  // Without demand: pairs strictly with Lausanne (never "Lausanne or Geneva").
  const expectedPaired = 'Clear the enemy from the Iron deposit near Lausanne and garrison Lausanne with one of your military units.';
  expect(supplySummary(twoContested, null, twoCityView)).toBe(
    'Iron: clear the enemy from the Iron deposit near Lausanne and garrison Lausanne with one of your military units',
  );
  expect(spareText(twoContested, 2, 'Switzerland', null, twoCityView)).toBe(expectedPaired);
  expect(spareText(twoContested, 2, 'Switzerland', null, twoCityView)).not.toContain('Geneva');

  // With demand: chip summary, expanded tip, and Show on map all target Lausanne's mine specifically.
  const shortTwoContested: SupplyView = {
    ...twoContested,
    used: { total: 1, parts: [['Pikeman ×1', 1]] },
    idle: ['Pikeman'],
    spare: -1,
  };
  const chipContested = supplyChip(twoCityView, shortTwoContested);
  expect(chipContested.missing).toBe(true);
  expect(chipContested.summary).toContain(expectedPaired);
  expect(chipContested.summary).not.toContain('Geneva');
  expect(chipContested.tip.props.missing?.target).toEqual(lausanneMine);
  expect(renderToStaticMarkup(chipContested.tip)).toContain(expectedPaired);

  // When Lausanne is already garrisoned (enemy-only blocked) while Geneva is contested + unguarded,
  // prefer the 1-step enemy-only deposit at Lausanne (both with and without demand).
  const oneStepBlocked: SupplyView = {
    ...twoContested,
    deposits: [
      { hex: genevaMine, city: 3, mined: true, blocked: true, unguarded_outpost: true, supply: 0 },
      { hex: lausanneMine, city: 2, mined: true, blocked: true, unguarded_outpost: false, supply: 0 },
    ],
  };
  const expectedBlockedOnly = 'Clear the enemy from the Iron deposit near Lausanne to use its Iron.';
  expect(supplySummary(oneStepBlocked, null, twoCityView)).toBe(
    'Iron: clear the enemy from the Iron deposit near Lausanne to use its Iron',
  );
  expect(spareText(oneStepBlocked, 2, 'Switzerland', null, twoCityView)).toBe(expectedBlockedOnly);
  const chipBlocked = supplyChip(twoCityView, {
    ...oneStepBlocked,
    used: { total: 1, parts: [['Pikeman ×1', 1]] },
    idle: ['Pikeman'],
    spare: -1,
  });
  expect(chipBlocked.summary).toContain(expectedBlockedOnly);
  expect(chipBlocked.tip.props.missing?.target).toEqual(lausanneMine);

  // When Geneva is an unblocked unguarded outpost and Lausanne is contested, prefer 1-step Geneva
  // and point Show on map at Geneva's centre.
  const unblockedPreferred: SupplyView = {
    ...twoContested,
    deposits: [
      { hex: lausanneMine, city: 2, mined: true, blocked: true, unguarded_outpost: true, supply: 0 },
      { hex: genevaMine, city: 3, mined: true, blocked: false, unguarded_outpost: true, supply: 0 },
    ],
  };
  const chipUnblocked = supplyChip(twoCityView, {
    ...unblockedPreferred,
    used: { total: 1, parts: [['Pikeman ×1', 1]] },
    idle: ['Pikeman'],
    spare: -1,
  });
  expect(chipUnblocked.summary).toContain('Garrison Geneva with one of your military units to use its Iron.');
  expect(chipUnblocked.tip.props.missing?.target).toEqual(genevaPos);

  // Standard active supply with a blocked extra deposit and no outposts keeps the ordinary fixClause.
  const activeWithBlocked = iron({
    deposits: [
      { hex: lausannePos, city: 2, mined: true, blocked: false, unguarded_outpost: false, supply: 3 },
      { hex: lausanneMine, city: 2, mined: true, blocked: true, unguarded_outpost: false, supply: 0 },
    ],
    supplied: {
      total: 3,
      parts: [
        ['Iron near Lausanne', 3],
        ['Iron near Lausanne (enemy on tile)', 0],
      ],
    },
    used: { total: 3, parts: [['Pikeman ×3', 3]] },
    idle: [],
    held: [],
    spare: 0,
  });
  expect(spareText(activeWithBlocked, 2, 'Switzerland', null, twoCityView)).toBe(
    'Bring another Iron deposit inside your borders, or build a Mine on one for +1 Iron.',
  );
});
