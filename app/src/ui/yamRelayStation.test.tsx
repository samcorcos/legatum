// @vitest-environment happy-dom
// Faction goals increment 5 in the UI: the open-road note under a unit, the build card's words, and Peace's border line.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import { useGame } from '../store';
import { UnitPanel } from './UnitPanel';
import { HALL_CARD_TEXT, hallStands } from './goalText';
import { peaceBorders } from './DiplomacyPanel';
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

describe('the open road under a unit', () => {
  it('notes it while standing on a Station holder’s land at Peace, and not on your own or an ordinary rival’s', () => {
    const unit = view.units.find((u) => u.owner === view.me && u.military)!;
    const at = tileIndex(unit.pos, view.width, view.height);
    view.tiles[at].owner = rival().id;
    useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0, selection: { kind: 'unit', id: unit.id } });
    act(() => root.render(<UnitPanel unit={unit} view={view} />));
    expect(host.querySelector('[data-testid="open-road-note"]')).toBeNull();
    expect(host.textContent).toContain('Closed foreign territory');
    view.courier_halls = [{ of: glass().id, holder: rival().id, city: hallCity().id }];
    act(() => root.render(<UnitPanel unit={unit} view={{ ...view }} />));
    expect(host.querySelector('[data-testid="open-road-note"]')!.textContent).toContain('Yam Relay Station lets every empire cross their land at Peace. If the Station changes hands');
    expect(host.textContent).not.toContain('Closed foreign territory');
    expect(canEnter(view, unit.kind, rival().id)).toBe(true);
  });
});

describe('the Station’s words', () => {
  it('the build card says what it scores, what it opens and the one-per-empire rule; a standing Station reads Built', () => {
    expect(HALL_CARD_TEXT).toBe('Every empire crosses all your land at Peace · one per empire, rebuilt only if destroyed');
    expect(hallStands('The Yam Relay Station already stands in Far Mile')).toBe(true);
    expect(hallStands('The Yam Relay Station stands in Far Mile; retake the city instead')).toBe(false);
    expect(hallStands('The Yam Relay Station is already being built in Far Mile')).toBe(false);
  });

  it('Peace says whose borders the Station opens', () => {
    const relation = view.diplomacy.relations.find((r) => r.a === view.team || r.b === view.team)!;
    const other = view.players.find((p) => p.team === (relation.a === view.team ? relation.b : relation.a))!;
    expect(peaceBorders(relation, view)).toBe('closed borders');
    view.courier_halls = [{ of: glass().id, holder: other.id, city: hallCity().id }];
    expect(peaceBorders(relation, view)).toBe('their land is open to you (their Yam Relay Station), yours stays closed');
    view.courier_halls = [{ of: glass().id, holder: view.me, city: hallCity().id }];
    expect(peaceBorders(relation, view)).toBe('your land is open to them (your Yam Relay Station), theirs stays closed');
    view.courier_halls = [{ of: glass().id, holder: view.me, city: hallCity().id }, { of: other.id, holder: other.id, city: 99 }];
    expect(peaceBorders(relation, view)).toBe('borders open both ways (Yam Relay Stations)');
  });
});
