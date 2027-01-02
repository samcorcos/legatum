// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import { useGame } from '../store';
import { UnitPanel } from './UnitPanel';
import { HALL_CARD_TEXT, hallStands } from './goalText';
import { peaceBorders } from '../diplomacyTerms';
import { canEnter } from '../diplomacy';
import { tileIndex } from '../hex';
import type { PlayerView } from '../types';

let host: HTMLElement, root: Root, view: PlayerView, client: FixtureClient;
const glass = () => view.players.find((p) => p.faction === 'Mongols')!;
const rival = () => view.players.find((p) => p.team !== view.team && p.id !== glass().id)!;
const hallCity = () => view.cities.find((c) => c.owner === view.me)!;

beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.useFakeTimers();
  useGame.setState(useGame.getInitialState(), true);
  client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Mongols', 'Ada', 'Bo'));
  client.endTurn({});
  view = structuredClone(client.view(0));
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => { act(() => root.unmount()); host.remove(); document.querySelectorAll('.vhc-pop').forEach((n) => n.remove()); vi.useRealTimers(); vi.unstubAllGlobals(); });

describe('a Station on closed land', () => {
  it('names the Mongols and distinguishes two Mongol empires', () => {
    const unit = view.units.find((u) => u.owner === view.me && u.military)!;
    const owner = rival();
    const twin = glass();
    Object.assign(owner, { faction: 'Mongols', name: 'East', unmet: false });
    Object.assign(twin, { faction: 'India' });
    view.tiles[tileIndex(unit.pos, view.width, view.height)].owner = owner.id;
    view.diplomacy.met = [owner.team, twin.team];
    useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0, selection: { kind: 'unit', id: unit.id } });
    const message = () => {
      act(() => root.render(<UnitPanel unit={unit} view={{ ...view }} />));
      return host.querySelector('[data-testid="leave-land"]')!.textContent;
    };
    expect(message()).toBe('At Peace, leave the Mongols’ land.');
    Object.assign(twin, { faction: 'Mongols', team: view.team });
    expect(message()).toBe('At Peace, leave the Mongols · East’s land.');
  });

  it('asks the unit to leave without offering idle orders', () => {
    const unit = view.units.find((u) => u.owner === view.me && u.military)!;
    const at = tileIndex(unit.pos, view.width, view.height);
    view.tiles[at].owner = rival().id;
    useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0, selection: { kind: 'unit', id: unit.id } });
    act(() => root.render(<UnitPanel unit={unit} view={view} />));
    view.courier_halls = [{ of: glass().id, holder: rival().id, city: hallCity().id }];
    act(() => root.render(<UnitPanel unit={unit} view={{ ...view }} />));
    expect(host.querySelector('[data-testid="leave-land"]')!.textContent).toContain('leave');
    expect(host.textContent).not.toContain('Skip this turn');
    expect(host.textContent).not.toContain('Auto-explore');
    expect(canEnter(view, unit.kind, rival().id)).toBe(false);
  });
});

describe('the Station’s words', () => {
  it('the build card says what it builds and the one-per-empire rule; a standing Station reads Built', () => {
    expect(HALL_CARD_TEXT).toBe('Links cities by road · one per empire, rebuilt only if destroyed');
    expect(hallStands('The Yam Relay Station already stands in Far Mile')).toBe(true);
    expect(hallStands('The Yam Relay Station stands in Far Mile; retake the city instead')).toBe(false);
    expect(hallStands('The Yam Relay Station is already being built in Far Mile')).toBe(false);
  });

  it('Peace keeps both borders closed', () => {
    const relation = view.diplomacy.relations.find((r) => r.a === view.team || r.b === view.team)!;
    const other = view.players.find((p) => p.team === (relation.a === view.team ? relation.b : relation.a))!;
    expect(peaceBorders(relation, view)).toBe('closed borders');
    view.courier_halls = [{ of: glass().id, holder: other.id, city: hallCity().id }];
    expect(peaceBorders(relation, view)).toBe('closed borders');
    view.courier_halls = [{ of: glass().id, holder: view.me, city: hallCity().id }];
    expect(peaceBorders(relation, view)).toBe('closed borders');
    view.courier_halls = [{ of: glass().id, holder: view.me, city: hallCity().id }, { of: other.id, holder: other.id, city: 99 }];
    expect(peaceBorders(relation, view)).toBe('closed borders');
  });
});
