// @vitest-environment happy-dom
import { act, cleanup, fireEvent, render } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { handleOverlayKey } from '../gameplayKeys';
import { handleAircraftKey, handleGameKey } from './gameKeyHandler';
import { CityPanel } from '../ui/CityPanel';
import { GameMenu } from '../ui/GameMenu';
import { TileAim } from '../mobile/trays/TileAim';
import { MenuSheet } from '../mobile/sheets/MenuSheet';
import { Tip } from '../ui/Tip';
import { FixtureClient } from '../test/fixtureEngine';
import { neighbors, tileIndex } from '../hex';
import { useGame } from '../store';
import type { CityView, PlayerView } from '../types';

async function setupCityWithWheat(): Promise<{ client: FixtureClient; view: PlayerView; city: CityView; wheat: { q: number; r: number } }> {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Switzerland', 'India', 'Ada', 'Bo'));
  client.endTurn({});
  const state = client.debugState();
  const city = state.cities.find((c) => c.owner === 0)!;
  const ring = neighbors(city.pos);
  for (const h of ring) state.terrain[tileIndex(h, state.width, state.height)] = 'Grassland';
  const wheat = ring[0];
  state.resource = state.terrain.map(() => null);
  state.resource[tileIndex(wheat, state.width, state.height)] = 'Wheat';
  const view = client.view(0);
  const cityView = view.cities.find((c) => c.id === city.id)!;
  useGame.setState({
    client,
    screen: 'game',
    views: [view],
    humans: [0],
    orders: [[]],
    errors: [[]],
    ready: [false],
    seat: 0,
    selection: { kind: 'city', id: city.id },
  });
  return { client, view, city: cityView, wheat };
}

beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener() {}, removeEventListener() {} }));
  useGame.setState(useGame.getInitialState(), true);
  window.addEventListener('keydown', handleOverlayKey, true);
  window.addEventListener('keydown', handleAircraftKey, true);
  window.addEventListener('keydown', handleGameKey);
});

afterEach(() => {
  window.removeEventListener('keydown', handleOverlayKey, true);
  window.removeEventListener('keydown', handleAircraftKey, true);
  window.removeEventListener('keydown', handleGameKey);
  cleanup();
  useGame.setState(useGame.getInitialState(), true);
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe('Mounted placement, menu, modal, tip Escape priority & passive hover with Ping', () => {
  it('Escape closes an open GameMenu first while keeping CityPanel placement active, then cancels placement on the next Escape', async () => {
    const { view, city } = await setupCityWithWheat();
    const place = { city: city.id, building: null, intent: 'tile' as const, pick: null };
    useGame.setState({ place });

    const { container } = render(
      <div>
        <div data-game-map="" tabIndex={-1} />
        <GameMenu />
        <CityPanel city={city} view={view} />
      </div>,
    );

    // Open the menu while placement is active.
    const menuBtn = container.querySelector<HTMLButtonElement>('button[aria-label="Menu"]')!;
    act(() => { menuBtn.click(); });
    expect(container.querySelector('#game-menu')).not.toBeNull();

    // First Escape closes the menu; placement stays active underneath.
    const target = (document.activeElement as HTMLElement | null) ?? menuBtn;
    act(() => {
      target.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
    });
    expect(container.querySelector('#game-menu')).toBeNull();
    expect(useGame.getState().place).toEqual(place);

    // Second Escape cancels placement cleanly while keeping the city selected.
    const afterMenuTarget = (document.activeElement as HTMLElement | null) ?? document.body;
    act(() => {
      afterMenuTarget.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
    });
    expect(useGame.getState().place).toBeNull();
    expect(useGame.getState().selection).toEqual({ kind: 'city', id: city.id });
  });

  it('Escape defers to an open decision dialog and pinned Tip underneath CityPanel placement', async () => {
    const { view, city } = await setupCityWithWheat();
    const place = { city: city.id, building: null, intent: 'tile' as const, pick: null };
    useGame.setState({ place });

    const dialogEsc = vi.fn();
    const { container, rerender } = render(
      <div>
        <div data-game-map="" tabIndex={-1} />
        <dialog open onKeyDown={(e) => { if (e.key === 'Escape') { e.preventDefault(); dialogEsc(); } }}>
          <button type="button" data-testid="modal-btn">Confirm</button>
        </dialog>
        <CityPanel city={city} view={view} />
      </div>,
    );

    const modalBtn = container.querySelector<HTMLButtonElement>('[data-testid="modal-btn"]')!;
    modalBtn.focus();
    act(() => {
      modalBtn.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
    });
    expect(dialogEsc).toHaveBeenCalledOnce();
    expect(useGame.getState().place).toEqual(place);

    // Now test a pinned Tip above CityPanel placement without a dialog.
    rerender(
      <div>
        <div data-game-map="" tabIndex={-1} />
        <Tip content={<div className="bd">Breakdown</div>}>
          <span data-testid="tip-trigger">Info</span>
        </Tip>
        <CityPanel city={city} view={view} />
      </div>,
    );
    const tipTrigger = container.querySelector<HTMLElement>('.tip-trigger')!;
    act(() => { tipTrigger.click(); });
    expect(document.querySelector('.tip-bubble.tip-pinned')).not.toBeNull();

    // First Escape closes the pinned Tip; placement stays active.
    act(() => {
      tipTrigger.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
    });
    expect(document.querySelector('.tip-bubble.tip-pinned')).toBeNull();
    expect(useGame.getState().place).toEqual(place);

    // Next Escape cancels placement.
    act(() => {
      document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
    });
    expect(useGame.getState().place).toBeNull();
  });

  it('Escape closes mobile MenuSheet without cancelling TileAim placement, then cancels TileAim once MenuSheet is closed', async () => {
    const { view, city } = await setupCityWithWheat();
    const place = { city: city.id, building: null, intent: 'tile' as const, pick: null, preview: null };
    useGame.setState({ place });

    const onClose = vi.fn();
    function PhoneHarness({ menuOpen }: { menuOpen: boolean }) {
      const activePlace = useGame((s) => s.place);
      return (
        <div>
          <div data-game-map="" tabIndex={-1} />
          {activePlace && <TileAim city={city} view={view} />}
          {menuOpen && (
            <MenuSheet
              onClose={onClose}
              onDialog={vi.fn()}
              onLoadFile={vi.fn()}
            />
          )}
        </div>
      );
    }

    const { rerender } = render(<PhoneHarness menuOpen />);

    act(() => {
      document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
    });
    expect(onClose).toHaveBeenCalledOnce();
    expect(useGame.getState().place).toEqual(place);

    rerender(<PhoneHarness menuOpen={false} />);
    act(() => {
      document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
    });
    expect(useGame.getState().place).toBeNull();
  });

  it('hovering, focusing, and leaving a CityPanel improvement row does not cancel armed Ping before a ping click', async () => {
    const { view, city, wheat } = await setupCityWithWheat();
    useGame.setState({ canPing: () => true });
    useGame.getState().setPingMode(true);
    expect(useGame.getState().pingMode).toBe(true);

    const { container } = render(<CityPanel city={city} view={view} />);
    const row = container.querySelector<HTMLElement>('[data-testid="improvements-group"] .production-choice')!;
    expect(row).not.toBeNull();

    // Hover, move, focus, blur, and leave across the improvement row.
    act(() => {
      fireEvent.pointerEnter(row);
      fireEvent.pointerMove(row);
      fireEvent.focus(row);
    });
    expect(useGame.getState().pingMode).toBe(true);
    expect(useGame.getState().improve.hover).toBeNull();

    act(() => {
      fireEvent.blur(row);
      fireEvent.pointerLeave(row);
    });
    expect(useGame.getState().pingMode).toBe(true);
    expect(useGame.getState().improve.hover).toBeNull();

    // Map click in ping mode sends the ping cleanly and then disarms Ping.
    expect(useGame.getState().sendPing(wheat)).toBe(true);
    expect(useGame.getState().pingMode).toBe(false);
    expect(useGame.getState().pings).toHaveLength(1);
    expect(useGame.getState().pings[0].hex).toEqual(wheat);
  });
});
