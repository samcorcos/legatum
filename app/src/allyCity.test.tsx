// Limited Wars (#4135): a move into an ally's city says why the unit can't stop there. It never asks about War.
// @vitest-environment happy-dom
import { act, cleanup, render, screen } from '@testing-library/react';
import { createRef } from 'react';
import { afterEach, beforeAll, expect, it } from 'vitest';
import { addWaypointSelected, moveSelected } from './commands';
import { MapCards, useMapPreview } from './map/MapCards';
import { clearTouch, setTapPreview, useMapTouch } from './map/mapTouch';
import { useGame } from './store';
import { FixtureClient } from './test/fixtureEngine';
import { warPromptCoreSave } from './test/warPromptFixture';
import type { Hex, PlayerView } from './types';
import { loadWasmModule } from './wasmClient';

const harmonia = { q: 19, r: 8 }; // fromOffset(23, 8)
const refusal = "Allied units can pass through Harmonia but can't stop there.";

beforeAll(async () => { await loadWasmModule(); });
afterEach(() => { cleanup(); clearTouch(); useGame.setState(useGame.getInitialState(), true); });

function game(kind: 'Spearman' | 'Archer', limited = true) {
  const client = new FixtureClient();
  client.load(warPromptCoreSave(false, true));
  const raw = client.view(0);
  const view = { ...raw, diplomacy: { ...raw.diplomacy, limited: limited ? { target: 3, memory: 20, gold_percent: 0 } : undefined, relations: raw.diplomacy.relations.map((r) => ({ ...r, state: 'Alliance' })) } } as unknown as PlayerView;
  const unit = view.units.find((u) => u.owner === view.me && u.kind === kind)!;
  useGame.setState(useGame.getInitialState(), true);
  useGame.setState({ client, humans: [0], views: [view, client.view(1)], orders: [[], []], seat: 0, selection: { kind: 'unit', id: unit.id } });
  return { view, unit };
}

it.each(['Spearman', 'Archer'] as const)("a %s ordered into an ally's city is told why, and War is never offered", (kind) => {
  game(kind);
  for (const order of [moveSelected, addWaypointSelected]) {
    useGame.setState({ error: null });
    order(harmonia);
    const s = useGame.getState();
    expect([s.error, s.warPrompt, s.orders[0]]).toEqual([refusal, null, []]);
  }
});

it('other games still ask about War', () => {
  game('Spearman', false);
  moveSelected(harmonia);
  expect(useGame.getState().warPrompt).toMatchObject({ target: harmonia });
});

it('the hover hint and the touch card say it too, with no Declare War button', () => {
  const { view, unit } = game('Spearman');
  const orders: [] = [];
  function Cards({ hover }: { hover: { hex: Hex } | null }) {
    const s = useGame();
    const preview = useMapPreview({ view, ownSel: unit, seat: 0, mode: s.mode, orders, orderErrors: undefined, client: s.client, forecastTick: 0, pingMode: false, hover, dragTarget: null, shell: false });
    return <MapCards preview={preview} view={view} orders={orders} ownSel={unit} seat={0} mode={s.mode} hover={hover} anchor={hover && { x: 100, y: 100, w: 800, h: 600 } as never} mouse gesturing={false} tileHoverReady={false}
      inspectorRef={createRef()} lens="default" scoreUnit={null as never} siteAt={() => null as never} inspectedSite={null} canPing={false} clickHex={() => {}} confirmOrder={() => {}} />;
  }
  const ui = render(<Cards hover={{ hex: harmonia }} />);
  expect(screen.getByRole('status', { hidden: true }).textContent).toBe(refusal);
  ui.rerender(<Cards hover={null} />);
  act(() => {
    setTapPreview({ unit: unit.id, seat: 0, turn: view.turn, mode: 'normal', target: harmonia });
    useMapTouch.setState({ touchInfo: { hex: harmonia, placement: 'bottom', context: false } });
  });
  expect(screen.getByTestId('ally-city-refusal').textContent).toBe(refusal);
  expect(screen.queryByText(/Declare War/)).toBeNull();
});
