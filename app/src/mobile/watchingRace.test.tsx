// @vitest-environment happy-dom
// Someone watching AI empires has no side (issue 2693): the race pill, the Victory race and the game's end name every
// empire, never "You", and offer nothing only a player can do.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { RULES } from '../data';
import { STRATEGIC_RESOURCES } from '../resources';
import { teamScores, thousands } from '../score';
import { useGame } from '../store';
import { FixtureClient, meetAll } from '../test/fixtureEngine';
import type { PlayerView, ScorePart } from '../types';
import { buildVpModel } from '../vpModel';
import EndGamePlate from './moments/EndGamePlate';
import { RaceLayer } from './pages/race/RaceLayer';
import { MenuSheet } from './sheets/MenuSheet';
import { Hud } from './shell/Hud';

let host: HTMLElement, root: Root, view: PlayerView;
const $ = (id: string) => host.querySelector<HTMLElement>(`[data-testid="${id}"]`);

beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  useGame.setState(useGame.getInitialState(), true);
  const client = new FixtureClient();
  const setup = await client.standardSetup('700040', 'India', 'Byzantium', 'Ada', 'Bo');
  setup.deals = true;
  await client.newGame(setup);
  meetAll(client.debugState());
  view = client.view(0);
  useGame.setState((s) => ({ client, views: [view], humans: [], orders: [[]], errors: [[]], ready: [false], seat: 0, vpExpanded: true, observer: { ...s.observer, active: true, perspective: 'god' } }));
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => { act(() => root.unmount()); host.remove(); vi.unstubAllGlobals(); });

it('the race names every empire, with no relation tag and no Quick deals; a row opens that empire in the ledger', () => {
  act(() => root.render(<RaceLayer view={view} />));
  const names = [...host.querySelectorAll('.m-vr-race .m-vr-name')].map((n) => n.textContent);
  expect(names).toHaveLength(view.standings.length);
  expect(names.join()).toMatch(/India/);
  expect($('race-page')!.textContent).not.toMatch(/\byou\b|\byour\b|Peace|War|Alliance/i);
  expect($('race-tab-deals')).toBeNull();
  for (const team of view.standings.map((s) => s.team)) {
    const row = $(`race-row-${team}`)!, name = row.querySelector('.m-vr-name')!.textContent;
    act(() => row.click());
    // A team's row opens on its first member.
    expect($('ledger-head')!.querySelector('.m-vr-name')!.textContent).toBe(name!.split(' & ')[0]);
    expect($('empire-page')).toBeNull();
    act(() => $('race-tab-race')!.click());
  }
});

it('the race pill is the leader alone', () => {
  const led = structuredClone(view);
  led.standings.forEach((s, i) => { s.vp = i === 1 ? 4 : 2; });
  act(() => { useGame.setState({ views: [led] }); root.render(<Hud menu={null} />); });
  const pill = host.querySelector('.m-race')!;
  expect(pill.getAttribute('aria-label')).toBe(`Victory race: leader ${buildVpModel(led, { neutral: true }).rows[0]!.label}, 4 of ${led.standings[1]!.target} VP`);
  expect(pill.textContent).toBe('4');
  expect(pill.querySelector('.m-sep')).toBeNull();
});

it('an eliminated player watching on sees the leader\'s score, not their own fallen empire\'s', () => {
  const led = structuredClone(view);
  led.players[0]!.alive = false;
  led.standings.forEach((s) => { s.vp = s.team === led.team ? 0 : 4; });
  act(() => {
    useGame.setState((s) => ({ views: [led], observer: { ...s.observer, active: false }, spectator: { unlocked: true, watching: true, perspective: 'god', seatPlayer: 0 } }));
    root.render(<Hud menu={null} />);
  });
  const pill = host.querySelector('.m-race')!;
  expect(pill.textContent).toBe('4');
  expect(pill.getAttribute('aria-label')).toMatch(/^Victory race: leader .+, 4 of \d+ VP$/);
});

it('God view shows no single empire\'s Gold, Research or supplies; one empire\'s view does', () => {
  const supplied = structuredClone(view);
  supplied.supply!.find((s) => s.resource === STRATEGIC_RESOURCES[0])!.revealed = true;
  supplied.industry = { steel_supply: 2, steel_used: 1, machines_supply: 2, machines_used: 1, factory_cities: [], active_corridors: [] };
  act(() => { useGame.setState({ views: [supplied] }); root.render(<Hud menu={null} />); });
  const own = () => ['.m-top .m-treasury', '.m-top .m-research', '.m-rail .m-coin'].map((c) => host.querySelectorAll(c).length);
  expect(own()).toEqual([0, 0, 0]);
  act(() => useGame.setState((s) => ({ observer: { ...s.observer, perspective: 0 } })));
  expect(own()).toEqual([1, 1, 3]);
  // An eliminated player watching on in God view: the same.
  act(() => useGame.setState((s) => ({ observer: { ...s.observer, active: false }, spectator: { ...s.spectator, unlocked: true, perspective: 'god' } })));
  expect(own()).toEqual([0, 0, 0]);
  // So the menu, headed "God view", is the way to Research.
  act(() => root.render(<MenuSheet onClose={() => {}} onDialog={() => {}} onLoadFile={() => {}} />));
  const menu = $('menu-sheet')!;
  expect(menu.querySelector('h2')!.textContent).toBe('God view');
  expect($('menu-cities')).toBeNull();
  act(() => [...menu.querySelectorAll('button')].find((b) => b.textContent === 'ResearchIndia\'s technologies')!.click());
  expect(useGame.getState().techOpen).toBe(true);
  // Through a rival's eyes the cities are that rival's, not "yours".
  const out = structuredClone(view);
  out.players[1]!.alive = false;
  act(() => useGame.setState((s) => ({ views: [out], spectator: { ...s.spectator, perspective: 0, seatPlayer: 1 } })));
  expect($('menu-cities')!.textContent).toMatch(/Cities and army/);
  expect($('menu-cities')!.textContent).not.toMatch(/your/i);
});

it('a watched Blitz game: the pill is the best score and its empire, and the race never says "your score"', () => {
  const s = RULES.blitz.score, best = view.standings[1]!.team;
  const blitz: PlayerView = { ...view, turn_limit: 40, players: view.players.map((p) => {
    const score: [ScorePart, number, number][] = [['Cities', p.team === best ? 9 : 1, (p.team === best ? 9 : 1) * s.Cities]];
    return { ...p, score };
  }) };
  act(() => { useGame.setState({ views: [blitz] }); root.render(<><Hud menu={null} /><RaceLayer view={blitz} /></>); });
  const top = teamScores(blitz, { neutral: true })[0]!;
  expect(top.team).toBe(best);
  expect($('score-chip')!.textContent).toBe(thousands(top.score));
  expect(host.querySelector('.m-race')!.getAttribute('aria-label')).toBe(`Score: leader ${top.label}, ${thousands(top.score)}`);
  expect(host.querySelector('.m-race .m-seal .icon')).not.toBeNull();
  // Following an empire that has not met the leader, its crest stays unknown.
  const unmet: PlayerView = { ...blitz, diplomacy: { ...blitz.diplomacy, met: [], relations: [] } };
  act(() => { useGame.setState({ views: [unmet] }); root.render(<><Hud menu={null} /><RaceLayer view={blitz} /></>); });
  expect(host.querySelector('.m-race .m-seal')!.textContent).toBe('?');
  expect(host.querySelector('.m-race')!.getAttribute('aria-label')).toContain('leader Unknown empire, ');
  expect($('race-page')!.textContent).toContain('to an empire’s score.');
  expect($('race-page')!.textContent).not.toMatch(/\byou\b|\byour\b/i);
});

it('the end of a watched game says who won, never Defeat or You', () => {
  const over: PlayerView = { ...view, finished: true, winner: view.standings[0]!.team };
  act(() => { useGame.setState({ views: [over] }); root.render(<EndGamePlate />); });
  const plate = $('end-plate')!;
  expect(plate.textContent).toMatch(/India & Byzantium win/);
  expect(plate.textContent).not.toMatch(/\byou\b|\byour\b|Defeat|Victory|One more turn/i);
});

it('mobile SupplyRail announces live effective total supply when buying a Haber-Bosch Plant and reverts on cancel (#3347)', () => {
  const ind = structuredClone(view);
  ind.economy.gold = 5000;
  ind.rule_experiments = { ...ind.rule_experiments, industry: true };
  const ownCity = ind.cities.find((c) => c.owner === ind.me && c.detail)!;
  ownCity.detail!.buildings = [...new Set([...ownCity.detail!.buildings, 'Workshop', 'Forge', 'Factory'] as const)];
  ownCity.detail!.options = [
    ...ownCity.detail!.options,
    {
      ...ownCity.detail!.options[0]!,
      item: { kind: 'Building', building: 'HaberBoschPlant' },
      buy_cost: 200,
      buy_blocker: null,
      supply_need: null,
      no_room: false,
      resource_blocker: null,
    },
  ];
  ind.industry = { steel_supply: 1, steel_used: 0, machines_supply: 1, machines_used: 0, factory_cities: [ownCity.id], active_corridors: [] };
  const niter = ind.supply!.find((s) => s.resource === 'Niter')!;
  niter.revealed = true;
  niter.supplied = { total: 0, parts: [] };
  niter.used = { total: 0, parts: [] };
  niter.held = [];
  niter.spare = 0;

  const buyPlant = [{ type: 'BuyItem' as const, city: ownCity.id, item: { kind: 'Building' as const, building: 'HaberBoschPlant' as const } }];
  act(() => {
    useGame.setState((s) => ({
      seat: 0,
      views: [ind],
      orders: [buyPlant],
      errors: [[]],
      observer: { ...s.observer, active: false },
      spectator: { ...s.spectator, unlocked: false, watching: false },
    }));
    root.render(<Hud menu={null} />);
  });
  const niterCoin = () => host.querySelector('[data-testid="supply-Niter"]')!;
  expect(niterCoin().textContent).toBe('2');
  expect(niterCoin().parentElement!.getAttribute('aria-label')).toBe('Niter: 2 spare of 2');

  // Cancelling BuyItem(HaberBoschPlant) reverts both badge and aria-label to 0 of 0.
  act(() => useGame.setState({ orders: [[]] }));
  expect(niterCoin().textContent).toBe('0');
  expect(niterCoin().parentElement!.getAttribute('aria-label')).toBe('Niter: 0 spare of 0');
});
