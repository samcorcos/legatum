// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import { handleGameKey } from '../screens/gameKeyHandler';
import { stepInstruction, targetElement } from './Advisor';
import { VpTrack } from './VpTrack';
import { useGame } from '../store';
import type { PlayerView } from '../types';

let host: HTMLElement;
let root: Root;
let base: PlayerView;

beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  useGame.setState(useGame.getInitialState(), true);
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  base = client.view(0);
  useGame.setState({ client, views: [base], humans: [0], orders: [[]], errors: [[]], seat: 0 });
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
  vi.unstubAllGlobals();
});

it('shows self and met leaders as medallions and folds unmet 0-VP empires into a +N chip', () => {
  const metTeam = base.players.find((p) => p.team !== base.team && p.alive)!.team;
  const view: PlayerView = { ...base, diplomacy: { ...base.diplomacy, met: [metTeam] } };
  act(() => {
    useGame.setState({ views: [view] });
    root.render(<div className="game"><VpTrack showGoal /></div>);
  });

  expect(host.querySelector('[data-testid="leader-ribbon"]')).not.toBeNull();
  expect(host.querySelector('[data-testid="leader-ribbon-mine"]')).not.toBeNull();
  expect(host.querySelector(`[data-testid="leader-ribbon-team-${metTeam}"]`)).not.toBeNull();
  // Rivals table is collapsed by default.
  expect(host.querySelector('[data-testid="leader-ribbon-popover"]')).toBeNull();

  const unmetCount = base.standings.filter((s) => s.team !== base.team && s.team !== metTeam && s.vp === 0).length;
  const unmetChip = host.querySelector('[data-testid="leader-ribbon-unmet"]');
  if (unmetCount > 0) {
    expect(unmetChip?.textContent).toContain(`+${unmetCount}`);
  }
  // Turn-1 Age cards empty-state prose is hidden.
  expect(host.querySelector('[data-testid="era-hud"]')).toBeNull();
  // Slim Faction Goal chip renders collapsed.
  const goalChip = host.querySelector<HTMLDetailsElement>('[data-testid="faction-goal-chip"]');
  expect(goalChip).not.toBeNull();
  expect(goalChip?.open).toBe(false);
});

it('opens Diplomacy when clicking a met rival medallion', () => {
  const metTeam = base.players.find((p) => p.team !== base.team && p.alive)!.team;
  const view: PlayerView = { ...base, diplomacy: { ...base.diplomacy, met: [metTeam] } };
  act(() => {
    useGame.setState({ views: [view] });
    root.render(<div className="game"><VpTrack /></div>);
  });

  act(() => host.querySelector<HTMLButtonElement>(`[data-testid="leader-ribbon-team-${metTeam}"]`)!.click());
  expect(useGame.getState().diplomacyOpen).toBe(true);
  expect(useGame.getState().diplomacyTeam).toBe(metTeam);
});

it('expands the full RivalsTable popover on demand and closes it with Escape', () => {
  act(() => root.render(<div className="game"><VpTrack /></div>));
  expect(host.querySelector('[data-testid="leader-ribbon-popover"]')).toBeNull();

  // Click toggle button to open full Rivals table (Gold, Army, Cities, Science, VP).
  act(() => host.querySelector<HTMLButtonElement>('[data-testid="leader-ribbon-toggle"]')!.click());
  const popover = host.querySelector('[data-testid="leader-ribbon-popover"]');
  expect(popover).not.toBeNull();
  expect(popover?.querySelector('.rivals')).not.toBeNull();

  // Escape closes the popover cleanly.
  act(() => window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' })));
  expect(host.querySelector('[data-testid="leader-ribbon-popover"]')).toBeNull();
});

it('opens the Score ledger modal directly from the ribbon Ledger button', () => {
  act(() => root.render(<div className="game"><VpTrack /></div>));
  act(() => host.querySelector<HTMLButtonElement>('[data-testid="leader-ribbon-ledger"]')!.click());
  expect(useGame.getState().vpExpanded).toBe(true);
});

it('Escape from inside the Rivals drawer consumes the event, keeps the selected city, and restores focus to the opener', () => {
  const city = base.cities.find((c) => c.owner === base.me)!;
  act(() => {
    useGame.setState({ selection: { kind: 'city', id: city.id } });
    root.render(<div className="game"><div data-game-map="" tabIndex={-1} /><VpTrack /></div>);
  });
  window.addEventListener('keydown', handleGameKey);
  try {
    const opener = host.querySelector<HTMLButtonElement>('[data-testid="leader-ribbon-toggle"]')!;
    act(() => opener.click());
    const closeBtn = host.querySelector<HTMLButtonElement>('.lr-popover-close')!;
    act(() => closeBtn.focus());
    expect(document.activeElement).toBe(closeBtn);

    act(() => {
      closeBtn.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
    });
    expect(host.querySelector('[data-testid="leader-ribbon-popover"]')).toBeNull();
    expect(document.activeElement).toBe(opener);
    expect(useGame.getState().selection).toEqual({ kind: 'city', id: city.id });
  } finally {
    window.removeEventListener('keydown', handleGameKey);
  }
});

it('Escape when canvas owns focus closes the Rivals drawer without clearing the selected city', () => {
  const city = base.cities.find((c) => c.owner === base.me)!;
  act(() => {
    useGame.setState({ selection: { kind: 'city', id: city.id } });
    root.render(<div className="game"><div data-game-map="" tabIndex={-1} /><VpTrack /></div>);
  });
  window.addEventListener('keydown', handleGameKey);
  try {
    const opener = host.querySelector<HTMLButtonElement>('[data-testid="leader-ribbon-mine"]')!;
    act(() => opener.click());
    const map = host.querySelector<HTMLElement>('[data-game-map]')!;
    act(() => map.focus());
    expect(document.activeElement).toBe(map);

    act(() => {
      map.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
    });
    expect(host.querySelector('[data-testid="leader-ribbon-popover"]')).toBeNull();
    expect(useGame.getState().selection).toEqual({ kind: 'city', id: city.id });
  } finally {
    window.removeEventListener('keydown', handleGameKey);
  }
});

it('Return from the map while the Rivals drawer is open dismisses the drawer without advancing the turn or readying the seat', () => {
  act(() => {
    useGame.setState({ ready: [false], selection: null });
    root.render(<div className="game"><div data-game-map="" tabIndex={-1} /><VpTrack /></div>);
  });
  window.addEventListener('keydown', handleGameKey);
  try {
    act(() => host.querySelector<HTMLButtonElement>('[data-testid="leader-ribbon-toggle"]')!.click());
    expect(host.querySelector('[data-testid="leader-ribbon-popover"]')).not.toBeNull();
    const map = host.querySelector<HTMLElement>('[data-game-map]')!;
    act(() => map.focus());

    act(() => {
      map.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }));
    });
    expect(host.querySelector('[data-testid="leader-ribbon-popover"]')).toBeNull();
    expect(useGame.getState().ready[0]).toBe(false);
    expect(useGame.getState().views?.[0].turn).toBe(base.turn);
  } finally {
    window.removeEventListener('keydown', handleGameKey);
  }
});

it('Advisor diplomacy anchor targets the Rivals toggle when closed, and rivalRow skips portraits clipped outside .lr-track', () => {
  const metTeam = base.players.find((p) => p.team !== base.team && p.alive)!.team;
  const view: PlayerView = { ...base, diplomacy: { ...base.diplomacy, met: [metTeam] } };
  act(() => {
    useGame.setState({ views: [view] });
    root.render(<div className="game"><VpTrack /></div>);
  });

  // Closed HUD: diplomacy anchor targets the Rivals drawer toggle (not a single rival portrait).
  const toggle = host.querySelector<HTMLButtonElement>('[data-testid="leader-ribbon-toggle"]')!;
  const rivalBtn = host.querySelector<HTMLButtonElement>(`[data-testid="leader-ribbon-team-${metTeam}"]`)!;
  const track = host.querySelector<HTMLElement>('.lr-track')!;
  vi.spyOn(toggle, 'getClientRects').mockReturnValue([{ left: 200, right: 230, top: 10, bottom: 34, width: 30, height: 24 }] as unknown as DOMRectList);
  vi.spyOn(rivalBtn, 'getClientRects').mockReturnValue([{ left: 240, right: 280, top: 10, bottom: 50, width: 40, height: 40 }] as unknown as DOMRectList);
  expect(targetElement({ kind: 'control', name: 'diplomacy' })).toBe(toggle);

  // Clipped portrait in .lr-track (scrolled beyond track right edge) falls back to the actionable toggle and updates instruction copy.
  vi.spyOn(track, 'getBoundingClientRect').mockReturnValue({ left: 0, right: 100, top: 0, bottom: 60, width: 100, height: 60 } as DOMRect);
  vi.spyOn(rivalBtn, 'getBoundingClientRect').mockReturnValue({ left: 150, right: 194, top: 4, bottom: 48, width: 44, height: 44 } as DOMRect);
  const clippedTarget = targetElement({ kind: 'control', name: 'rivalRow', value: String(metTeam) });
  expect(clippedTarget).toBe(toggle);
  expect(stepInstruction(
    { instruction: 'Click Byzantium in the leader ribbon to open Diplomacy.', target: { kind: 'control', name: 'rivalRow', value: String(metTeam) } },
    clippedTarget,
  )).toBe('Open Rivals in the leader ribbon, then click Byzantium to open Diplomacy.');
  expect(stepInstruction(
    { instruction: 'Click Byzantium in the leader ribbon, then Make a deal.', target: { kind: 'control', name: 'rivalRow', value: String(metTeam) } },
    clippedTarget,
  )).toBe('Open Rivals in the leader ribbon, click Byzantium, then Make a deal.');

  // Visible portrait inside .lr-track is selected directly and keeps direct leader-ribbon copy.
  vi.spyOn(rivalBtn, 'getBoundingClientRect').mockReturnValue({ left: 48, right: 92, top: 4, bottom: 48, width: 44, height: 44 } as DOMRect);
  const visibleTarget = targetElement({ kind: 'control', name: 'rivalRow', value: String(metTeam) });
  expect(visibleTarget).toBe(rivalBtn);
  expect(stepInstruction(
    { instruction: 'Click Byzantium in the leader ribbon to open Diplomacy.', target: { kind: 'control', name: 'rivalRow', value: String(metTeam) } },
    visibleTarget,
  )).toBe('Click Byzantium in the leader ribbon to open Diplomacy.');
});

it('Return from the map while Rivals and a hover tooltip are both open still dismisses Rivals and consumes gameplay Return', () => {
  act(() => {
    useGame.setState({ ready: [false], selection: null });
    root.render(<div className="game"><div data-game-map="" tabIndex={-1} /><VpTrack /></div>);
  });
  window.addEventListener('keydown', handleGameKey);
  try {
    act(() => host.querySelector<HTMLButtonElement>('[data-testid="leader-ribbon-toggle"]')!.click());
    expect(host.querySelector('[data-testid="leader-ribbon-popover"]')).not.toBeNull();

    // Open a real Tip tooltip by hovering the "+N unmet" chip's tip trigger.
    const unmet = host.querySelector<HTMLButtonElement>('[data-testid="leader-ribbon-unmet"]')!;
    const trigger = unmet.closest<HTMLElement>('.tip-trigger')!;
    act(() => {
      trigger.dispatchEvent(new MouseEvent('mouseover', { bubbles: true }));
    });
    expect(document.querySelector('.tip-bubble')).not.toBeNull();

    const map = host.querySelector<HTMLElement>('[data-game-map]')!;
    act(() => map.focus());
    const ev = new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true });
    act(() => { map.dispatchEvent(ev); });

    expect(ev.defaultPrevented).toBe(true);
    expect(host.querySelector('[data-testid="leader-ribbon-popover"]')).toBeNull();
    expect(useGame.getState().selection).toBeNull();
    expect(useGame.getState().ready[0]).toBe(false);
  } finally {
    window.removeEventListener('keydown', handleGameKey);
  }
});

it('Return on a focused native button outside Rivals (e.g. Ready anyway) is not consumed and preserves native activation', () => {
  const onReadyAnyway = vi.fn();
  act(() => {
    root.render(
      <div className="game">
        <div data-game-map="" tabIndex={-1} />
        <VpTrack />
        <button type="button" className="ready-anyway" onClick={onReadyAnyway}>Ready anyway</button>
      </div>,
    );
  });
  window.addEventListener('keydown', handleGameKey);
  try {
    act(() => host.querySelector<HTMLButtonElement>('[data-testid="leader-ribbon-toggle"]')!.click());
    expect(host.querySelector('[data-testid="leader-ribbon-popover"]')).not.toBeNull();

    const readyBtn = host.querySelector<HTMLButtonElement>('.ready-anyway')!;
    act(() => readyBtn.focus());
    expect(document.activeElement).toBe(readyBtn);

    const ev = new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true });
    act(() => { readyBtn.dispatchEvent(ev); });

    // Rivals must not intercept or swallow Return on a focused native button outside the drawer.
    expect(ev.defaultPrevented).toBe(false);
    expect(host.querySelector('[data-testid="leader-ribbon-popover"]')).not.toBeNull();
    act(() => readyBtn.click());
    expect(onReadyAnyway).toHaveBeenCalledTimes(1);
  } finally {
    window.removeEventListener('keydown', handleGameKey);
  }
});
