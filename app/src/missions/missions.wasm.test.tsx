// @vitest-environment happy-dom
// Mission trees (#3430): the tree as data, the page, the city picker and the moments, over the real engine's view and
// catalog. No mission's name is written here: its words are the engine's and may change.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { renderToStaticMarkup } from 'react-dom/server';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { ChapterTakeover } from '../celebrate/ChapterTakeover';
import { momentPrimary } from '../celebrate/momentActions';
import { heldMoment, momentsForTurn } from '../celebrate/moments';
import { ageName, FACTIONS, itemCardText, itemDescription, itemName, itemSummary, UNIT_STATS } from '../data';
import { COLONIA_RING_KEY } from '../goalCities';
import { HALL_CARD_TEXT } from '../ui/goalText';
import { contextFromViews, formatEvents, nearRule } from '../format';
import { unlockHover, type BuildingHover } from '../ui/unlockCardModel';
import { goalRow } from '../goalActionModel';
import { describeOrder, isReplacedOrder, productionQueue, setProductionQueue, shownOrders } from '../orders';
import { pendingDecisions } from '../turnFlow';
import { rivalPointNotices } from '../rivalNotices';
import { withThe } from '../resources';
import { resetSessionUi, useGame } from '../store';
import { pickerClick } from '../map/tilePickers';
import { hideUnmetLandmarks, unmetTeam, withDeclaredWars } from '../empires';
import { FixtureClient } from '../test/fixtureEngine';
import { artifactsIn, copyIssuesIn } from '../test/textArtifacts';
import type { DeedProgress, Event, Faction, ProductionItem, MissionDemand, MissionStatus, MissionTarget, MissionView, Order, PlayerView } from '../types';
import { stepInstruction, targetElement } from '../ui/Advisor';
import { advisorSuggestion, howToWin, useAdvisor } from '../ui/advisorModel';
import { DISCOVERY_IDS } from '../ui/advisorDiscovery';
import { IMPORTANT_TIPS, MISSION_STALL_TURNS, strategyTip, type MissionProgressLog } from '../ui/advisorTips';
import { CityPanel } from '../ui/CityPanel';
import { QUESTIONS } from '../ui/ask/questions';
import { productionAdvice } from '../ui/productionAdvice';
import { GuideContent } from '../ui/GuideContent';
import { FactionSheetView } from '../ui/FactionPicker';
import { CHAPTERS, type MissionText, missionText, missionTree, missionTrees, ROUTES } from './catalog';
import { MissionActions, MissionCardBody } from './MissionCard';
import { MissionPicker } from './MissionPicker';
import { beforeMissions, cannotBegin, cityAfterMission, cityChoices, cityMissionLines, demandNotes, demandWords, forMission, handPickNote, inTheWay, isYourMove, missionNode, missionRows, missionSeal, missionsLaid, missionSummary, missionTag, missionThen, missionWork, nameDemand, previewTargets, raidHowTo, savingWarning, standWords, stateWords, subsidyCounts, targetRule, targetSeal, targetWords, treeOwners, wayFrom, wayWords, winRule, wonderToChoose } from './model';
import { beginIn, stopIn, withoutMission, withoutOrderAt } from './plan';
import type { MissionStop } from './stops';
import { DeedPips, MissionArt } from './parts';
import { MissionsPage } from './MissionsPage';
import { MissionTree } from './MissionTree';
import { SidebarMissions } from './SidebarMissions';
import { useMissionsUi } from './state';

const deed = (have: number, need: number): DeedProgress => ({ have, need, done: have >= need });
const text = (chapter: number, route: number) => missionText('Russia', chapter, route)!;
let view: PlayerView, home: number;
/** Your missions with these standings; the rest are locked. */
const stand = (states: Record<string, [MissionStatus, Partial<MissionView>?]>, base = view): PlayerView => ({ ...base,
  missions: CHAPTERS.flatMap((chapter) => ROUTES.map((route): MissionView => {
    const [status, more] = states[`${chapter}.${route}`] ?? ['locked'];
    return { player: 0, chapter, route, status, ...more };
  })) });
const open = (): Partial<MissionView> => ({ cities: [{ city: home, deeds: text(1, 1).deeds.map(() => deed(0, 4)) }] });

const classical = (v: PlayerView): PlayerView => ({ ...v, world_age: 2 });
/** The first turns, exactly as the engine gives them. */
let early: PlayerView;

beforeAll(async () => {
  const client = new FixtureClient();
  const setup = await client.standardSetup('42', 'Russia', 'India', 'Ada', 'Bo');
  await client.newGame(setup);
  const settler = client.view(0).units.find((u) => u.owner === 0 && u.kind === 'Settler');
  client.endTurn(settler ? { 0: [{ type: 'FoundCity', unit: settler.id }] } : {});
  // The Classical Age has begun: before it there is no tree to see.
  early = client.view(0);
  view = classical(early);
  home = view.cities.find((c) => c.owner === 0)!.id;
});

describe('the catalog', () => {
  it('has every people’s 16 missions: two for each Age from the Classical, 1 VP each, held from the fourth pair', () => {
    for (const f of FACTIONS) {
      const tree = missionTrees()!.get(f);
      expect(tree, f).toBeTruthy();
      expect(tree!.missions.map((m) => [m.chapter, m.route, m.age, m.vp, m.held]), f).toEqual(CHAPTERS.flatMap((c) => ROUTES.map((r) => [c, r, c + 1, 1, c >= 4])));
      for (const m of tree!.missions) expect([m.name, m.why, m.history, m.prize.name, m.prize.rule, ...m.deeds].every((x) => x.trim()), `${f} ${m.name}`).toBe(true);
    }
  });
  it('a mission without a painting shows the people’s seal, never an empty picture', () => {
    const html = renderToStaticMarkup(<MissionArt faction="Russia" text={{ ...text(1, 1), chapter: 9 }} />);
    expect(html).toContain('blank');
    expect(html).not.toContain('<img');
  });
});

const granary: ProductionItem = { kind: 'Building', building: 'Granary' }, warrior: ProductionItem = { kind: 'Unit', unit: 'Spearman' };
const one = { chapter: 1, route: 1 }, two = { chapter: 1, route: 2 };
/** A mission that saves Gold, and its people. */
const saver = (): [Faction, MissionText] => { for (const [f, t] of missionTrees()!) for (const m of t.missions) if (m.treasury !== undefined) return [f, m]; throw new Error('no Treasury deed in any tree'); };
const holding = (v: PlayerView, gold: number): PlayerView => ({ ...v, economy: { ...v.economy, gold } });
const saving = (f: Faction, m: MissionText, have: number, need: number, more: Partial<DeedProgress> = {}): PlayerView => ({ ...stand({ [`${m.chapter}.${m.route}`]: ['active', { city: home, deeds: m.deeds.map((_, i) => (i === m.treasury ? { ...deed(have, need), ...more } : deed(0, 1))) }] }),
  players: view.players.map((p) => (p.id === 0 ? { ...p, faction: f } : p)) });

const kiev: MissionTarget = { city: 901, name: 'Kiev', owner: 1 }, bern: MissionTarget = { city: 902, name: 'Bern', owner: 1 };
describe('named cities', () => {
  it('says how far each one is', () => {
    const hold = { kind: 'hold', turns: 3 } as const;
    expect(targetWords(kiev, hold, 9)).toBe('To take');
    expect(targetWords({ ...kiev, own: true }, hold, 9)).toBe('Your city. Drive their army out');
    expect(targetWords({ ...kiev, ringed: true }, hold, 9)).toBe('Surrounded. Now take it');
    expect(targetWords({ ...kiev, taken: 8 }, hold, 9)).toBe('Held for 1 of 3 turns');
    expect(targetWords({ ...kiev, taken: 8, done: true }, hold, 9)).toBe('Done');
  });
  it('names its own city in every deed once one is chosen, and the city to take in the ring', () => {
    for (const faction of FACTIONS) for (const t of missionTree(faction)!.missions) {
      const bare = missionNode(stand({}), 0, t), v = stand({}), mine = v.missions!.find((m) => m.chapter === t.chapter && m.route === t.route)!;
      Object.assign(mine, { status: 'active', city: 999, city_name: 'Maragheh', deeds: t.deeds.map(() => deed(0, 4)) });
      const said = missionNode(v, 0, t).words.mine;
      expect(said.join(' '), `${faction} ${t.name}`).not.toMatch(/\bthe city\b|\bhere\b/);
      // Nothing is named before a city is chosen.
      expect(bare.words.mine.join(' ')).not.toContain('Maragheh');
      const ring = said.findIndex((w) => w.startsWith('Before the rival city falls'));
      if (ring < 0) continue;
      mine.targets = [{ city: 998, name: 'Delhi', owner: 1 } as MissionTarget];
      expect(missionNode(v, 0, t).words.mine[ring]).toMatch(/^Before Delhi falls, put military units on /);
    }
    const guard = missionTree('Mongols')!.missions.find((t) => t.deeds.some((d) => d.startsWith('Station ')))!;
    const v = stand({ [`${guard.chapter}.${guard.route}`]: ['active', { city: 999, city_name: 'Maragheh' }] });
    expect(missionNode(v, 0, guard).words.mine.find((d) => d.startsWith('Station '))).toMatch(/in or next to Maragheh$/);
  });

  it('wears a seal and a line in its panel from the turn the mission begins', () => {
    const m = missionTree('Russia')!.missions.find((x) => x.take !== undefined)!;
    const v = stand({ [`${m.chapter}.${m.route}`]: ['available', { cities: [{ city: home, deeds: m.deeds.map(() => deed(0, 1)), targets: [kiev] }] }] });
    const orders = beginIn([], v, m, home);
    expect(targetSeal(v, kiev.city)).toBeNull();
    expect(targetSeal(missionsLaid(v, orders), kiev.city)).toEqual({ of: 0 });
    expect(cityMissionLines(v, kiev.city, orders)).toEqual([{ text: `Target of your mission: ${m.name}`, slot: { chapter: m.chapter, route: m.route } }]);
  });
  it('says the targets are set already, and that one counts from next turn (#5028)', () => {
    const tree = missionTree('Russia')!.missions.find((x) => x.take !== undefined)!, at = `${tree.chapter}.${tree.route}`;
    const v = (targets: MissionTarget[]) => stand({ [at]: ['active', { city: home, targets, deeds: tree.deeds.map(() => deed(0, 1)) }] });
    const rule = (targets: MissionTarget[]) => targetRule(missionNode(v(targets), 0, tree));
    expect(rule([kiev, bern])).toBe('Your targets are set. Take any one of them.');
    expect(rule([kiev])).toBe('Your target is set. Take it.');
    // A capture on the turn the mission begins doesn't count.
    const begun = (targets: MissionTarget[]) => {
      const open = stand({ [at]: ['available', { cities: [{ city: home, deeds: tree.deeds.map(() => deed(0, 1)), targets }] }] });
      return targetRule(missionNode(open, 0, tree, beginIn([], open, tree, home)));
    };
    expect(begun([kiev, bern])).toBe('Your targets are set. From next turn, take any one of them.');
    expect(begun([kiev])).toBe('Your target is set. From next turn, take it.');
    // One is taken and only its terms are left.
    expect(rule([{ ...kiev, taken: 3 }, bern])).toBeNull();
    expect(rule([{ ...kiev, done: true }, bern])).toBeNull();
  });
  it('shows the cities it would name before it begins, with the way to each', () => {
    const m = missionTree('Russia')!.missions.find((x) => x.take !== undefined)!, at = `${m.chapter}.${m.route}`, owner = view.players.find((p) => p.team !== view.team)!;
    const near: MissionTarget = { ...kiev, owner: owner.id, way: { cost: 6 } }, far: MissionTarget = { ...bern, owner: owner.id };
    const v = stand({ [at]: ['available', { cities: [{ city: home, deeds: m.deeds.map(() => deed(0, 1)), targets: [near, far] }] }] });
    expect(previewTargets(missionNode(v, 0, m))).toEqual([near, far]);
    expect(wayWords(v, near)).toMatch(/^By land/);
    expect(wayWords(v, { ...near, way: { cost: 6, water: 2 } })).toMatch(/^Across water/);
    expect(wayWords(v, { ...near, way: { cost: 6, through: [owner.id] } })).toContain('land, through ');
    expect(wayWords(v, far)).toBe('No known way there now');
    expect(wayWords(v, { ...far, taken: 3 })).toBe('');
    const truce = { ...v, turn: 5, diplomacy: { ...v.diplomacy, relations: [{ a: view.team, b: owner.team, state: 'Peace', guarantee_until: 9 }] } } as unknown as PlayerView;
    expect(wayWords(truce, near)).toBe('By land. Truce through turn 8');
  });
  it('never names an empire you have not met on the way', () => {
    const owner = view.players.find((p) => p.team !== view.team)!, third = view.players.find((p) => p.team !== view.team && p.id !== owner.id)!;
    const v = { ...view, diplomacy: { ...view.diplomacy, relations: [], met: [owner.team] } } as PlayerView;
    expect(wayWords(v, { ...kiev, owner: owner.id, way: { cost: 6, through: [third.id] } })).toBe('By land, through an unknown empire’s land');
  });
  it('one capture never pays for two missions begun in the same turn', () => {
    const [a, b] = missionTree('Russia')!.missions.filter((x) => x.take !== undefined) as [MissionText, MissionText];
    const cities = (m: MissionText) => ({ cities: view.cities.filter((c) => c.owner === 0).slice(0, 2).map((c) => ({ city: c.id, deeds: m.deeds.map(() => deed(0, 1)), targets: [kiev] })) });
    const v = stand({ [`${a.chapter}.${a.route}`]: ['available', cities(a)], [`${b.chapter}.${b.route}`]: ['available', cities(b)] });
    const why = cityChoices(v, missionNode(v, 0, b), beginIn([], v, a, home)).map((c) => c.blocker);
    expect(why.every(Boolean)).toBe(true);
    expect(cityChoices(v, missionNode(v, 0, b)).some((c) => !c.blocker)).toBe(true);
  });
  it('says why no city can begin it when the map has none to name', () => {
    const m = missionTree('Russia')!.missions.find((x) => x.take !== undefined)!, blocker = 'No known route to a rival city it can name';
    const v = stand({ [`${m.chapter}.${m.route}`]: ['available', { blocker, cities: [{ city: home, blocker }] }] });
    expect(cannotBegin(v, missionNode(v, 0, m))).toBe(blocker);
    expect(standWords(v, missionNode(v, 0, m), true)).toBe('No city to take yet');
  });
  it('a cancelled mission has a card with the reason', () => {
    const [m] = momentsForTurn([{ type: 'MissionCancelled', player: 0, chapter: 4, route: 1, lost: [['Kiev', 'gone']] }], 0, null, view);
    expect(m).toMatchObject({ kicker: 'A mission was cancelled', effect: 'Kiev was destroyed', loss: true });
  });
  it('asks a rival for a payment: whom, how much, and what is left to do', () => {
    const m = missionTree('Russia')!.missions.find((x) => x.concession !== undefined)!, at = `${m.chapter}.${m.route}`;
    const payer = view.players.find((p) => p.team !== view.team)!, town = view.cities.find((c) => c.id === home)!;
    const v = { ...view, players: view.players.map((p) => (p.id === payer.id ? { ...p, gold: 140 } : p)),
      diplomacy: { ...view.diplomacy, met: view.players.map((p) => p.team) } } as PlayerView, name = withThe(payer.faction);
    const gold: MissionDemand = { payer: payer.id, gold: 100, city: home, way: { cost: 6 } };
    const iron: MissionDemand = { ...gold, gold: undefined, resource: { resource: 'Iron', amount: 4 }, lacks: 7, output: 4 };
    expect(nameDemand(v, gold)).toBe(`It will ask ${name} for 100 Gold in a Peace.`);
    const either = { ...gold, gold_per_turn: 5 }, each = { ...either, gold: undefined };
    expect(nameDemand(v, either)).toBe(`It will ask ${name} for 100 Gold, or 5 Gold a turn in a Peace.`);
    expect(nameDemand(v, each)).toBe(`It will ask ${name} for 5 Gold a turn for 30 turns in a Peace.`);
    expect(demandNotes(v, either).join()).toContain('Gold a turn needs nothing in their treasury.');
    // What they earn is not yours to know, and what they hold doesn't matter.
    expect(demandNotes(v, each)).toEqual(['The mission is done when the Peace is made. Gold paid all at once does not count.']);
    expect(nameDemand(v, iron)).toBe(`It will ask ${name} for 4 Iron a turn in a Peace.`);
    expect(demandWords(v, gold)).toBe(`The nearest city is ${town.name}. By land`);
    expect(demandWords(v, { ...gold, city: undefined, way: undefined })).toBe(`No known way to a city of ${name} now`);
    expect(demandWords(v, { ...gold, taken: [home] })).toContain('Your army must also fight');
    expect(demandWords(v, { ...gold, taken: [home], fought: true })).toBe(`You hold ${town.name}. Now make a Peace that gives it back for 100 Gold`);
    expect(demandNotes(v, gold).join()).toContain('Their treasury holds 140 Gold, but some may be promised to others. A Peace they sign can take all that is free. One you impose takes at most half of it, so 200 must be free');
    // A city an older mission waits to give back can't pay for this one.
    expect(demandWords(v, { ...gold, claimed: [home], fought: true })).toContain(`You hold ${town.name}, which a mission you began earlier waits to give back. Take another city`);
    expect(demandWords(v, { ...gold, claimed: [home], city: undefined, way: undefined })).toContain('No known way to another city');
    expect(demandNotes(v, { ...gold, claimed: [home], taken: [home] })[0]).toContain(`also gives back ${town.name} counts for the mission you began earlier`);
    expect(demandNotes(v, iron)[0]).toContain('You lack 7 Iron for one use');
    expect(demandNotes(v, { ...iron, lacks: undefined })).toHaveLength(1);
    // Before it begins the card shows what it would ask; then the deed itself names the payer.
    const card = (status: MissionStatus, d: MissionDemand) => {
      const w = stand({ [at]: [status, { demand: d, city: status === 'active' ? home : undefined, cities: [{ city: home, deeds: m.deeds.map(() => deed(0, 1)) }], deeds: m.deeds.map(() => deed(0, 1)) }] }, v);
      return renderToStaticMarkup(<MissionCardBody view={w} node={missionNode(w, 0, m)} tree={missionTree('Russia')!} mine />);
    };
    expect(card('available', iron)).toContain('This can change each turn until you begin');
    expect(card('available', iron)).toContain(m.deeds[m.concession!]!);
    expect(card('active', iron)).toContain(`then give it back in a Peace that pays you 4 Iron a turn`);
    expect(card('active', iron)).not.toContain('This can change');
  });
  it('says why nobody can be asked, and why a payer is out of reach for good', () => {
    const m = missionTree('Russia')!.missions.find((x) => x.concession !== undefined)!, blocker = 'No known route to a rival that could pay';
    const v = stand({ [`${m.chapter}.${m.route}`]: ['available', { blocker, cities: [{ city: home, blocker }] }] });
    expect(standWords(v, missionNode(v, 0, m), true)).toBe('Nobody to ask yet');
    const payer = view.players.find((p) => p.team !== view.team)!.id;
    const [card] = momentsForTurn([{ type: 'MissionCancelled', player: 0, chapter: m.chapter, route: m.route, payer: [payer, 'fallen'] }], 0, null, view);
    expect(card).toMatchObject({ kicker: 'A mission was cancelled', loss: true });
    expect(card!.effect).toMatch(/ has fallen$/);
  });
  it('names a rival with its article', () => {
    const mission = { player: 1, chapter: 1, route: 1, status: 'active', targets: [{ city: home, name: 'Tver', owner: 0 }] } as MissionView;
    const v: PlayerView = { ...view, players: view.players.map((p) => (p.id === 1 ? { ...p, faction: 'Mongols' } : p)), missions: [mission] };
    expect(cityMissionLines(v, home)[0]!.text).toMatch(/^Target of a mission of the Mongols: /);
  });
  it('only an empire at War, with you at Peace with both sides, counts for a subsidy', () => {
    const [a, b] = [...new Set(view.players.map((p) => p.team))].filter((t) => t !== view.team) as [number, number];
    const at = (wars: [number, number][]) => ({ ...view, diplomacy: { ...view.diplomacy, relations: wars.map(([x, y]) => ({ a: x, b: y, state: 'War' })) } }) as unknown as PlayerView;
    expect(subsidyCounts(at([]), a)).toBe(false);
    expect(subsidyCounts(at([[a, b]]), a)).toBe(true);
    expect(subsidyCounts(at([[a, b], [view.team, b]]), a)).toBe(false);
    expect(subsidyCounts(at([[a, b]]), a, new Set([b]))).toBe(false);
  });
});

describe('the model', () => {
  it('shows every row, and either mission of an Age is the way to the next', () => {
    const tree = missionTree('Russia')!, rows = missionRows(stand({ '1.1': ['scored'], '1.2': ['active'], '2.1': ['lost'] }), tree, 0);
    expect(rows.map((r) => r.length)).toEqual(CHAPTERS.map(() => 2));
    expect(rows[0]!.map(wayFrom)).toEqual(['won', 'shut']);
    expect(wayFrom(rows[1]![0]!)).toBe('open');
  });
  it('a mission begun this turn is under way in its city, with the deeds it already has', () => {
    const v = stand({ '1.1': ['available', { cities: [{ city: home, deeds: [deed(1, 1), deed(0, 2)], next: granary }] }] });
    const orders = beginIn([], v, one, home), node = missionNode(v, 0, text(1, 1), orders);
    expect(node).toMatchObject({ state: 'active', was: 'available', done: 1, view: { city: home, next: granary } });
    expect(stateWords(node, true)).toBe('1 of 2 done');
    expect(missionSummary(v, orders)).toMatchObject({ active: [one], ready: [] });
    expect(missionSeal(missionsLaid(v, orders), home)).toEqual({ of: 0, dashed: true });
  });
  it('the city turns to the mission’s work, its old build next; a build picked by hand comes first', () => {
    const base: PlayerView = { ...view, cities: view.cities.map((c) => (c.id === home ? { ...c, detail: { ...c.detail!, producing: warrior, production_queue: [] } } : c)) };
    const v = stand({ '1.1': ['available', { cities: [{ city: home, deeds: [deed(0, 1)], next: granary }] }] }, base);
    const orders = beginIn([], v, one, home);
    expect(orders.map((o) => o.type)).toEqual(['PursueMission', 'SetProductionQueue']);
    expect(productionQueue(orders, home, warrior, [])).toEqual([granary, warrior]);
    expect(missionWork(v, home, orders)).toEqual({ name: text(1, 1).name, next: granary });
    expect(missionTag(v, home, orders, granary)).toBe(`For “${text(1, 1).name}”`);
    expect(missionTag(v, home, orders, warrior)).toBe(`Then back to “${text(1, 1).name}”`);
    expect(missionTag(v, home, orders, null)).toBe(`Next for “${text(1, 1).name}”`);
    // Its item comes before the queue, so the queue's list opens with it, unless the city is on it already.
    expect(missionThen(v, home, orders, granary)).toBeNull();
    expect(missionThen(v, home, orders, warrior)).toEqual({ name: text(1, 1).name, next: granary });
    expect(cityMissionLines(v, home, orders)).toEqual([{ text: `Mission: ${text(1, 1).name}, 0 of 1 done`, slot: one }]);
    // A project never finishes, so nothing promises to go back after one.
    const gold: ProductionItem = { kind: 'Project', project: 'Gold' }, name = text(1, 1).name;
    expect(handPickNote(v, home, orders, warrior)).toBe(` Then it goes back to “${name}”.`);
    expect(handPickNote(v, home, orders, gold)).toBe(` “${name}” waits until you change the project.`);
    const on = stand({ '1.1': ['active', { city: home, deeds: [deed(0, 1)], next: granary }] }, base);
    const governed: PlayerView = { ...on, cities: on.cities.map((c) => (c.id === home ? { ...c, detail: { ...c.detail!, governed: true } } : c)) };
    expect(missionTag(on, home, [], gold)).toBe(`Holds up “${name}” until you change it`);
    expect(missionTag(governed, home, [], gold)).toBe(`Then back to “${name}”`);
    expect(missionTag(governed, home, [{ type: 'SetProduction', city: home, item: gold }], gold)).toBe(`Holds up “${name}” until you change it`);
    const running: PlayerView = { ...on, cities: on.cities.map((c) => (c.id === home ? { ...c, detail: { ...c.detail!, producing: gold } } : c)) };
    expect(renderToStaticMarkup(<MissionCardBody view={running} node={missionNode(running, 0, text(1, 1))} tree={missionTree('Russia')!} mine />)).toContain('until you change it. This mission waits.');
    // Nor is the mission's item next after such a project.
    expect(missionThen(on, home, [], gold)).toBeNull();
    expect(missionThen(governed, home, [], gold)).toEqual({ name, next: granary });
    // Taking it back, from the page or from the turn's list, leaves nothing behind.
    expect(withoutMission(orders, v, one)).toEqual([]);
    expect(withoutOrderAt(orders, v, 0)).toEqual([]);
  });
  describe('the player’s own queue', () => {
    const walls: ProductionItem = { kind: 'Building', building: 'UpgradeWalls' }, science: ProductionItem = { kind: 'Project', project: 'Science' };
    const city = (producing: ProductionItem | null, queue: ProductionItem[], next: ProductionItem, status: MissionStatus = 'available') => stand(
      { '1.1': [status, { ...(status === 'active' ? { city: home, next } : {}), cities: [{ city: home, deeds: [deed(0, 2)], next }] }] },
      { ...view, cities: view.cities.map((c) => (c.id === home ? { ...c, detail: { ...c.detail!, producing, production_queue: queue } } : c)) });
    const line = (orders: Order[], v: PlayerView) => { const d = v.cities.find((c) => c.id === home)!.detail!; return productionQueue(orders, home, d.producing, d.production_queue); };
    it('keeps every build: one matching item moves up, and taking it back restores the rest', () => {
      const v = city(granary, [warrior, warrior, warrior, warrior], warrior), begun = beginIn([], v, one, home);
      expect(line(begun, v)).toEqual([warrior, granary, warrior, warrior, warrior]);
      expect(withoutMission(begun, v, one)).toEqual([]);
      const up = city(granary, [walls, walls], walls);
      expect(line(beginIn([], up, one, home), up)).toEqual([walls, granary, walls]);
      const busy = city(warrior, [warrior, warrior], granary);
      expect(line(beginIn([], busy, one, home), busy)).toEqual([granary, warrior, warrior, warrior]);
    });
    it('ordered this same turn comes back as it was, and an edit made since is kept', () => {
      const v = city(granary, [], warrior), mine = setProductionQueue([], home, [granary, warrior, warrior], [granary]);
      const begun = beginIn(mine, v, one, home);
      expect(line(begun, v)).toEqual([warrior, granary, warrior]);
      expect(line(withoutMission(begun, v, one), v)).toEqual([granary, warrior, warrior]);
      const edited = setProductionQueue(begun, home, [...line(begun, v), walls], [granary]);
      expect(line(withoutMission(edited, v, one), v)).toEqual([granary, warrior, warrior, walls]);
      // The item only the mission wanted goes with it.
      const plain = beginIn([], v, one, home), more = setProductionQueue(plain, home, [...line(plain, v), walls], [granary]);
      expect(line(withoutMission(more, v, one), v)).toEqual([granary, walls]);
      // Orders that came back from a saved turn are taken back too.
      expect(withoutMission(JSON.parse(JSON.stringify(plain)) as Order[], v, one)).toEqual([]);
    });
    it('a hand-picked item the mission also wants is the player’s, and stays', () => {
      const v = city(granary, [], warrior), mine = setProductionQueue([], home, [warrior], [granary]);
      expect(withoutMission(beginIn(mine, v, one, home), v, one)).toEqual(mine);
    });
    it('a saved turn’s orders are taken back like this turn’s own', () => {
      const saved = (o: Order[]) => JSON.parse(JSON.stringify(o)) as Order[];
      const v = city(granary, [], warrior), mine = setProductionQueue([], home, [granary, warrior], [granary]);
      const begun = beginIn(mine, v, one, home);
      expect(line(begun, v)).toEqual([warrior, granary]);
      expect(withoutMission(saved(begun), v, one)).toEqual(mine);
      const edited = setProductionQueue(saved(begun), home, [...line(begun, v), walls], [granary]);
      expect(line(withoutMission(saved(edited), v, one), v)).toEqual([granary, warrior, walls]);
      expect(withoutMission(saved(edited), v, one)).toHaveLength(1);
      // Stopping one, with a queue ordered this turn, and beginning another in its place.
      const cities = [{ city: home, deeds: [deed(0, 2)], next: walls }];
      const both = city(science, [granary], science, 'active');
      both.missions = both.missions!.map((x) => (x.chapter === 1 && x.route === 2 ? { ...x, status: 'available' as const, cities } : x));
      const own = setProductionQueue([], home, [science, warrior, granary], [science, granary]);
      const notes: MissionStop[] = [], swapped = beginIn(stopIn(own, both, one, notes), both, two, home);
      expect(line(swapped, both)).toEqual([walls, warrior, granary]);
      expect(line(withoutMission(saved(swapped), both, two), both)).toEqual([warrior, granary]);
      expect(withoutMission(saved(swapped), both, one, notes)).toEqual(own);
    });
    it('a purchase still comes after the production of its city', () => {
      const v = city(granary, [], warrior), buy: Order = { type: 'BuyItem', city: home, item: granary };
      const mine = [...setProductionQueue([], home, [granary, walls], [granary]), buy], begun = beginIn(mine, v, one, home);
      expect(begun.map((o) => o.type)).toEqual(['SetProductionQueue', 'PursueMission', 'SetProductionQueue', 'BuyItem']);
      expect(withoutMission(begun, v, one)).toEqual(mine);
      expect(beginIn([buy], v, one, home).map((o) => o.type)).toEqual(['PursueMission', 'SetProductionQueue', 'BuyItem']);
    });
    it('the turn’s list shows the city’s production once, and its cross takes all of it', () => {
      const v = city(granary, [], warrior), begun = beginIn(setProductionQueue([], home, [granary, warrior], [granary]), v, one, home);
      expect(begun.map((_, i) => isReplacedOrder(begun, i))).toEqual([true, false, false]);
      expect(shownOrders(begun)).toBe(2);
      expect(withoutOrderAt(begun, v, 2).map((o) => o.type)).toEqual(['PursueMission']);
    });
    it('fifty builds in the queue all stay behind the mission’s', () => {
      const full = Array.from({ length: 49 }, () => warrior), v = city(warrior, full, granary);
      expect(line(beginIn([], v, one, home), v)).toEqual([granary, warrior, ...full]);
    });
    it('stopping drops the mission’s project and keeps the player’s own', () => {
      const v = city(science, [granary, science], science, 'active'), stopped = stopIn([], v, one);
      expect(line(stopped, v)).toEqual([granary, science]);
      expect(withoutMission(stopped, v, one)).toEqual([]);
    });
  });
  it('a city with a mission is not reported idle', () => {
    const v = stand({ '1.1': ['active', { city: home, deeds: [deed(0, 1)], next: granary }] });
    const idle = (x: PlayerView) => pendingDecisions(x, []).some((d) => d.kind === 'city' && d.id === home);
    expect(idle(view)).toBe(true);
    expect(idle(v)).toBe(false);
  });
  it('two missions at once, each in its own city', () => {
    const cities = [home, 901, 902].map((city) => ({ city, deeds: [deed(0, 1)] }));
    const base = { ...view, cities: [...view.cities, ...[901, 902].map((id) => ({ ...view.cities.find((c) => c.id === home)!, id, name: `City ${id}` }))] };
    const v = stand({ '1.1': ['available', { cities }], '1.2': ['available', { cities }], '2.1': ['available', { cities }] }, base);
    const first = beginIn([], v, one, home);
    expect(cityChoices(v, missionNode(v, 0, text(1, 2), first), first).find((c) => c.city === home)!.blocker).toBe(`Already has a mission: ${text(1, 1).name}`);
    const both = beginIn(first, v, two, 901), third = missionNode(v, 0, text(2, 1), both);
    expect(cannotBegin(v, third, both)).toBe('2 missions are under way: finish or stop one first');
    expect(missionSummary(v, both).ready).toEqual([]);
    // The tree and the card say why in the same words, a lost one too, and neither is lit.
    expect(standWords(v, third, true, both)).toBe('2 missions already under way');
    expect(standWords(v, { ...third, state: 'lost' }, true, both)).toBe('Lost · 2 missions already under way');
    expect(standWords(v, third, false, both)).toBe('Can begin');
    expect(isYourMove(v, third, both)).toBe(false);
    expect(inTheWay(v, third, both).map(({ chapter, route }) => ({ chapter, route }))).toEqual([one, two]);
    // Taking one back makes room again.
    expect(cannotBegin(v, third, withoutMission(both, v, one))).toBeNull();
  });
  it('a mission no city fits says so, and one just stopped is not lit', () => {
    const none = stand({ '1.1': ['available', { cities: [{ city: home, blocker: 'Not on the coast' }] }] });
    expect(standWords(none, missionNode(none, 0, text(1, 1)), true)).toBe('No city fits yet');
    const v = stand({ '1.1': ['active', { city: home, deeds: [deed(0, 1)], cities: [{ city: home, deeds: [deed(0, 1)] }] }] }), orders = stopIn([], v, one);
    expect(isYourMove(v, missionNode(v, 0, text(1, 1)), [])).toBe(true);
    expect(isYourMove(v, missionNode(v, 0, text(1, 1), orders), orders)).toBe(false);
  });
  it('moving a mission lists its own city first', () => {
    const base = { ...view, cities: [{ ...view.cities.find((c) => c.id === home)!, id: 901, name: 'City 901' }, ...view.cities] };
    const v = stand({ '1.1': ['active', { city: home, deeds: [deed(0, 1)], cities: [{ city: 901, deeds: [deed(0, 1)] }, { city: home, deeds: [deed(0, 1)] }] }] }, base);
    expect(cityChoices(v, missionNode(v, 0, text(1, 1)), []).map((c) => c.city)).toEqual([home, 901]);
  });
  it('warns that spending Gold sets a saving back, until it is reached', () => {
    const [f, m] = saver();
    const at = (gold: number, d: Partial<DeedProgress> = {}) => holding(saving(f, m, 0, 150, d), gold);
    expect(savingWarning(at(160))).toBe(`Saving for “${m.name}”: 160 of 310 Gold. Spending slows it.`);
    // Begun at 160, saved 90, then spent 200: the total to reach stays the same.
    expect(savingWarning(at(50, { have: 90, saved: -110 }))).toContain('50 of 310 Gold');
    expect(savingWarning(saving(f, m, 150, 150))).toBeNull();
    expect(savingWarning(view)).toBeNull();
  });
  it('a rival’s mission that is not begun says so, and only met empires’ trees open', () => {
    expect(stateWords(missionNode(view, 1, missionText('India', 1, 1)!), false)).toBe('Not begun');
    expect(treeOwners(view, () => true)).toEqual([0]);
    expect(treeOwners(view, () => false)).toHaveLength(view.players.length);
  });
  it('marks a mission’s city on the map: dashed under way, whole only where the city keeps the VP', () => {
    const seal = (chapter: number, status: MissionStatus) => missionSeal(stand({ [`${chapter}.1`]: [status, { city: home }] }), home);
    expect(seal(1, 'active')).toEqual({ of: 0, dashed: true });
    expect(seal(4, 'scored')).toEqual({ of: 0, dashed: false });
    expect(seal(3, 'scored')).toBeNull();
  });
});

describe('world wonders', () => {
  it('promise no VP and no race, on a card, in the ledger or in a report line', () => {
    const item = { kind: 'Wonder', building: 'GreatLibrary', tile: { q: 0, r: 0 } } as unknown as ProductionItem;
    const events = [{ type: 'GreatWorkCompleted', player: 0, building: 'GreatLibrary', again: false }, { type: 'GreatWorkLost', player: 0, building: 'GreatLibrary' }] as unknown as Event[];
    const said = [itemSummary(item, 'Russia', false), itemDescription(item, 'Russia', false), ...formatEvents(events, contextFromViews(view, view)).map((l) => l.text)];
    for (const line of said) { expect(line).toBeTruthy(); expect(line).not.toMatch(/\bVP\b|race|first to/i); }
  });
});

describe('an empire you have not met', () => {
  const place = 'Novgorod', rival = () => view.players.find((p) => p.team !== view.team)!;
  const events = (chapter: number) => [
    { type: 'MissionBegun', player: rival().id, chapter, route: 1, city: home, name: place },
    { type: 'MissionCompleted', player: rival().id, chapter, route: 1, city: home, name: place, vp: 2 },
    { type: 'MissionCompleted', player: rival().id, chapter, route: 1, city: home, name: place, vp: 2, again: true },
    { type: 'MissionLost', player: rival().id, chapter, route: 1, name: place, vp: 2 },
    { type: 'MissionLost', player: rival().id, chapter, route: 1, name: place, vp: 0 }] as Event[];
  /** The same view with the rival's team met. */
  const met = () => ({ ...view, diplomacy: { ...view.diplomacy!, met: [rival().team] } });
  it('its report lines and notices name neither its city nor its mission, and point nowhere', () => {
    expect(unmetTeam(view, rival().team)).toBe(true);
    for (const l of formatEvents(events(4), contextFromViews(view, view))) {
      expect(l.text).not.toContain(place);
      expect(l.text).not.toContain(missionText(rival().faction, 4, 1)!.name);
      expect(l.at ?? null).toBeNull();
    }
    const notices = rivalPointNotices(events(4), view);
    expect(notices).toHaveLength(2);
    for (const n of notices) expect(n.text).toBe('It completed a mission. Take the city to end these VP.');
  });
  it('once met, a city you have not seen has no name, and the mission still has one', () => {
    const unseen = events(4).map((e) => ('name' in e ? { ...e, name: '' } : e)) as Event[];
    const title = missionText(rival().faction, 4, 1)!.name;
    const lines = formatEvents(unseen.slice(1), contextFromViews(met(), met()));
    for (const l of lines) { expect(l.text).toContain(title); expect(l.text).not.toMatch(/ in [:(]|lost (and|,)|undefined/); }
    expect(rivalPointNotices(unseen, met())[0]!.text).toBe(`Mission: ${title}. Take the city to end these VP.`);
  });
  it('once met, both name them', () => {
    const lines = formatEvents(events(1), contextFromViews(met(), met()));
    expect(lines).toHaveLength(5);
    for (const l of lines) { expect(l.text).toContain(place); expect(l.text).toContain(missionText(rival().faction, 1, 1)!.name); }
    expect(rivalPointNotices(events(1), met())[0]!.text).toContain(place);
  });
  it('its city keeps its missions to itself, in its panel and on the map, until you meet or declare War', async () => {
    const mine = view.cities.find((c) => c.id === home)!, at = view.tiles.findIndex((t) => t.explored);
    const city = { ...mine, id: 77, owner: rival().id, name: place, pos: { q: at % view.width, r: Math.floor(at / view.width) }, visible: false, detail: null };
    const title = (chapter: number) => missionText(rival().faction, chapter, 1)!.name;
    const war: Order = { type: 'DeclareWar', against: rival().team };
    for (const [chapter, status] of [[1, 'active'], [5, 'scored']] as const) {
      const fogged = (v: PlayerView): PlayerView => ({ ...v, cities: [...v.cities, city], missions: [...v.missions!, { player: rival().id, chapter, route: 1, status, city: 77 }] });
      const text = async (v: PlayerView, orders: Order[] = []) => {
        useGame.setState({ views: [v], seat: 0, orders: [orders], errors: [[]], net: null });
        const box = document.createElement('div'), shown = createRoot(box);
        await act(async () => shown.render(<CityPanel city={city} view={v} />));
        const words = box.textContent!;
        act(() => shown.unmount());
        return words;
      };
      const seal = (v: PlayerView, orders: Order[] = []) => missionSeal(hideUnmetLandmarks(v, withDeclaredWars(v, orders)), 77);
      expect(await text(fogged(view))).not.toContain(title(chapter));
      expect(seal(fogged(view))).toBeNull();
      for (const words of [await text(fogged(met())), await text(fogged(view), [war])]) expect(words).toContain(title(chapter));
      expect(seal(fogged(met()))).toMatchObject({ of: rival().id });
      expect(seal(fogged(view), [war])).toMatchObject({ of: rival().id });
    }
    useGame.setState({ orders: [[]] });
  });
  it('it has no moment', () => {
    for (const e of events(3)) expect(momentsForTurn([e], 0, null, view)).toEqual([]);
  });
});

describe('the great deed', () => {
  it('names the mission under way that asks for it, and no other', () => {
    const all = missionTrees()!.get('India')!.missions, asks = all.find((m) => m.great_deed !== undefined)!;
    const india = { ...stand({ [`${asks.chapter}.${asks.route}`]: ['active', { city: home }] }), players: view.players.map((p) => (p.id === 0 ? { ...p, faction: 'India' as const } : p)) };
    expect(forMission(india)).toBe(`Counts toward your mission: ${asks.name}`);
    expect(forMission(view)).toBe('Counts toward your mission');
  });
  it('is not listed at all until then, so no row says it is switched off', () => {
    const asks = missionTrees()!.get('Celts')!.missions.find((m) => m.great_deed !== undefined)!;
    const celts = (status: MissionStatus): PlayerView => ({ ...stand({ [`${asks.chapter}.${asks.route}`]: [status, { city: home }] }),
      players: view.players.map((p) => (p.id === 0 ? { ...p, faction: 'Celts' as const } : p)),
      actions: { ...view.actions!, wild: { blocker: null, sites: [], with_camp: 0, cities: 1 } } });
    expect(goalRow(celts('available'), [])).toBeNull();
    expect(goalRow(celts('active'), [])).toMatchObject({ kind: 'CallTheWild' });
    // Nor does the advisor ask for it while the mission's start is refused (#5077).
    const offered = { ...stand({ [`${asks.chapter}.${asks.route}`]: ['available', { cities: [{ city: home, deeds: asks.deeds.map(() => deed(0, 1)) }] }] }, celts('available')), turn: 30 };
    const begin: Order[] = [{ type: 'PursueMission', chapter: asks.chapter, route: asks.route, city: home }], key = `tip:missionDeed:${asks.chapter}-${asks.route}`;
    expect(strategyTip(offered, {}, false, null, begin)?.id).toBe(key);
    expect(strategyTip(offered, {}, false, null, [], null, {}, [], null, undefined, begin)?.id).not.toBe(key);
    expect(describeOrder({ type: 'Action', action: { action: 'Broadcast' } }, view)).not.toContain('VP');
  });
});

describe('what missions replace', () => {
  it('no word about a people’s own act, building or city promises VP', () => {
    const said: string[] = [COLONIA_RING_KEY, HALL_CARD_TEXT];
    for (const building of ['ImperialDiwan', 'WallsOfConstantinople', 'YamRelayStation'] as const) {
      const item = { kind: 'Building', building } as const;
      for (const f of ['India', 'Byzantium', 'Mongols'] as const) said.push(itemSummary(item, f, false), itemDescription(item, f, false), itemCardText(item, f, false));
    }
    for (const p of [0, 1]) {
      const events: Event[] = [
        { type: 'TombStarted', player: p, turns: 0 }, { type: 'TombPaused', player: p, turns: 3 } as Event, { type: 'SignalBroadcast', from: p, receivers: [1 - p], techs_each: 3 },
        { type: 'RoadsLaid', owner: p, city: home, at: { q: 0, r: 0 }, linked: 2 } as Event, { type: 'VeteranRetired', player: p, unit: 1, kind: 'Hoplite' as never, city: home, retired: 3, of: 3 },
        { type: 'VeteranRetired', player: p, unit: 1, kind: 'Hoplite' as never, city: home, retired: 1, of: 3 }, { type: 'WildCalled', player: p, camps: 2 },
      ];
      said.push(...formatEvents(events, contextFromViews(view, view)).flatMap((l) => [l.text, ...l.details ?? []]));
      for (const m of momentsForTurn(events, 0, view, view)) said.push(m.title, m.effect, ...m.details);
    }
    for (const action of [{ action: 'Broadcast' }, { action: 'CallTheWild' }, { action: 'Tomb', build: true }] as const) said.push(describeOrder({ type: 'Action', action }, view));
    for (const building of ['ImperialDiwan', 'WallsOfConstantinople', 'YamRelayStation', 'Agoge'] as const) {
      const unlock = { tech: 'Currency', item: { kind: 'Building', building } };
      const h = unlockHover({ kind: 'unlock', label: building, item: unlock.item, unlock } as never, 'India') as BuildingHover;
      expect(h.type).toBe('building');
      said.push(h.why ?? '', h.rule);
    }
    expect(nearRule('rival')).not.toMatch(/goal/i);
    expect(said.length).toBeGreaterThan(50);
    for (const line of said) expect(line).not.toMatch(/\bVP\b|\bpoints?\b|to score/);
  });
  it('a people’s sheet names its mission tree', () => {
    const sheet = renderToStaticMarkup(<FactionSheetView faction="Russia" sheetId="s" />);
    expect(sheet).toContain(missionTrees()!.get('Russia')!.title);
  });
  it('a project a mission runs says it stops by itself', () => {
  });
  it('an Age’s report line no longer speaks of its card', () => {
    const line = formatEvents([{ type: 'AgeBegan', era: 2, first: 0 } as Event], contextFromViews(view, view))[0]!;
    expect(line.text).toContain('began');
    expect(line.text).not.toMatch(/card/i);
  });
});

describe('moments', () => {
  const done = (more: object = {}): Event => ({ type: 'MissionCompleted', player: 0, chapter: 1, route: 1, city: home, name: 'Moscow', vp: 1, ...more });
  it('a mission done over in another city does not claim you held it before', () => {
    const [m] = momentsForTurn([done({ again: true })], 0, null, view);
    expect(m!.vp!.how).toBe('You scored this mission again in Moscow.');
  });
  it('a scored mission is a held takeover with its history', () => {
    const [m] = momentsForTurn([done()], 0, null, view);
    expect(heldMoment(m)).toBe(true);
    expect(m!.vp).toMatchObject({ amount: 1, name: text(1, 1).name, keep: 'Kept for good. Nobody can take it.', mission: { faction: 'Russia', text: { history: text(1, 1).history } } });
  });
  it('shows a later use only alongside the building the player actually received', () => {
    const hint = 'A use for this building';
    const after = stand({ '4.1': ['scored', { city: home, prize_use: hint }] });
    const prize = text(4, 1).prize;
    const card = (extra: object, before: PlayerView | null = view) =>
      momentsForTurn([done({ chapter: 4, prize, ...extra })], 0, before, after)[0]?.vp?.mission?.prize;
    expect(card({})?.rule).toBe(hint);
    expect(card({}, null)?.rule).toBe(hint);
    for (const kind of ['Gold', 'Food']) expect(card({ prize: { kind, amount: 80 } })).toMatchObject({ name: `80 ${kind}`, rule: '' });
    expect(card({ again: true })?.rule).toBe('');
    expect(card({ prize: undefined })).toBeUndefined();
    expect(card({ city: home + 1 })?.rule).toBe('');
    expect(card({ player: 1 })?.rule).not.toBe(hint);
  });
  it('a lost one is a card that does not wait', () => {
    const [m] = momentsForTurn([{ type: 'MissionLost', player: 0, chapter: 4, route: 1, name: 'Moscow', vp: 1 }], 0, null, view);
    expect(heldMoment(m)).toBe(false);
    expect(m).toMatchObject({ loss: true, title: text(4, 1).name });
    expect(m!.effect).toContain('−1 VP');
  });
  it('an Age from the Classical on shows its two missions; the Classical one repeats how to win', () => {
    const began = (era: number) => momentsForTurn([{ type: 'AgeBegan', era, first: 1 } as Event], 0, null, view)[0]?.chapter;
    expect(began(2)!.missions.map((m) => [m.chapter, m.route])).toEqual([[1, 1], [1, 2]]);
    expect(began(2)!.win).toBe(winRule(view));
    expect(began(9)!.missions.map((m) => [m.chapter, m.route])).toEqual([[8, 1], [8, 2]]);
    expect(began(9)!.win).toBeUndefined();
  });
  describe('an Age whose own two missions are locked (#5237)', () => {
    const shut: [MissionStatus, Partial<MissionView>] = ['locked', { blocker: 'Finish “A” or “B”, or wait for the Renaissance Age' }];
    const fits = (chapter: number, route: number): Partial<MissionView> => ({ cities: [{ city: home, deeds: text(chapter, route).deeds.map(() => deed(0, 4)) }] });
    const card = (states: Parameters<typeof stand>[0], eras = [3]) => momentsForTurn(eras.map((era) => ({ type: 'AgeBegan', era, first: 1 }) as Event), 0, null, { ...stand(states), world_age: eras.at(-1)! }).at(-1)!;
    const slots = (m: ReturnType<typeof card>) => m.chapter!.missions.map((x) => [x.chapter, x.route]);
    const opened = (m: ReturnType<typeof card>) => { momentPrimary(m).act(); return useMissionsUi.getState().slot; };
    afterEach(() => resetSessionUi());

    it('shows the pair before when both can begin, and what opens the locked pair', () => {
      const m = card({ '1.1': ['available', fits(1, 1)], '1.2': ['available', fits(1, 2)], '2.1': shut, '2.2': shut });
      expect(slots(m)).toEqual([[1, 1], [1, 2]]);
      expect(m).toMatchObject({ kicker: 'The Medieval Age begins', title: 'These two missions can begin' });
      expect(m.chapter!.rule).toBe('Finish either mission above to unlock this Age’s missions, or wait for the Renaissance Age.');
      expect(m.chapter!.earlier!.stands).toBeUndefined();
      expect(momentPrimary(m).label).toBe('See these missions');
      expect(opened(m)).toEqual({ chapter: 1, route: 1 });
    });
    it('never says to wait for the Future Age’s pair, which waiting does not open', () => {
      const last: typeof shut = ['locked', { blocker: 'Finish “A” or “B” first' }];
      const m = card({ '7.1': ['available', fits(7, 1)], '7.2': ['available', fits(7, 2)], '8.1': last, '8.2': last }, [9]);
      expect(slots(m)).toEqual([[7, 1], [7, 2]]);
      expect(m.chapter!.rule).toBe('Finish either mission above to unlock this Age’s missions.');
    });
    it('says where each stands when one is under way, and opens the other', () => {
      const m = card({ '1.1': ['active', { city: home + 1 }], '1.2': ['available', fits(1, 2)], '2.1': shut, '2.2': shut });
      expect(slots(m)).toEqual([[1, 1], [1, 2]]);
      expect(m.title).toBe('One of these missions can begin');
      expect(m.chapter!.earlier!.stands).toEqual(['Under way', 'Can begin']);
      expect(opened(m)).toEqual({ chapter: 1, route: 2 });
      const html = renderToStaticMarkup(<ChapterTakeover moment={m} dismiss={() => {}} />);
      for (const words of [m.title, 'Under way', 'Can begin', 'See these missions']) expect(html).toContain(words);
    });
    it('shows the new pair once a mission of the pair before is done, as that opens it', () => {
      const m = card({ '1.1': ['scored', { city: home + 1 }], '1.2': ['available', fits(1, 2)], '2.1': ['available', fits(2, 1)], '2.2': ['available', fits(2, 2)] });
      expect(slots(m)).toEqual([[2, 1], [2, 2]]);
      expect(m).toMatchObject({ title: 'Two new missions', effect: 'Two missions open to you' });
      expect(momentPrimary(m).label).toBe('See your missions');
      expect(opened(m)).toEqual({ chapter: 2, route: 1 });
    });
    it('keeps the locked pair when nothing can begin', () => {
      const noCity: Partial<MissionView> = { cities: [{ city: home, blocker: 'Needs a river' }] };
      for (const before of [['available', noCity], ['active', { city: home }]] as [MissionStatus, Partial<MissionView>][]) {
        const m = card({ '1.1': before, '1.2': ['available', noCity], '2.1': shut, '2.2': shut });
        expect(slots(m)).toEqual([[2, 1], [2, 2]]);
        expect(m).toMatchObject({ title: 'Two new missions', effect: 'Two missions wait for you', chapter: { rule: `${shut[1].blocker}.` } });
      }
    });
    it('never shows the same pair twice when two Ages begin in one turn', () => {
      const states = { '2.1': ['available', fits(2, 1)], '2.2': ['available', fits(2, 2)], '3.1': shut, '3.2': shut } as Parameters<typeof stand>[0];
      expect(slots(card(states, [4]))).toEqual([[2, 1], [2, 2]]);
      expect(slots(card(states, [3, 4]))).toEqual([[3, 1], [3, 2]]);
    });
  });
});

describe('the advisor', () => {
  const tip = (v: PlayerView) => strategyTip({ ...v, turn: 30 }, {})?.id;
  it('offers a first mission, and is quiet once one is under way', () => {
    expect(tip(stand({ '1.1': ['available', open()] }))).toBe('tip:mission:begin');
    // Refused, the line beside the map still reads it as begun, with its Cancel (#5077).
    const refused: Order[] = [{ type: 'PursueMission', chapter: 1, route: 1, city: home }];
    expect(strategyTip({ ...stand({ '1.1': ['available', open()] }), turn: 30 }, {}, false, null, [], null, {}, [], null, undefined, refused)?.id).not.toBe('tip:mission:begin');
    expect(tip(stand({ '1.1': ['active', { city: home, deeds: [deed(0, 1)] }], '1.2': ['available', open()] }))).not.toBe('tip:mission:begin');
    expect(strategyTip({ ...stand({ '1.1': ['available', open()] }), turn: 30 }, {})?.detail).toContain('move or stop one from its card');
  });
  it('says what is left once its city has nothing to build for it, and where to stop it', () => {
    const deeds = text(1, 1).deeds.map((_, i) => deed(i ? 0 : 1, 1));
    const at = (more: Partial<MissionView>) => strategyTip({ ...stand({ '1.1': ['active', { city: home, deeds, ...more }] }), turn: 30 }, {});
    expect(at({})).toMatchObject({ id: 'tip:missionRest:1-1', title: `Finish “${text(1, 1).name}”`, detail: 'You can move or stop the mission from its card.',
      steps: [{ target: { kind: 'control', name: 'mission', value: '1-1' } }] });
    const name = view.cities.find((c) => c.id === home)!.name;
    expect(at({})!.why).toContain(`Still to do: ${text(1, 1).deeds[1]!.replace('the city', name)}`);
    expect(at({ next: granary })?.id).not.toBe('tip:missionRest:1-1');
    expect(at({ deeds: deeds.map(() => deed(1, 1)) })?.id).not.toBe('tip:missionRest:1-1');
    document.body.innerHTML = '<section data-testid="sidebar-missions"><button data-testid="side-mission-1-1"></button></section>';
    expect(targetElement({ kind: 'control', name: 'mission', value: '1-1' })?.dataset.testid).toBe('side-mission-1-1');
    document.body.innerHTML = '';
  });
  it('rotates missionRestTip across two resting missions by longest-ago shown (#5403)', () => {
    const otherCity = { ...view.cities.find((c) => c.id === home)!, id: 902, name: 'Novgorod' };
    const twoCities: PlayerView = { ...view, cities: [...view.cities, otherCity] };
    const d1 = text(1, 1).deeds.map((_, i) => deed(i === 0 ? 1 : 0, 1));
    const d2 = text(2, 1).deeds.map(() => deed(0, 1));
    const v = (turn: number) => ({
      ...stand({
        '1.1': ['active', { city: home, deeds: d1, since: 10 }],
        '2.1': ['active', { city: otherCity.id, deeds: d2, since: 10 }],
      }, twoCities),
      turn,
    });
    // First showing picks highest completion (1-1), and keeps it on the same turn.
    expect(strategyTip(v(30), {})?.id).toBe('tip:missionRest:1-1');
    expect(strategyTip(v(30), { 'missionRest:1-1': 30, '#missionRest': 1 })?.id).toBe('tip:missionRest:1-1');
    // After cooldown, switches to the mission shown longest ago (never shown: 2-1).
    expect(strategyTip(v(55), { 'missionRest:1-1': 30, '#missionRest': 1 })?.id).toBe('tip:missionRest:2-1');
    // Next cycle alternates back to 1-1 (shown at 30 < 55).
    expect(strategyTip(v(105), { 'missionRest:1-1': 30, 'missionRest:2-1': 55, '#missionRest': 2 })?.id).toBe('tip:missionRest:1-1');
  });
  it('fires missionStalled after 15 turns with no progress only when both slots are full and another mission can begin (#5403)', () => {
    const otherCity = { ...view.cities.find((c) => c.id === home)!, id: 902, name: 'Novgorod' };
    const base: PlayerView = { ...view, cities: [...view.cities, otherCity] };
    const d1 = text(1, 1).deeds.map((_, i) => deed(i === 0 ? 1 : 0, 1));
    const d2 = text(2, 1).deeds.map(() => deed(0, 1));
    const third: Partial<MissionView> = { cities: [{ city: home, deeds: text(1, 2).deeds.map(() => deed(0, 1)) }] };
    const progress: MissionProgressLog = {
      '1-1': { since: 10, counts: d1.map((d) => d.have), done: 1, turn: 20 },
      '2-1': { since: 10, counts: d2.map((d) => d.have), done: 0, turn: 30 },
    };
    const full = (turn: number, extra: Record<string, [MissionStatus, Partial<MissionView>?]> = {}) => ({
      ...stand({
        '1.1': ['active', { city: home, deeds: d1, since: 10 }],
        '2.1': ['active', { city: otherCity.id, deeds: d2, since: 10 }],
        '1.2': ['available', third],
        ...extra,
      }, base),
      turn,
    });
    // Below 15 turns: not stalled yet (falls back to missionRest).
    expect(strategyTip(full(20 + MISSION_STALL_TURNS - 1), {}, false, null, [], null, {}, [], null, undefined, [], undefined, progress)?.id).toBe('tip:missionRest:1-1');
    // At 15 turns: fires missionStalled with finish-first + stop-resets wording, and qualifies under IMPORTANT_TIPS.
    const stalled = strategyTip(full(20 + MISSION_STALL_TURNS), {}, false, null, [], null, {}, [], null, undefined, [], IMPORTANT_TIPS, progress);
    expect(stalled).toMatchObject({
      id: 'tip:missionStalled:1-1',
      title: `Finish or stop “${text(1, 1).name}”`,
      steps: [{ target: { kind: 'control', name: 'mission', value: '1-1' } }],
    });
    expect(stalled!.why).toMatch(/^Still to do: .+\. Or stop it to begin another; its count starts over\.$/);
    // Replaces missionRest for that stalled mission even while missionStalled is on cooldown (other mission may still show missionRest).
    const afterStall = strategyTip(full(20 + MISSION_STALL_TURNS + 5), { 'missionStalled:1-1': 35, '#missionStalled': 1 }, false, null, [], null, {}, [], null, undefined, [], undefined, progress);
    expect(afterStall?.id).toBe('tip:missionRest:2-1');
    // Free slot (only 1 active mission): NO missionStalled tip.
    const freeSlot = {
      ...stand({ '1.1': ['active', { city: home, deeds: d1, since: 10 }], '1.2': ['available', third] }, base),
      turn: 40,
    };
    expect(strategyTip(freeSlot, {}, false, null, [], null, {}, [], null, undefined, [], IMPORTANT_TIPS, progress)).toBeNull();
    expect(strategyTip(freeSlot, {}, false, null, [], null, {}, [], null, undefined, [], undefined, progress)?.id).toBe('tip:missionRest:1-1');
    // Both slots full, but no other mission can legally begin if stopped: NO missionStalled tip.
    expect(strategyTip(full(40, { '1.2': ['locked'] }), {}, false, null, [], null, {}, [], null, undefined, [], IMPORTANT_TIPS, progress)).toBeNull();
    // City work under way (`next`): NO missionStalled tip.
    expect(strategyTip(full(40, { '1.1': ['active', { city: home, deeds: d1, since: 10, next: granary }] }), {}, false, null, [], null, {}, [], null, undefined, [], IMPORTANT_TIPS, progress)).toBeNull();
  });
  it('excludes missions with a named city taken or a unit on its journey from missionStalled, and shows Raid how-to (#5403)', () => {
    const otherCity = { ...view.cities.find((c) => c.id === home)!, id: 902, name: 'Novgorod' };
    const forFaction = (faction: Faction): PlayerView => ({
      ...view,
      players: view.players.map((p) => (p.id === 0 ? { ...p, faction } : p)),
      cities: [...view.cities, otherCity],
    });
    // Taken named city -> no missionStalled.
    const [takeFaction, takeMission] = FACTIONS.flatMap((x) => missionTree(x)!.missions.filter((y) => y.terms?.kind === 'keep').map((y) => [x, y] as const))[0]!;
    const takeOthers = missionTree(takeFaction)!.missions.filter((y) => y.chapter !== takeMission.chapter || y.route !== takeMission.route);
    const takenView = {
      ...stand({
        [`${takeMission.chapter}.${takeMission.route}`]: ['active', { city: home, deeds: takeMission.deeds.map(() => deed(0, 1)), since: 10, targets: [{ ...bern, taken: 18 }] }],
        [`${takeOthers[0]!.chapter}.${takeOthers[0]!.route}`]: ['active', { city: otherCity.id, deeds: takeOthers[0]!.deeds.map(() => deed(0, 1)), since: 30 }],
        [`${takeOthers[1]!.chapter}.${takeOthers[1]!.route}`]: ['available', { cities: [{ city: home, deeds: takeOthers[1]!.deeds.map(() => deed(0, 1)) }] }],
      }, forFaction(takeFaction)),
      turn: 40,
    };
    expect(strategyTip(takenView, {}, false, null, [], null, {}, [], null, undefined, [], IMPORTANT_TIPS)).toBeNull();
    // Unit on its journey (Voyage/Tour with non-empty visited stops) -> no missionStalled; empty garrison entry still allows it.
    const [voyFaction, voyMission] = FACTIONS.flatMap((x) => missionTree(x)!.missions.filter((y) => y.deeds.some((d) => d.startsWith('Send one unit from '))).map((y) => [x, y] as const))[0]!;
    const voyOthers = missionTree(voyFaction)!.missions.filter((y) => y.chapter !== voyMission.chapter || y.route !== voyMission.route);
    const voyView = (travellers: [number, number[]][]) => ({
      ...stand({
        [`${voyMission.chapter}.${voyMission.route}`]: ['active', { city: home, deeds: voyMission.deeds.map(() => deed(0, 1)), since: 10, travellers }],
        [`${voyOthers[0]!.chapter}.${voyOthers[0]!.route}`]: ['active', { city: otherCity.id, deeds: voyOthers[0]!.deeds.map(() => deed(0, 1)), since: 35 }],
        [`${voyOthers[1]!.chapter}.${voyOthers[1]!.route}`]: ['available', { cities: [{ city: home, deeds: voyOthers[1]!.deeds.map(() => deed(0, 1)) }] }],
      }, forFaction(voyFaction)),
      turn: 40,
    });
    expect(strategyTip(voyView([[1, [home]]]), {}, false, null, [], null, {}, [], null, undefined, [], IMPORTANT_TIPS)).toBeNull();
    expect(strategyTip(voyView([[1, []]]), {}, false, null, [], null, {}, [], null, undefined, [], IMPORTANT_TIPS)?.id).toBe(`tip:missionStalled:${voyMission.chapter}-${voyMission.route}`);
    // Held Concession city (demand.taken) -> no missionStalled.
    const [concFaction, concMission] = FACTIONS.flatMap((x) => missionTree(x)!.missions.filter((y) => y.concession !== undefined).map((y) => [x, y] as const))[0]!;
    const concOthers = missionTree(concFaction)!.missions.filter((y) => y.chapter !== concMission.chapter || y.route !== concMission.route);
    const concView = (taken: number[]) => ({
      ...stand({
        [`${concMission.chapter}.${concMission.route}`]: ['active', { city: home, deeds: concMission.deeds.map(() => deed(0, 1)), since: 10, demand: { payer: 1, gold: 100, taken } }],
        [`${concOthers[0]!.chapter}.${concOthers[0]!.route}`]: ['active', { city: otherCity.id, deeds: concOthers[0]!.deeds.map(() => deed(0, 1)), since: 35 }],
        [`${concOthers[1]!.chapter}.${concOthers[1]!.route}`]: ['available', { cities: [{ city: home, deeds: concOthers[1]!.deeds.map(() => deed(0, 1)) }] }],
      }, forFaction(concFaction)),
      turn: 40,
    });
    expect(strategyTip(concView([999]), {}, false, null, [], null, {}, [], null, undefined, [], IMPORTANT_TIPS)).toBeNull();
    expect(strategyTip(concView([]), {}, false, null, [], null, {}, [], null, undefined, [], IMPORTANT_TIPS)?.id).toBe(`tip:missionStalled:${concMission.chapter}-${concMission.route}`);
    // Active Raze city for a Raze mission -> no missionStalled (both already razing and queued Raze order).
    const [razeFaction, razeMission] = FACTIONS.flatMap((x) => missionTree(x)!.missions.filter((y) => y.raze).map((y) => [x, y] as const))[0]!;
    const razeOthers = missionTree(razeFaction)!.missions.filter((y) => y.chapter !== razeMission.chapter || y.route !== razeMission.route);
    const razeBase = forFaction(razeFaction);
    const razeView = (razing: boolean) => ({
      ...stand({
        [`${razeMission.chapter}.${razeMission.route}`]: ['active', { city: home, deeds: razeMission.deeds.map(() => deed(0, 4)), since: 10 }],
        [`${razeOthers[0]!.chapter}.${razeOthers[0]!.route}`]: ['active', { city: otherCity.id, deeds: razeOthers[0]!.deeds.map(() => deed(0, 1)), since: 35 }],
        [`${razeOthers[1]!.chapter}.${razeOthers[1]!.route}`]: ['available', { cities: [{ city: home, deeds: razeOthers[1]!.deeds.map(() => deed(0, 1)) }] }],
      }, { ...razeBase, cities: razeBase.cities.map((c) => (c.id === otherCity.id ? { ...c, razing } : c)) }),
      turn: 40,
    });
    expect(strategyTip(razeView(true), {}, false, null, [], null, {}, [], null, undefined, [], IMPORTANT_TIPS)).toBeNull();
    expect(strategyTip(razeView(false), {}, false, null, [{ type: 'Raze', city: otherCity.id, razing: true }], null, {}, [], null, undefined, [], IMPORTANT_TIPS)).toBeNull();
    expect(strategyTip(razeView(false), {}, false, null, [], null, {}, [], null, undefined, [], IMPORTANT_TIPS)?.id).toBe(`tip:missionStalled:${razeMission.chapter}-${razeMission.route}`);
    // Raid mission where Raid is the second deed: omit Raid how-to while deed 0 is still named first, and include it once Raid is the named first unfinished deed.
    const [raidFaction, raidMission] = FACTIONS.flatMap((x) => missionTree(x)!.missions.filter((y) => y.deeds.findIndex((d) => d.startsWith('Pillage ')) > 0).map((y) => [x, y] as const))[0]!;
    const raidIdx = raidMission.deeds.findIndex((d) => d.startsWith('Pillage '));
    const raidOthers = missionTree(raidFaction)!.missions.filter((y) => y.chapter !== raidMission.chapter || y.route !== raidMission.route);
    const raidView = (earlierDone: boolean) => ({
      ...stand({
        [`${raidMission.chapter}.${raidMission.route}`]: ['active', { city: home, deeds: raidMission.deeds.map((_, i) => deed(earlierDone && i < raidIdx ? 2 : 0, 2)), since: 10 }],
        [`${raidOthers[0]!.chapter}.${raidOthers[0]!.route}`]: ['active', { city: otherCity.id, deeds: raidOthers[0]!.deeds.map(() => deed(0, 1)), since: 35 }],
        [`${raidOthers[1]!.chapter}.${raidOthers[1]!.route}`]: ['available', { cities: [{ city: home, deeds: raidOthers[1]!.deeds.map(() => deed(0, 1)) }] }],
      }, forFaction(raidFaction)),
      turn: 40,
    });
    const beforeRaid = strategyTip(raidView(false), {}, false, null, [], null, {}, [], null, undefined, [], IMPORTANT_TIPS);
    expect(beforeRaid?.id).toBe(`tip:missionStalled:${raidMission.chapter}-${raidMission.route}`);
    expect(beforeRaid?.why).not.toContain(raidHowTo(false));
    const raidProgress: MissionProgressLog = {
      [`${raidMission.chapter}-${raidMission.route}`]: { since: 10, counts: raidMission.deeds.map((_, i) => (i < raidIdx ? 2 : 0)), done: (1 << raidIdx) - 1, turn: 20 },
    };
    const raidDesktop = strategyTip(raidView(true), {}, false, null, [], null, {}, [], null, undefined, [], IMPORTANT_TIPS, raidProgress);
    expect(raidDesktop?.id).toBe(`tip:missionStalled:${raidMission.chapter}-${raidMission.route}`);
    expect(raidDesktop?.why).toContain(raidHowTo(false));
    expect(strategyTip(raidView(true), {}, true, null, [], null, {}, [], null, undefined, [], IMPORTANT_TIPS, raidProgress)?.why).toContain(raidHowTo(true));
  });
  it('tracks live deed progress (including Take/Concession total and restarting streaks) in observeGame and resets across games (#5403)', () => {
    const prior = useAdvisor.getState();
    try {
      useAdvisor.setState({ missions: {}, locks: {}, tips: {}, gameKey: null, lastObservedTurn: null });
      const at = (turn: number, deeds: DeedProgress[]) => ({ ...stand({ '1.1': ['active', { city: home, deeds, since: 10 }] }), turn });
      useAdvisor.getState().observeGame(at(10, [{ have: 0, need: 1, done: false, total: [0, 2] }]), 'campaign:stall-track');
      expect(useAdvisor.getState().missions['1-1']).toEqual({ since: 10, counts: [0], done: 0, turn: 10 });
      // No progress on turn 18 -> last-progress turn stays 10.
      useAdvisor.getState().observeGame(at(18, [{ have: 0, need: 1, done: false, total: [0, 2] }]), 'campaign:stall-track');
      expect(useAdvisor.getState().missions['1-1']?.turn).toBe(10);
      // Concession/Take step rises via total[0] on turn 20 -> resets last-progress turn to 20.
      useAdvisor.getState().observeGame(at(20, [{ have: 0, need: 1, done: false, total: [1, 2] }]), 'campaign:stall-track');
      expect(useAdvisor.getState().missions['1-1']).toEqual({ since: 10, counts: [1], done: 0, turn: 20 });
      // Broken streak rises to 9 (turn 20), breaks to 0 (turn 21), then restarts 1->5 (turns 22..26):
      // comparing against last observed count updates turn on every step so turn 36 (16 turns after old high, 10 after last rise) is NOT stalled.
      useAdvisor.getState().observeGame(at(20, [{ have: 9, need: 10, done: false }]), 'campaign:stall-track');
      expect(useAdvisor.getState().missions['1-1']).toEqual({ since: 10, counts: [9], done: 0, turn: 20 });
      useAdvisor.getState().observeGame(at(21, [{ have: 0, need: 10, done: false }]), 'campaign:stall-track');
      expect(useAdvisor.getState().missions['1-1']).toEqual({ since: 10, counts: [0], done: 0, turn: 20 });
      useAdvisor.getState().observeGame(at(22, [{ have: 1, need: 10, done: false }]), 'campaign:stall-track');
      expect(useAdvisor.getState().missions['1-1']).toEqual({ since: 10, counts: [1], done: 0, turn: 22 });
      useAdvisor.getState().observeGame(at(26, [{ have: 5, need: 10, done: false }]), 'campaign:stall-track');
      expect(useAdvisor.getState().missions['1-1']).toEqual({ since: 10, counts: [5], done: 0, turn: 26 });
      const otherCity = { ...view.cities.find((c) => c.id === home)!, id: 902, name: 'Novgorod' };
      const twoCityView: PlayerView = { ...view, cities: [...view.cities, otherCity] };
      const restarting = {
        ...stand({
          '1.1': ['active', { city: home, deeds: [{ have: 5, need: 10, done: false }], since: 10 }],
          '2.1': ['active', { city: otherCity.id, deeds: [deed(0, 1)], since: 30 }],
          '1.2': ['available', { cities: [{ city: home, deeds: [deed(0, 1)] }] }],
        }, twoCityView),
        turn: 36,
      };
      expect(strategyTip(restarting, {}, false, null, [], null, {}, [], null, undefined, [], IMPORTANT_TIPS, useAdvisor.getState().missions)).toBeNull();
      // And advancing live on the same turn from 5->6 also suppresses stall at turn 41 (15 turns after turn 26).
      expect(strategyTip({ ...restarting, turn: 41, missions: restarting.missions!.map((m) => (m.chapter === 1 && m.route === 1 ? { ...m, deeds: [{ have: 6, need: 10, done: false }] } : m)) }, {}, false, null, [], null, {}, [], null, undefined, [], IMPORTANT_TIPS, useAdvisor.getState().missions)).toBeNull();
      // Done flag lost and regained also resets last-progress turn.
      useAdvisor.getState().observeGame(at(27, [{ have: 1, need: 1, done: true }]), 'campaign:stall-track');
      expect(useAdvisor.getState().missions['1-1']).toEqual({ since: 10, counts: [1], done: 1, turn: 27 });
      useAdvisor.getState().observeGame(at(28, [{ have: 1, need: 1, done: false }]), 'campaign:stall-track');
      expect(useAdvisor.getState().missions['1-1']).toEqual({ since: 10, counts: [1], done: 0, turn: 27 });
      useAdvisor.getState().observeGame(at(29, [{ have: 1, need: 1, done: true }]), 'campaign:stall-track');
      expect(useAdvisor.getState().missions['1-1']).toEqual({ since: 10, counts: [1], done: 1, turn: 29 });
      // Switching to a different game resets the per-game record.
      useAdvisor.getState().observeGame(at(30, [{ have: 1, need: 1, done: true }]), 'campaign:other-game');
      expect(useAdvisor.getState().missions['1-1']?.turn).toBe(30);
    } finally {
      useAdvisor.setState(prior, true);
    }
  });
  it('says what a named city still needs, a taken one first', () => {
    const [f, m] = FACTIONS.flatMap((x) => missionTree(x)!.missions.filter((y) => y.terms?.kind === 'keep').map((y) => [x, y] as const))[0]!;
    const base: PlayerView = { ...view, players: view.players.map((p) => (p.id === 0 ? { ...p, faction: f } : p)) };
    const detail = (targets: MissionTarget[]) => strategyTip({ ...stand({ [`${m.chapter}.${m.route}`]: ['active', { city: home, deeds: m.deeds.map(() => deed(0, 1)), targets }] }, base), turn: 30 }, {})?.detail;
    const near = { ...kiev, way: { cost: 6 } };
    expect(detail([near, bern])).toBe('Kiev: To take.');
    expect(detail([kiev, bern])).toBe('Your army knows no way to Kiev or Bern now. Wait for one to open, or stop the mission from its card.');
    expect(detail([kiev, { ...bern, taken: 28 }])).toBe('Bern: Taken. Keep it in the Peace.');
    expect(detail([{ ...kiev, done: true }, { ...bern, stand_in: true, way: { cost: 6 } }])).toBe('Bern: To take. The nearest, as none fits better.');
  });
  it('says when a mission waits for its world wonder, whatever else its city builds', () => {
    const [f, m] = FACTIONS.flatMap((x) => missionTree(x)!.missions.filter((y) => y.wonder !== undefined).map((y) => [x, y] as const))[0]!;
    const wonder: ProductionItem = { kind: 'Wonder', building: 'GreatLibrary', tile: view.cities.find((c) => c.id === home)!.pos };
    const base: PlayerView = { ...view, turn: 30, players: view.players.map((p) => (p.id === 0 ? { ...p, faction: f } : p)),
      cities: view.cities.map((c) => (c.id === home ? { ...c, detail: { ...c.detail!, producing: warrior, options: [...c.detail!.options, { ...c.detail!.options[0]!, item: wonder }] } } : c)) };
    const v = stand({ [`${m.chapter}.${m.route}`]: ['active', { city: home, deeds: m.deeds.map(() => deed(0, 1)) }] }, base), key = `tip:missionWonder:${m.chapter}-${m.route}`;
    expect(strategyTip(v, {})).toMatchObject({ id: key, title: `Start the wonder for “${m.name}”`, steps: [{}, { target: { kind: 'control', name: 'wonders' } }] });
    expect(strategyTip(v, {}, false, null, [{ type: 'SetProduction', city: home, item: wonder }])?.id).not.toBe(key);
    // A mission whose start was refused isn't under way, so its wonder isn't asked for (#5077).
    const offered = stand({ [`${m.chapter}.${m.route}`]: ['available', { cities: [{ city: home, deeds: m.deeds.map(() => deed(0, 1)), wonders: [{ option: { ...base.cities.find((c) => c.id === home)!.detail!.options[0]!, item: wonder }, other_sites: [] }] }] }] }, base);
    const begin: Order[] = [{ type: 'PursueMission', chapter: m.chapter, route: m.route, city: home }];
    expect(strategyTip(offered, {}, false, null, begin)?.id).toBe(key);
    expect(strategyTip(offered, {}, false, null, [], null, {}, [], null, undefined, begin)?.id).not.toBe(key);
    // The tip is resting: an idle city's own advice still asks for the wonder, as the turn button does, and never for another build.
    const idle = { ...v, units: [], cities: v.cities.map((c) => (c.id === home ? { ...c, detail: { ...c.detail!, producing: null, production_queue: [] } } : c)) };
    const advice = (x: PlayerView, tips: Record<string, number>, skipped: string[] = []) => advisorSuggestion({ view: x, orders: [], selection: null, humans: 1, touch: false,
      plan: [{ type: 'SetProduction', city: home, item: warrior }] } as Parameters<typeof advisorSuggestion>[0], ['welcome', 'report', 'howToWin', ...DISCOVERY_IDS], skipped, {}, tips);
    // Shown last turn, so every other tip waits as well.
    const resting = { [key.slice(4)]: 29, '#missionWonder': 1 };
    expect(pendingDecisions(idle, []).find((d) => d.kind === 'city')!.label).toMatch(/ the wonder in /);
    expect(advice(idle, resting)).toMatchObject({ id: `city:${home}`, title: `Start the wonder for “${m.name}”`, steps: [{}, { target: { kind: 'control', name: 'wonders' } }] });
    expect(JSON.stringify(advice(idle, resting, [key]) ?? {})).not.toContain(m.name);
    const plain = { ...idle, missions: [] };
    expect(advice(plain, resting)).toMatchObject({ id: `city:${home}`, steps: [{}, { target: { kind: 'control', name: 'build' } }] });
  });
  it('shows the world wonders, not the Yam Relay Station', () => {
    const target = { kind: 'control', name: 'wonders' } as const, step = { instruction: 'Choose a world wonder to build.', target };
    document.body.innerHTML = '<div class="city-panel"><section><button class="wonder-site" id="yam"></button></section><section class="cp-great-works"><button class="wonder-site"></button></section></div>';
    expect(targetElement(target)?.className).toBe('cp-great-works');
    expect(stepInstruction(step, targetElement(target))).toBe(step.instruction);
    document.body.innerHTML = '<div class="city-panel"><section><button class="wonder-site" id="yam"></button></section></div>';
    expect(targetElement(target)).toBeNull();
    document.body.innerHTML = '';
  });
  it('rings a great deed’s landmark in its city, and its action beside the map (#5028)', () => {
    document.body.innerHTML = '<div class="city-panel"><div class="production-choice"><button class="prod"></button></div><div class="production-choice" data-landmark="true"><button class="prod" id="yam"></button></div></div><section class="goal-action"><button class="goal-action-btn" id="tomb"></button></section>';
    expect(targetElement({ kind: 'control', name: 'landmark' })?.id).toBe('yam');
    expect(targetElement({ kind: 'control', name: 'greatDeed' })?.id).toBe('tomb');
    document.body.innerHTML = '';
  });
  it('says what is left while its city can’t build the wonder yet', () => {
    const [f, m] = FACTIONS.flatMap((x) => missionTree(x)!.missions.filter((y) => y.wonder !== undefined).map((y) => [x, y] as const))[0]!;
    const v = stand({ [`${m.chapter}.${m.route}`]: ['active', { city: home, deeds: m.deeds.map(() => deed(0, 1)) }] },
      { ...view, turn: 30, players: view.players.map((p) => (p.id === 0 ? { ...p, faction: f } : p)) });
    expect(wonderToChoose(v, missionNode(v, 0, m), [])).toBe('none');
    expect(strategyTip(v, {})?.id).toBe(`tip:missionRest:${m.chapter}-${m.route}`);
    const wonder: ProductionItem = { kind: 'Wonder', building: 'GreatLibrary', tile: v.cities.find((c) => c.id === home)!.pos };
    const orders: Order[] = [{ type: 'SetProduction', city: home, item: wonder }];
    expect(strategyTip(v, {}, false, null, orders)?.id).not.toBe(`tip:missionRest:${m.chapter}-${m.route}`);
  });
  it('never puts the Food project in front of a mission', () => {
    const food: ProductionItem = { kind: 'Project', project: 'Food' };
    const base: PlayerView = { ...view, turn: 30, cities: view.cities.map((c) => { const d = c.detail; if (c.id !== home || !d) return c;
      const yields = (n: number) => ({ ...d.yields, total: { ...d.yields.total, food: n } });
      return { ...c, population: 4, detail: { ...d, producing: warrior, yields: yields(1), options: [{ ...d.options[0]!, item: warrior, yields: yields(1) }, { ...d.options[0]!, item: food, yields: yields(9) }] } }; }) };
    const log = { missionRest: 25, '#missionRest': 1 };
    expect(strategyTip(base, log)).toMatchObject({ id: `tip:food:${home}`, steps: [{}, { target: { kind: 'control', name: 'build', value: 'p:Food' } }] });
    expect(strategyTip(stand({ '1.1': ['active', { city: home, deeds: [deed(0, 1)] }] }, base), log)?.id).not.toBe(`tip:food:${home}`);
  });
  it('says a mission’s project stops by itself, and that any other runs on', () => {
    const food: ProductionItem = { kind: 'Project', project: 'Food' };
    const making: PlayerView = { ...view, cities: view.cities.map((c) => (c.id === home ? { ...c, detail: { ...c.detail!, producing: food } } : c)) };
    const working = stand({ '1.1': ['active', { city: home, deeds: [deed(0, 1)], next: food }] }, making);
    const name = missionWork(working, home)!.name;
    const said = (v: PlayerView) => { const city = v.cities.find((c) => c.id === home)!, d = city.detail!;
      return productionAdvice({ view: v, cityId: home, orders: [], surplus: 0, yields: d.yields, idle: d.yields, options: [], queue: [], producing: food, turns: null, warning: null }).keep; };
    expect(said(working)).toBe(`Food project runs for “${name}” and stops by itself.`);
    expect(said(making)).toBe('Food project runs until you switch.');
  });
  it('answers how to win with what scores now', () => {
    const win = (era: number) => QUESTIONS.find((q) => q.id === 'win')!.answer({ view: { ...view, world_age: era }, orders: [], errors: [] }).text.join(' ');
    expect(win(1)).toContain('Rival capitals score VP now. Missions open in the Classical Age.');
    expect(win(2)).toContain('Missions and rival capitals score VP.');
  });
  it('says what a mission is saving beside an upgrade it offers for Gold', () => {
    const [f, m] = FACTIONS.filter((x) => x !== 'Inca').flatMap((x) => missionTree(x)!.missions.filter((y) => y.treasury !== undefined).map((y) => [x, y] as const))[0]!;
    const to = UNIT_STATS.Spearman.upgradesTo!, at = view.cities.find((c) => c.id === home)!.pos;
    const v = saving(f, m, 90, 150);
    const rich: PlayerView = { ...v, economy: { ...v.economy, gold: 900 }, stockpiles: v.stockpiles?.map((s) => ({ ...s, revealed: true, held: 50 })), research: { ...v.research, known: [...v.research.known, UNIT_STATS[to].requires!] },
      units: [{ ...view.units.find((u) => u.owner === 0)!, kind: 'Spearman', hp: 100, pos: at, upgrade_to: to, upgrade_cost: 10, upgrade_supply_blocker: null } as never] };
    const text = QUESTIONS.find((q) => q.id === 'upgrade')!.answer({ view: rich, orders: [], errors: [] }).text;
    expect(text.join(' ')).toContain('for 10 Gold');
    expect(text.at(-1)).toBe(savingWarning(rich));
  });
  it('never says to spend the Gold a mission saves, and adds the cost to advice that spends some', () => {
    // Not a people that is never told to spend: Switzerland saves for interest.
    const [f, m] = FACTIONS.filter((x) => x !== 'Switzerland' && x !== 'Inca').flatMap((x) => missionTree(x)!.missions.filter((y) => y.treasury !== undefined).map((y) => [x, y] as const))[0]!;
    const rich = (have: number): PlayerView => { const v = saving(f, m, have, 150); return { ...v, turn: 30, economy: { ...v.economy, gold: 900 }, cities: v.cities.map((c) => ({ ...c, detail: c.detail && { ...c.detail, producing: warrior } })) }; };
    // Every other tip has had its turn, so only Gold's is left to show.
    const log = { missionRest: 25, '#missionRest': 1 };
    expect(strategyTip(rich(150), log)?.id).toBe('tip:gold');
    expect(strategyTip(rich(90), log)?.id).not.toBe('tip:gold');
    const buys = (v: PlayerView): PlayerView => ({ ...v, city_buys: [{ city: home, buyer: 0, price: 100, blocker: null }] as never });
    expect(strategyTip(buys(rich(90)), log)).toMatchObject({ id: 'tip:buy', detail: savingWarning(rich(90)) });
    expect(strategyTip(buys(rich(150)), log)).toMatchObject({ id: 'tip:buy', detail: undefined });
  });
  it('leaves a mission’s city out of a new era’s builds', () => {
    const base: PlayerView = { ...view, turn: 100, units: [], research: { ...view.research, era: 4 },
      cities: view.cities.map((c) => (c.id === home ? { ...c, population: 6, detail: { ...c.detail!, producing: warrior, resistance: 0 } } : c)) };
    const working = stand({ '1.1': ['active', { city: home, deeds: [deed(0, 1)], next: granary }] }, base);
    const ctx = (v: PlayerView, more: object = {}) => ({ view: v, orders: [], selection: null, humans: 1, touch: false, plan: [], ...more }) as Parameters<typeof advisorSuggestion>[0];
    const tech = view.research.catalog.find((t) => t.era === 4)!.tech;
    const era = (v: PlayerView) => { const r = { ...v.research, known: [...v.research.known, tech], unlocks: [{ tech, name: 'Granary', item: granary } as never] };
      return JSON.stringify(advisorSuggestion(ctx({ ...v, research: r }, { eraUp: { era: 5, hash: 'x' }, plan: [{ type: 'SetProduction', city: home, item: granary }] }), ['welcome', 'report', 'howToWin'], [], {})); };
    expect(era(base)).toContain('You can now build Granary');
    expect(era(working)).not.toContain('You can now build Granary');
  });
});

describe('the first lesson on winning', () => {
  it('rings the missions line on a computer, whose See all it names', () => {
    const s = howToWin(view).steps[0]!;
    const target = { kind: 'control', name: 'missionTree' } as const;
    expect(s.target).toEqual(target);
    expect(s.instruction).toContain('See all');
    document.body.innerHTML = '<section data-testid="sidebar-missions"></section>';
    expect(targetElement(target)?.dataset.testid).toBe('sidebar-missions');
    // With a mission to begin as well, the lesson still rings See all; the tip to begin one rings its line.
    document.body.innerHTML = '<section data-testid="sidebar-missions"><button data-testid="open-missions"></button><button data-testid="mission-ready"></button></section>';
    expect(targetElement(target)?.dataset.testid).toBe('open-missions');
    expect(targetElement({ kind: 'control', name: 'missions' })?.dataset.testid).toBe('mission-ready');
    document.body.innerHTML = '';
  });
  // Which mission to begin is the player's ambition: the card offers the choice (`missionTip`), never the AI's pick.
  it('never passes on the mission the AI\'s plan would begin', () => {
    const v = stand({ '1.1': ['available', open()] });
    const plan: Order[] = [{ type: 'PursueMission', chapter: 1, route: 1, city: home }];
    const s = advisorSuggestion({ view: v, orders: [], selection: null, humans: 1, touch: false, plan } as Parameters<typeof advisorSuggestion>[0], ['welcome', 'report', 'howToWin'], [], {});
    expect(JSON.stringify(s ?? {})).not.toContain(text(1, 1).name);
  });
});

describe('the screens', () => {
  let root: Root, host: HTMLElement;
  const show = (node: React.ReactNode) => act(async () => root.render(node));
  const by = (id: string) => host.querySelector<HTMLButtonElement>(`[data-testid="${id}"]`);
  const load = (v: PlayerView) => useGame.setState({ views: [v], seat: 0, orders: [[]], net: null, vpExpanded: false, selection: null });
  beforeEach(() => { (globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true; host = document.body.appendChild(document.createElement('div')); root = createRoot(host); });
  afterEach(() => { act(() => root.unmount()); host.remove(); useMissionsUi.setState({ picking: null, city: null, slot: null, player: null }); });

  it('offers a subsidy only to an empire at War with somebody else, and says so', async () => {
    const tree = missionTree('Switzerland')!, m = tree.missions.find((t) => t.subsidy)!;
    const [ally, foe] = [...new Map(view.players.filter((p) => p.team !== view.team).map((p) => [p.team, p])).values()];
    const at = (state: 'War' | 'Peace'): PlayerView => ({ ...holding(stand({ [`${m.chapter}.${m.route}`]: ['active', { city: home, deeds: m.deeds.map(() => deed(20, 100)) }] }), 90),
      players: [{ ...view.players[0]!, faction: 'Switzerland' }, ally!, foe!],
      diplomacy: { ...view.diplomacy, deals: true, met: [ally!.team], relations: [{ ...view.diplomacy.relations[0]!, a: ally!.team, b: foe!.team, state }, { ...view.diplomacy.relations[0]!, a: view.team, b: ally!.team, state: 'Peace' }] } });
    const card = (v: PlayerView) => show(<MissionCardBody view={v} node={missionNode(v, 0, m, [])} tree={tree} mine orders={[]} />);
    await card(at('Peace'));
    expect(host.querySelector('.ms-gift select')).toBeNull();
    expect(host.textContent).toContain('No empire you can give Gold to is at War with another empire');
    await card(at('War'));
    expect(host.querySelector<HTMLSelectElement>('.ms-gift select')?.options.length).toBe(2);
    expect(host.textContent).toContain('Teammates and deals don’t count.');
  });
  it('offers a gift to a known ally, respects free Gold and never exposes excluded recipients', async () => {
    const tree = missionTree('Switzerland')!, m = tree.missions.find((t) => t.gift !== undefined && !t.subsidy)!;
    const base = stand({ [`${m.chapter}.${m.route}`]: ['active', { city: home, deeds: m.deeds.map(() => deed(20, 100)) }] });
    const ally = view.players.find((p) => p.team !== view.team)!;
    const v: PlayerView = { ...holding(base, 35), players: [{ ...view.players[0]!, faction: 'Switzerland' }, ally],
      diplomacy: { ...view.diplomacy, deals: true, met: [ally.team], relations: view.diplomacy.relations.map((r) => ({ ...r, state: 'Alliance' })) } };
    const card = (game: PlayerView, orders: Order[] = [], mine = true) =>
      show(<MissionCardBody view={game} node={missionNode(game, 0, m, orders)} tree={tree} mine={mine} orders={orders} />);
    const choices = () => host.querySelector<HTMLSelectElement>('.ms-gift select');
    await card(v);
    expect(choices()?.options.length).toBe(2);
    expect(host.textContent).toContain('80 Gold to go');
    await act(async () => { choices()!.selectedIndex = 1; choices()!.dispatchEvent(new Event('change', { bubbles: true })); });
    expect(host.querySelector('input')?.value).toBe('35');
    await card(v, [{ type: 'DeclareWar', against: ally.team }]);
    expect(choices()).toBeNull();
    expect(host.textContent).toContain('War');
    // A surprise war against another team brings this otherwise eligible recipient in as a defender.
    const war = { type: 'DeclareWar', against: 99 } as const;
    const defending: PlayerView = { ...v, diplomacy: { ...v.diplomacy, actions: [
      { order: war, effective_turn: v.turn, cost: 0, blocked_reason: null, new_wars: [{ team: ally.team, enemy: v.team }] },
    ] } };
    await card(defending, [war]);
    expect(choices()).toBeNull();
    await card(defending);
    expect(choices()?.options.length).toBe(2);
    await card({ ...v, diplomacy: { ...v.diplomacy, met: [] } });
    expect(host.textContent).toContain('Meet another team first');
    expect(choices()).toBeNull();
    await card({ ...v, players: [v.players[0]!, { ...ally, team: v.team }] });
    expect(choices()).toBeNull();
    for (const id of [v.me, ally.id]) {
      await card({ ...v, players: v.players.map((p) => p.id === id ? { ...p, faction: 'Inca' } : p) });
      expect(choices()).toBeNull();
      expect(host.textContent).toMatch(/use[s]? Gold/);
    }
    await card(v, [], false);
    expect(choices()).toBeNull();
    await card({ ...v, finished: true });
    expect(choices()).toBeNull();
    await card({ ...v, missions: v.missions!.map((x) => ({ ...x, deeds: x.deeds?.map(() => deed(100, 100)) })) });
    expect(host.querySelector('.ms-gift')).toBeNull();
  });

  it('suggests enough Gold to cover a negative gift balance and explains why', async () => {
    const tree = missionTree('Switzerland')!;
    const giftMission = tree.missions.find((t) => t.gift !== undefined && !t.subsidy)!;
    const subsidyMission = tree.missions.find((t) => t.subsidy)!;
    const [p1, p2] = [...new Map(view.players.filter((p) => p.team !== view.team).map((p) => [p.team, p])).values()];
    const india = { ...p1!, faction: 'India' as Faction };
    const egypt = { ...p2!, faction: 'Egypt' as Faction };
    const rel = view.diplomacy.relations[0]!;
    const makeView = (m: MissionText, gold: number, giftsBack: [number, number][], rivalFaction: Faction = 'India', subsidyWar = false, have = 0): PlayerView => ({
      ...holding(stand({ [`${m.chapter}.${m.route}`]: ['active', { city: home, deeds: m.deeds.map(() => deed(have, 100)), gifts_back: giftsBack }] }), gold),
      players: [{ ...view.players[0]!, faction: 'Switzerland' }, { ...india, faction: rivalFaction }, egypt],
      diplomacy: {
        ...view.diplomacy,
        deals: true,
        met: [india.team, egypt.team],
        relations: [
          { ...rel, a: view.team, b: india.team, state: 'Peace' },
          { ...rel, a: view.team, b: egypt.team, state: 'Peace' },
          { ...rel, a: india.team, b: egypt.team, state: subsidyWar ? 'War' : 'Peace' },
        ],
      },
    });
    const renderCard = (game: PlayerView, m: MissionText, orders: Order[] = [], mine = true) =>
      show(<MissionCardBody view={game} node={missionNode(game, 0, m, orders)} tree={tree} mine={mine} orders={orders} />);
    const pick = async (playerId: number) => {
      const sel = host.querySelector<HTMLSelectElement>('.ms-gift select')!;
      await act(async () => {
        sel.value = String(playerId);
        sel.dispatchEvent(new Event('change', { bubbles: true }));
      });
    };

    // Choosing India (balance -19) fills 119 and explains why; switching to Egypt (0) fills 100 with no note.
    const v = makeView(giftMission, 250, [[india.team, 19]]);
    await renderCard(v, giftMission);
    await pick(india.id);
    expect(host.querySelector('input')?.value).toBe('119');
    const note = host.querySelector('[data-testid="gift-back"]')?.textContent;
    expect(note).toBe('19 Gold from India counts against your gift, so it takes 119.');
    expect(artifactsIn(note!)).toEqual([]);
    expect(copyIssuesIn(note!)).toEqual([]);

    await pick(egypt.id);
    expect(host.querySelector('input')?.value).toBe('100');
    expect(host.querySelector('[data-testid="gift-back"]')).toBeNull();

    // Updating progress without unmounting refreshes the suggested amount for the same recipient.
    await renderCard(makeView(giftMission, 250, [[india.team, 19]], 'India', false, 81), giftMission);
    expect(host.querySelector('input')?.value).toBe('19');

    // Treasury below 119 clamps the input to free Gold, while the note still states the full 119 needed.
    await renderCard(makeView(giftMission, 50, [[india.team, 19]]), giftMission);
    await pick(india.id);
    expect(host.querySelector('input')?.value).toBe('50');
    expect(host.querySelector('[data-testid="gift-back"]')?.textContent)
      .toBe('19 Gold from India counts against your gift, so it takes 119.');

    // Plural people take "the".
    await renderCard(makeView(giftMission, 250, [[india.team, 19]], 'Aztecs'), giftMission);
    await pick(india.id);
    expect(host.querySelector('[data-testid="gift-back"]')?.textContent)
      .toBe('19 Gold from the Aztecs counts against your gift, so it takes 119.');

    // A queued gift to India (50) only contributes 31 after its -19 balance, so Egypt still needs 69.
    await renderCard(v, giftMission, [{ type: 'GiveGold', to: india.id, amount: 50 }]);
    await pick(egypt.id);
    expect(host.querySelector('input')?.value).toBe('69');
    expect(host.querySelector('[data-testid="gift-back"]')).toBeNull();

    // Once Egypt already has 100 queued, picking India reports that enough is queued rather than asking for 19.
    await renderCard(v, giftMission, [{ type: 'GiveGold', to: egypt.id, amount: 100 }]);
    await pick(india.id);
    expect(host.querySelector('[data-testid="gift-back"]')).toBeNull();
    expect(host.textContent).toContain('You’ve already queued at least 100 Gold in gifts.');

    // A subsidy mission also covers a negative balance for an eligible recipient.
    const sub = makeView(subsidyMission, 250, [[india.team, 19]], 'India', true);
    await renderCard(sub, subsidyMission);
    await pick(india.id);
    expect(host.querySelector('input')?.value).toBe('119');
    expect(host.querySelector('[data-testid="gift-back"]')?.textContent)
      .toBe('19 Gold from India counts against your gift, so it takes 119.');

    // A rival's card never shows the gift balance.
    await renderCard(v, giftMission, [], false);
    expect(host.querySelector('.ms-gift')).toBeNull();
    expect(host.querySelector('[data-testid="gift-back"]')).toBeNull();
  });

  it('the card reads the live need, not the number in the rule', async () => {
    const v = stand({ '1.1': ['active', { city: home, deeds: text(1, 1).deeds.map(() => deed(1, 77)) }] });
    await show(<MissionCardBody view={v} node={missionNode(v, 0, text(1, 1))} tree={missionTree('Russia')!} mine />);
    expect(host.textContent).toContain('1/77');
    expect(host.textContent).toContain(text(1, 1).history);
  });
  it('How to Play names no faction goal and no Age card', async () => {
    load(view);
    for (const section of ['victory', 'factions', 'combat', 'controls', 'cities'] as const) {
      await show(<GuideContent section={section} />);
      expect(host.textContent!.length, section).toBeGreaterThan(200);
      expect(host.textContent, section).not.toMatch(/faction goal|goal action|goal’s VP|whoever holds its city scores|Age cards? (?:is|are|scores?|paid)/i);
    }
  });
  it('a rival’s card never speaks to you as its owner', async () => {
    for (const [f, tree] of missionTrees()!) for (const m of tree.missions) {
      expect([...m.rival_site, ...m.rival_deeds].join(' '), `${f} ${m.name}`).not.toMatch(/\byou(r|rs)?\b/i);
      expect(m.rival_deeds).toHaveLength(m.deeds.length);
    }
    const far = missionTree('Russia')!.missions.find((m) => m.site.some((s) => s.includes('from your capital')))!;
    await show(<MissionCardBody view={view} node={missionNode(view, 1, far)} tree={missionTree('Russia')!} mine={false} />);
    expect(host.textContent).toContain('from their capital');
    expect(host.textContent!.replace(far.history, '')).not.toMatch(/\byour?\b/);
  });
  it('one click on a city gives it the mission: nothing else to press, and no switch', async () => {
    const v = stand({ '1.1': ['available', { cities: [{ city: home, deeds: text(1, 1).deeds.map((_, i) => deed(i ? 0 : 4, 4)), next: granary }] }] });
    load(v);
    useMissionsUi.setState({ picking: { chapter: 1, route: 1 } });
    await show(<MissionPicker view={v} />);
    expect(host.textContent).toContain('First: ');
    expect(host.querySelector('.ms-has')!.textContent).toContain(text(1, 1).deeds[0]);
    expect(host.querySelector('input, [role="switch"]')).toBeNull();
    await act(async () => by(`mission-city-${home}`)!.click());
    const orders = useGame.getState().orders[0]!;
    expect(orders[0]).toEqual({ type: 'PursueMission', chapter: 1, route: 1, city: home });
    expect(describeOrder(orders[0]!, v)).toContain(`begin the mission “${text(1, 1).name}”`);
    expect(useMissionsUi.getState().picking).toBeNull();
    await show(<SidebarMissions view={v} />);
    expect(by('side-mission-1-1')!.textContent).toContain(`1 of ${text(1, 1).deeds.length}`);
    expect(host.textContent).not.toMatch(/turn end|Beginning/i);
  });
  it('takes a city tapped on the map, and never one opened from the question bar, a search or an alert', async () => {
    const v = stand({ '1.1': ['available', { cities: [{ city: home, deeds: text(1, 1).deeds.map(() => deed(0, 4)), next: granary }] }] });
    load(v);
    useMissionsUi.setState({ picking: one, tapped: null });
    await show(<MissionPicker view={v} />);
    await act(async () => QUESTIONS.find((q) => q.id === 'food')!.answer({ view: v, orders: [], errors: [], city: v.cities.find((c) => c.id === home) }).show!.go(useGame.getState()));
    expect(useGame.getState().orders[0]).toEqual([]);
    expect(useGame.getState().selection).toEqual({ kind: 'city', id: home });
    expect(useMissionsUi.getState().picking).toBeNull();
    useGame.setState({ selection: null });
    useMissionsUi.setState({ picking: one });
    await show(<MissionPicker view={v} />);
    const empty = { q: 0, r: 0 };
    expect(v.cities.some((c) => c.pos.q === 0 && c.pos.r === 0)).toBe(false);
    await act(async () => { expect(pickerClick(empty)).toBe(true); });
    expect(useMissionsUi.getState().picking).toEqual(one);
    await act(async () => { expect(pickerClick(v.cities.find((c) => c.id === home)!.pos)).toBe(true); });
    expect(useGame.getState().orders[0]![0]).toEqual({ type: 'PursueMission', chapter: 1, route: 1, city: home });
    expect(useMissionsUi.getState()).toMatchObject({ picking: null, tapped: null });
  });
  it('lets go of the map and forgets the choice when the game is left or another begins', async () => {
    const v = stand({ '1.1': ['available', { cities: [{ city: home, deeds: text(1, 1).deeds.map(() => deed(0, 4)), next: granary }] }] });
    load(v);
    useMissionsUi.setState({ picking: one });
    await show(<MissionPicker view={v} />);
    expect(useMissionsUi.getState().live).toBe(true);
    await show(<></>);
    expect(useMissionsUi.getState().live).toBe(false);
    expect(pickerClick(v.cities.find((c) => c.id === home)!.pos)).toBe(false);
    // Another missions game, with the same mission open in it, does not come up already choosing.
    await act(async () => useGame.setState(resetSessionUi()));
    expect(useMissionsUi.getState()).toMatchObject({ picking: null, slot: null, tapped: null });
    await show(<MissionPicker view={v} />);
    expect(by('mission-picker')).toBeNull();
    // Nor does the next player on a shared screen find it open.
    useMissionsUi.setState({ picking: one });
    await act(async () => useGame.setState({ seat: 1 }));
    expect(useMissionsUi.getState().picking).toBeNull();
    useGame.setState({ seat: 0 });
  });
  it('a mission with everything done begins, and says when it scores', async () => {
    const deeds = text(1, 1).deeds.map(() => deed(1, 1)), v = stand({ '1.1': ['available', { cities: [{ city: home, deeds }] }] });
    load(v);
    useMissionsUi.setState({ picking: one });
    await show(<MissionPicker view={v} />);
    expect(by(`mission-city-${home}`)!.textContent).toContain('All done: scores next turn');
    await act(async () => by(`mission-city-${home}`)!.click());
    const orders = useGame.getState().orders[0]!, tree = missionTree('Russia')!;
    expect(orders).toEqual([{ type: 'PursueMission', chapter: 1, route: 1, city: home }]);
    expect(useGame.getState().notice?.text).toMatch(/ is all done in .+\. It scores next turn\.$/);
    await show(<MissionCardBody view={v} node={missionNode(v, 0, text(1, 1), orders)} tree={tree} mine orders={orders} />);
    expect(by('mission-work')!.textContent).toBe('Everything is done. It scores when next turn ends.');
    const later = stand({ '1.1': ['active', { city: home, deeds }] });
    await show(<MissionCardBody view={later} node={missionNode(later, 0, text(1, 1))} tree={tree} mine />);
    expect(by('mission-work')!.textContent).toBe('Everything is done. It scores when this turn ends.');
  });
  it('Cancel mission takes back this turn’s order; Stop mission is for one already running; neither is a cross', async () => {
    const begun = stand({ '1.1': ['available', open()] });
    load(begun);
    useGame.setState({ orders: [beginIn([], begun, { chapter: 1, route: 1 }, home)] });
    const orders = useGame.getState().orders[0]!;
    await show(<MissionActions view={begun} node={missionNode(begun, 0, text(1, 1), orders)} orders={orders} onOpen={() => {}} />);
    expect(by('mission-cancel')!.textContent).toBe('Cancel mission');
    expect(by('mission-stop')).toBeNull();
    await act(async () => by('mission-cancel')!.click());
    expect(useGame.getState().orders[0]).toEqual([]);
    const running = stand({ '1.1': ['active', { city: home, deeds: [deed(2, 2), deed(0, 1)] }] });
    load(running);
    await show(<MissionActions view={running} node={missionNode(running, 0, text(1, 1))} orders={[]} onOpen={() => {}} />);
    expect(by('mission-stop')!.textContent).toBe('Stop mission');
    await act(async () => by('mission-stop')!.click());
    const stopped = useGame.getState().orders[0]!;
    expect(stopped).toEqual([{ type: 'PursueMission', chapter: 1, route: 1, city: null }]);
    await show(<MissionActions view={running} node={missionNode(running, 0, text(1, 1), stopped)} orders={stopped} onOpen={() => {}} />);
    expect(host.querySelector('.btn.primary')!.textContent).toBe('Keep going');
  });
  it('before the Classical Age the sidebar and the page say how to win and show no tree', async () => {
    const v = early;
    load(v);
    await show(<SidebarMissions view={v} />);
    expect(host.textContent).toMatch(/Get \d+ VP and hold them for 10 turns\. Missions open in the Classical Age\./);
    expect(by('open-missions')).toBeNull();
    await show(<MissionsPage view={v} close={() => {}} closeRef={{ current: null }} ledger={null} />);
    expect(by('missions-later')!.textContent).toContain(beforeMissions(v));
    expect(host.querySelector('.ms-node')).toBeNull();
  });
  it('the tree is eight Ages of two missions, and a rival’s has nothing to press', async () => {
    load(view);
    await show(<MissionsPage view={view} close={() => {}} closeRef={{ current: null }} ledger={null} />);
    expect(host.querySelectorAll('.ms-node')).toHaveLength(16);
    expect([...host.querySelectorAll('.ms-age')].map((h) => h.firstChild!.textContent)).toEqual(missionTree('Russia')!.missions.filter((m) => m.route === 1).map((m) => ageName(m.age_name)));
    expect(host.querySelectorAll('.ms-links')).toHaveLength(7);
    // One mission is the finish, and its line and the one to its partner both start at the Age.
    expect([...host.querySelectorAll('.ms-node.finish')].map((n) => n.getAttribute('data-testid'))).toEqual(['mission-8-2']);
    expect(host.querySelectorAll('.ms-fork')).toHaveLength(2);
    expect(by('mission-goal')!.textContent).toContain(text(8, 2).name);
    const met = { ...view, diplomacy: { ...view.diplomacy!, met: view.players.filter((p) => p.team !== view.team).map((p) => p.team) } };
    load(met);
    await act(async () => useMissionsUi.setState({ player: 1, slot: null }));
    await show(<MissionsPage view={met} close={() => {}} closeRef={{ current: null }} ledger={null} />);
    expect(host.querySelector('.ms-foot')).toBeNull();
    expect(by('mission-todo')).toBeNull();
  });
  it('a teammate looking on can read the tree and order nothing', async () => {
    load(stand({ '1.1': ['available', open()] }));
    const observer = useGame.getState().observer, v = useGame.getState().views![0]!;
    const page = <MissionsPage view={v} close={() => {}} closeRef={{ current: null }} ledger={null} />;
    await show(page);
    expect(by('mission-choose')).toBeTruthy();
    useGame.setState({ observer: { ...observer, active: true } });
    await show(page);
    expect(host.querySelectorAll('.ms-node')).toHaveLength(16);
    expect(by('mission-choose')).toBeNull();
    expect(by('mission-todo')).toBeNull();
    useGame.setState({ observer });
  });
  it.each(['landmark', 'wonder'] as const)('shows a chosen %s on the mission card (#5168)', async (kind) => {
    const tree = missionTree('Byzantium')!, city = view.cities.find((c) => c.id === home)!;
    const m = tree.missions.find((row) => (kind === 'landmark' ? row.great_deed : row.wonder) !== undefined)!;
    const item: ProductionItem = kind === 'landmark' ? { kind: 'Building', building: 'WallsOfConstantinople' }
      : { kind: 'Wonder', building: 'GreatLibrary', tile: city.pos };
    const name = itemName(item, 'Byzantium'), settler: ProductionItem = { kind: 'Unit', unit: 'Settler' };
    const v = stand({ [`${m.chapter}.${m.route}`]: ['active', { city: home, deeds: m.deeds.map(() => deed(0, 1)) }] },
      { ...view, turn: 30, players: view.players.map((p) => p.id === 0 ? { ...p, faction: 'Byzantium' } : p) });
    const check = async (queue: ProductionItem[], producing: ProductionItem | null, turns: number | null, next?: ProductionItem) => {
      const current = { ...v, cities: [{ ...city, detail: { ...city.detail!, producing, turns_to_complete: turns } }] };
      const orders: Order[] = [{ type: 'SetProductionQueue', city: home, queue }];
      const node = missionNode(current, 0, m, orders);
      if (next) node.view = { ...node.view!, next };
      await show(<MissionCardBody view={current} node={node} tree={tree} mine orders={orders} />);
      return by('mission-work')!.textContent;
    };
    expect(await check([item], settler, 3)).toBe(`${city.name} starts the ${name} when the turn ends.`);
    expect(await check([item, settler], item, 21)).toBe(`${city.name} is building the ${name}: 21 turns left.`);
    expect(await check([item], item, 1)).toContain('1 turn left.');
    expect(await check([item], item, null)).toBe(`${city.name} is building the ${name}.`);
    expect(await check([settler, item], item, 7)).toBe(`${city.name} finishes Settler first. Also in its queue: ${name}.`);
    expect(await check([{ kind: 'Project', project: 'Gold' }, item], null, null)).toContain('This mission waits.');
    expect(await check([item], item, 7, settler)).toContain('then Settler for this mission.');
  });

  it('opens the city buying the landmark even when the mission is elsewhere (#5168)', async () => {
    const tree = missionTree('India')!, m = tree.missions.find((row) => row.great_deed !== undefined)!;
    const v = stand({ [`${m.chapter}.${m.route}`]: ['active', { city: home, deeds: m.deeds.map(() => deed(0, 1)) }] },
      { ...view, players: view.players.map((p) => p.id === 0 ? { ...p, faction: 'India' } : p),
        cities: [...view.cities, { ...view.cities.find((c) => c.id === home)!, id: 901, name: 'Agra' }] });
    const orders: Order[] = [{ type: 'BuyItem', city: 901, item: { kind: 'Building', building: 'ImperialDiwan' } }];
    const node = missionNode(v, 0, m, orders);
    load(v);
    await show(<><MissionCardBody view={v} node={node} tree={tree} mine orders={orders} />
      <MissionActions view={v} node={node} orders={orders} onOpen={() => {}} /></>);
    expect(by('mission-work')!.textContent).toBe('You are buying the Imperial Diwan in Agra.');
    expect(by('mission-landmark')!.textContent).toBe('Open Agra');
    await act(async () => by('mission-landmark')!.click());
    expect(useGame.getState().selection).toEqual({ kind: 'city', id: 901 });
  });

  it('a world wonder is yours to choose: the bar and the card say so until one is in the city’s queue', async () => {
    const [f, m] = FACTIONS.flatMap((x) => missionTree(x)!.missions.filter((y) => y.wonder !== undefined).map((y) => [x, y] as const))[0]!;
    const site = view.cities.find((c) => c.id === home)!.pos, wonder: ProductionItem = { kind: 'Wonder', building: 'GreatLibrary', tile: site };
    const cannot = stand({ [`${m.chapter}.${m.route}`]: ['active', { city: home, deeds: m.deeds.map(() => deed(0, 1)) }] }, { ...view, players: view.players.map((p) => (p.id === 0 ? { ...p, faction: f } : p)) });
    const v: PlayerView = { ...cannot, cities: cannot.cities.map((c) => (c.id === home ? { ...c, detail: { ...c.detail!, options: [...c.detail!.options, { ...c.detail!.options[0]!, item: wonder }] } } : c)) };
    load(v);
    const node = missionNode(v, 0, m);
    expect(wonderToChoose(cannot, node, [])).toBe('none');
    expect(wonderToChoose(v, node, [])).toBe('now');
    expect(standWords(v, node, true)).toBe('Start the wonder');
    expect(standWords(cannot, node, true)).toMatch(/^0 of/);
    await show(<MissionsPage view={v} close={() => {}} closeRef={{ current: null }} ledger={null} />);
    expect(by('mission-todo')!.textContent).toContain(`Start the wonder for ${m.name}`);
    await show(<MissionActions view={v} node={node} orders={[]} onOpen={() => {}} />);
    await act(async () => by('mission-wonder')!.click());
    expect(useGame.getState().selection).toEqual({ kind: 'city', id: home });
    expect(pendingDecisions(v, []).find((d) => d.kind === 'city')!.label).toMatch(/^Start the wonder in /);
    expect(pendingDecisions(cannot, []).find((d) => d.kind === 'city')!.label).toMatch(/^Choose what /);
    // It heads the list, ahead of one nearer to done.
    const other = missionTree(f)!.missions.find((x) => x.chapter !== m.chapter)!;
    const both = { ...v, missions: v.missions!.map((x) => (x.chapter === other.chapter && x.route === other.route ? { ...x, status: 'active' as const, city: 901, deeds: other.deeds.map(() => deed(3, 4)) } : x)) };
    expect(missionSummary(both).active.map((n) => n.text.name)).toEqual([m.name, other.name]);
    const cityHere = v.cities.find((c) => c.id === home)!;
    // The sidebar asks in the same words, and goes to the same place.
    useGame.setState({ selection: null });
    await show(<SidebarMissions view={v} />);
    const row = by(`side-mission-${m.chapter}-${m.route}`)!;
    expect(row.textContent).toContain('Start the wonder · ');
    await act(async () => row.click());
    expect(useGame.getState().selection).toEqual({ kind: 'city', id: home });
    expect(useMissionsUi.getState().slot).toBeNull();
    const chosen: Order[] = [{ type: 'SetProduction', city: home, item: wonder }];
    expect(wonderToChoose(v, node, chosen)).toBeNull();
    // Without its mission the city may not go on with the wonder: stopping takes it out, and taking that back returns it.
    const building = { ...v, cities: v.cities.map((c) => (c.id === home ? { ...c, detail: { ...c.detail!, producing: wonder, production_queue: [{ kind: 'Unit', unit: 'Spearman' } as ProductionItem] } } : c)) };
    const stopped = stopIn([], building, m);
    expect(productionQueue(stopped, home, building.cities.find((c) => c.id === home)!.detail!.producing, [])).toEqual([{ kind: 'Unit', unit: 'Spearman' }]);
    expect(withoutMission(stopped, building, m)).toEqual([]);
    const option = cityHere.detail!.options.at(-1)!;
    const host = { city: home, deeds: m.deeds.map(() => deed(0, 1)), wonders: [{ option, other_sites: [] }] };
    const fresh = stand({ [`${m.chapter}.${m.route}`]: ['available', { cities: [host] }] }, cannot);
    const buy: Order = { type: 'BuyItem', city: home, item: { kind: 'Unit', unit: 'Spearman' } };
    const prior: Order = { type: 'PursueMission', chapter: other.chapter, route: other.route, city: 901 };
    const begun = beginIn([buy, prior], fresh, m, home);
    expect(wonderToChoose(fresh, missionNode(fresh, 0, m, begun), begun)).toBe('now');
    const picked = setProductionQueue(begun, home, [wonder, buy.item]);
    expect(picked).toEqual([{ type: 'PursueMission', chapter: m.chapter, route: m.route, city: home }, { type: 'SetProductionQueue', city: home, queue: [wonder, buy.item] }, buy, prior]);
    const undone = withoutMission(JSON.parse(JSON.stringify(picked)), fresh, m);
    expect(productionQueue(undone, home, null)).toEqual([buy.item]);
    expect(cityAfterMission(v, cityHere, stopped).detail!.options).not.toContain(option);
    expect(cityAfterMission(fresh, cannot.cities.find((c) => c.id === home)!, begun).detail!.options).toContain(option);
    load(fresh);
    useMissionsUi.setState({ picking: { chapter: m.chapter, route: m.route } });
    await show(<MissionPicker view={fresh} />);
    await act(async () => by(`mission-city-${home}`)!.click());
    expect(useGame.getState().notice?.text).toMatch(/ takes on “.+”.*\. Choose a wonder now\.$/);
  });
  it('the bar names what is under way, this turn’s too, and folds the ones that can begin into one button', async () => {
    const v = stand({ '1.1': ['available', open()], '1.2': ['available', open()], '2.1': ['available', open()] }, { ...view, cities: [...view.cities, { ...view.cities.find((c) => c.id === home)!, id: 901, name: 'City 901' }] });
    v.missions = v.missions!.map((x) => (x.cities ? { ...x, cities: [...x.cities, { ...x.cities[0]!, city: 901 }] } : x));
    load(v);
    const page = <MissionsPage view={v} close={() => {}} closeRef={{ current: null }} ledger={null} />;
    await show(page);
    expect(by('mission-todo-ready')!.textContent).toBe('3 missions can begin');
    await act(async () => useGame.setState({ orders: [beginIn([], v, two, home)] }));
    await show(page);
    expect(by('mission-todo')!.querySelector('button')!.textContent).toContain(`Finish ${text(1, 2).name}`);
    expect(by('mission-todo-ready')!.textContent).toBe('2 missions can begin');
  });
  it('with two under way, a third’s card leads to each of them, not to cities that cannot help', async () => {
    const cities = [home, 901].map((city) => ({ city, deeds: [deed(0, 1)] })), under = (city: number): [MissionStatus, Partial<MissionView>] => ['active', { city, deeds: [deed(0, 1)] }];
    const v = stand({ '1.1': under(home), '1.2': under(901), '2.1': ['available', { cities }] }, { ...view, cities: [...view.cities, { ...view.cities.find((c) => c.id === home)!, id: 901, name: 'City 901' }] });
    const opened: unknown[] = [], third = missionNode(v, 0, text(2, 1));
    await show(<MissionActions view={v} node={third} orders={[]} onOpen={(s) => opened.push(s)} />);
    expect(by('mission-choose')).toBeNull();
    expect(by('mission-busy-1-1')!.textContent).toBe(`Open “${text(1, 1).name}”`);
    await act(async () => by('mission-busy-1-2')!.click());
    expect(opened).toEqual([two]);
    const tree = missionTree('Russia')!;
    await show(<><MissionCardBody view={v} node={third} tree={tree} mine /><MissionTree view={v} tree={tree} rows={missionRows(v, tree, 0)} orders={[]} mine selected={null} onSelect={() => {}} /></>);
    expect(host.querySelector('.ms-line')!.textContent).toContain('2 missions already under way');
    expect(by('mission-2-1')!.textContent).toContain('2 missions already under way');
  });
  it('a Treasury deed shows your treasury and the total to reach, and never a rival’s total', async () => {
    const [f, m] = saver();
    const v = holding(saving(f, m, 0, 150), 160);
    await show(<MissionCardBody view={v} node={missionNode(v, 0, m)} tree={missionTree(f)!} mine />);
    expect(host.textContent).toContain('160 of 310 Gold');
    const bar = host.querySelector<HTMLElement>('.saving .ms-bar i')!.style.width;
    expect(parseFloat(bar)).toBeCloseTo(100 * 160 / 310, 1);
    await show(<DeedPips node={missionNode(v, 0, m)} />);
    expect(host.querySelectorAll<HTMLElement>('.ms-pips em')[m.treasury!]!.style.width).toBe(bar);
    await show(<MissionCardBody view={v} node={missionNode(v, 0, m)} tree={missionTree(f)!} mine />);
    expect(host.textContent).toMatch(/Raise your treasury by [\d,]+ Gold/);
    await show(<MissionCardBody view={v} node={missionNode(v, 0, m)} tree={missionTree(f)!} mine={false} />);
    expect(host.textContent).toMatch(/Raise their treasury by [\d,]+ Gold/);
    expect(host.textContent).not.toContain('310');
  });
  it('growth, great deeds, hold turns, and multi-step war deeds show their live counts on the card and in the bars', async () => {
    const check = async (f: Faction, m: MissionText, i: number, d: DeedProgress, words: string, percent: number) => {
      const v = stand({ [`${m.chapter}.${m.route}`]: ['active', { city: home, deeds: m.deeds.map((_, j) => (j === i ? d : deed(0, 1))) }] });
      const node = missionNode(v, 0, m);
      await show(<><MissionCardBody view={v} node={node} tree={missionTree(f)!} mine /><DeedPips node={node} /></>);
      const li = host.querySelectorAll<HTMLElement>('.ms-deeds li')[i]!;
      expect(li.querySelector('.ms-count')!.textContent).toBe(words);
      for (const bar of [li.querySelector<HTMLElement>('.ms-bar i')!, host.querySelectorAll<HTMLElement>('.ms-pips em')[i]!]) expect(parseFloat(bar.style.width)).toBeCloseTo(percent, 1);
      expect(node.percent).toBe(Math.floor(Math.min(99, percent) / m.deeds.length));
    };
    const find = (f: Faction, key: 'grow' | 'great_deed' | 'concession') => missionTree(f)!.missions.find((m) => m[key] !== undefined)!;
    const g = find('Russia', 'grow'), e = find('Egypt', 'great_deed'), c = find('Byzantium', 'concession');
    const h = missionTree('Byzantium')!.missions.find((m) => m.name === 'Drive out your hireling')!;
    const k = missionTree('Byzantium')!.missions.find((m) => m.terms?.kind === 'keep')!;
    const t = missionTree('Rome')!.missions.find((m) => m.terms?.kind === 'triumph')!;
    await check('Russia', g, g.grow!, { have: 1, need: 3, done: false, total: [7, 9] }, '7 of 9 population', 700 / 9);
    await check('Egypt', e, e.great_deed!, { have: 0, need: 1, done: false, total: [5, 15] }, '5/15', 100 / 3);
    await check('Byzantium', h, h.take!, { have: 0, need: 1, done: false, total: [2, 3] }, '2/3 turns', 200 / 3);
    await check('Byzantium', k, k.take!, { have: 0, need: 1, done: false, total: [1, 2] }, '1/2 steps', 50);
    await check('Rome', t, t.take!, { have: 0, need: 1, done: false, total: [2, 3] }, '2/3 steps', 200 / 3);
    await check('Byzantium', c, c.concession!, { have: 0, need: 1, done: false, total: [1, 2] }, '1/2 steps', 50);
  });
  it('a Royal Tomb in lost hands is to retake, not to build: no turns are counted, on the card or the tree', async () => {
    const tree = missionTree('Egypt')!, m = tree.missions.find((x) => x.great_deed !== undefined)!, i = m.great_deed!;
    const page = (done: boolean, holder: number | null) => {
      const v = { ...stand({ [`${m.chapter}.${m.route}`]: ['active', { city: home, deeds: m.deeds.map((_, j) => (j === i ? deed(done ? 1 : 0, 1) : deed(0, 280))) }] }), royal_tombs: holder === null ? [] : [{ of: 0, city: 77, name: 'Memphis', holder, at: { q: 0, r: 0 } }] } as PlayerView;
      return <><MissionCardBody view={v} node={missionNode(v, 0, m)} tree={tree} mine /><MissionTree view={v} tree={tree} rows={missionRows(v, tree, 0)} orders={[]} mine selected={null} onSelect={() => {}} /></>;
    };
    const row = () => host.querySelectorAll<HTMLElement>('.ms-deeds li')[i]!, node = () => by(`mission-${m.chapter}-${m.route}`)!.textContent;
    await show(page(false, 1));
    expect(row().textContent).toBe('Retake Memphis and its Royal Tomb');
    expect(row().querySelector('.ms-count, .ms-bar')).toBeNull();
    expect(node()).toContain('Retake Memphis and its Royal Tomb');
    for (const [done, holder] of [[true, 0], [false, null]] as const) {
      await show(page(done, holder));
      expect(row().textContent).toContain(m.deeds[i]);
      expect(host.textContent).not.toContain('Retake');
    }
  });
  it('a lost mission shows no prize to win, on the card and on the tree, also once it is begun again', async () => {
    const tree = missionTree('Russia')!, m = text(4, 1), where = { cities: [{ city: home, deeds: m.deeds.map(() => deed(0, 1)) }] };
    const page = (v: PlayerView, orders: Order[]) => <><MissionCardBody view={v} node={missionNode(v, 0, m, orders)} tree={tree} mine orders={orders} /><MissionTree view={v} tree={tree} rows={missionRows(v, tree, 0, orders)} orders={orders} mine selected={null} onSelect={() => {}} /></>;
    const lost = stand({ '4.1': ['lost', { ...where, prize_given: true }] }), again = beginIn([], lost, m, home);
    for (const orders of [[], again]) {
      await show(page(lost, orders));
      expect(by('mission-prize')!.textContent).toBe(`${m.prize.name}You already got this prize.`);
      const node = by('mission-4-1')!;
      expect(node.dataset.state).toBe(orders.length ? 'active' : 'lost');
      expect(node.querySelector('.ms-gives')!.textContent).toBe('1 VP');
      expect(node.querySelector('.ms-chip')).toBeNull();
      expect(node.getAttribute('aria-label')).not.toContain(m.prize.name);
    }
    await show(page(stand({ '4.1': ['available', where] }), []));
    expect(by('mission-prize')!.textContent).toBe(`${m.prize.name}${m.prize.rule}`);
    expect(by('mission-4-1')!.querySelector('.ms-gives')!.textContent).toBe(`1 VP + ${m.prize.name}`);
  });
  it('a move this turn does not offer the city already on the mission', async () => {
    const v = stand({ '1.2': ['available', open()] });
    load(v);
    useGame.setState({ orders: [beginIn([], v, two, home)] });
    useMissionsUi.setState({ picking: two });
    await show(<MissionPicker view={v} />);
    const row = by(`mission-city-${home}`)!, before = useGame.getState().orders[0];
    expect(row.textContent).toContain('Working on it now');
    expect(row.textContent).not.toContain('Choose');
    expect(row.getAttribute('aria-disabled')).toBe('true');
    await act(async () => row.click());
    expect(useGame.getState().orders[0]).toBe(before);
    expect(useMissionsUi.getState().picking).not.toBeNull();
  });
  it('the city list takes the focus only when a key opened it, so after a click Return still ends the turn', async () => {
    const v = stand({ '1.1': ['available', open()] });
    for (const detail of [0, 1]) {
      load(v);
      useMissionsUi.setState({ picking: null });
      await show(<MissionActions view={v} node={missionNode(v, 0, text(1, 1))} orders={[]} onOpen={() => {}} />);
      // A key press on a button clicks with no pointer count.
      await act(async () => { by('mission-choose')!.dispatchEvent(new MouseEvent('click', { bubbles: true, detail })); });
      await show(<MissionPicker view={v} />);
      expect(document.activeElement === by(`mission-city-${home}`)).toBe(detail === 0);
    }
  });
  it('a city that cannot host it gives its reason and cannot be chosen', async () => {
    const v = stand({ '1.1': ['available', { cities: [{ city: home, blocker: 'Not on the coast' }] }] });
    load(v);
    useMissionsUi.setState({ picking: { chapter: 1, route: 1 } });
    await show(<MissionPicker view={v} />);
    expect(host.textContent).toContain('Not on the coast');
    await act(async () => by(`mission-city-${home}`)!.click());
    expect(useGame.getState().orders[0]).toEqual([]);
    expect(useMissionsUi.getState().picking).not.toBeNull();
  });
  it('places the mission history directly under why and above the prize (#5330)', async () => {
    const tree = missionTree('Russia')!, m = text(1, 1), v = stand({ '1.1': ['available', open()] });
    load(v);
    await show(<MissionCardBody view={v} node={missionNode(v, 0, m)} tree={tree} mine orders={[]} />);
    const why = host.querySelector('.ms-why-text')!;
    const history = host.querySelector('.ms-history')!;
    const prize = by('mission-prize')!;
    expect(why.nextElementSibling).toBe(history);
    expect(history.nextElementSibling).toBe(prize);
  });
  it('shows the Raid how-to on a mission card while a Raid deed remains (with touch wording), and hides it once done or on a rival card (#5403)', async () => {
    const [faction, m] = FACTIONS.flatMap((x) => missionTree(x)!.missions.filter((y) => y.deeds.some((d) => d.startsWith('Pillage '))).map((y) => [x, y] as const))[0]!;
    const tree = missionTree(faction)!, raidIdx = m.deeds.findIndex((d) => d.startsWith('Pillage '));
    const base: PlayerView = { ...view, players: view.players.map((p) => (p.id === 0 ? { ...p, faction } : p)) };
    const avail = stand({ [`${m.chapter}.${m.route}`]: ['available', { cities: [{ city: home, deeds: m.deeds.map(() => deed(0, 2)) }] }] }, base);
    load(avail);
    await show(<MissionCardBody view={avail} node={missionNode(avail, 0, m)} tree={tree} mine orders={[]} />);
    expect(by('mission-raid-howto')?.textContent).toBe(raidHowTo(false));
    // Touch mode says "tap Pillage".
    vi.stubGlobal('matchMedia', () => ({ matches: true, addEventListener: () => {}, removeEventListener: () => {} }));
    try {
      await show(<MissionCardBody key="touch" view={avail} node={missionNode(avail, 0, m)} tree={tree} mine orders={[]} />);
      expect(by('mission-raid-howto')?.textContent).toBe(raidHowTo(true));
    } finally {
      vi.unstubAllGlobals();
    }
    // Active with Raid done -> hidden.
    const doneDeeds = m.deeds.map((_, i) => deed(i === raidIdx ? 2 : 0, 2));
    const activeDone = stand({ [`${m.chapter}.${m.route}`]: ['active', { city: home, deeds: doneDeeds }] }, base);
    await show(<MissionCardBody view={activeDone} node={missionNode(activeDone, 0, m)} tree={tree} mine orders={[]} />);
    expect(by('mission-raid-howto')).toBeNull();
    // Rival tree -> hidden.
    await show(<MissionCardBody view={avail} node={missionNode(avail, 0, m)} tree={tree} mine={false} orders={[]} />);
    expect(by('mission-raid-howto')).toBeNull();
  });
  it('shows the remaining deed as a hover hint on SidebarMissions rows without extra rows (#5403)', async () => {
    const deeds = text(1, 1).deeds.map((_, i) => deed(i === 0 ? 1 : 0, 1));
    const v = classical(stand({ '1.1': ['active', { city: home, deeds }] }));
    load(v);
    await show(<SidebarMissions view={v} />);
    const row = by('side-mission-1-1')!;
    expect(row.getAttribute('title')).toContain('Still to do:');
  });
});
