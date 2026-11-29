// @vitest-environment happy-dom
// UI tests for the 10-turn Gold per turn (GPT) controls in DealGold and goldTerm.
import { act, useState } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { DealGold, goldTerm } from './DiplomacyPanel';
import type { PeaceProposal, PlayerView } from '../types';

let container: HTMLDivElement, root: Root;

const mockView = (gold: number, gpt: number): PlayerView => ({
  team: 0,
  me: 0,
  economy: { gold, gold_per_turn: { total: gpt, parts: [] } },
  players: [
    { id: 0, team: 0, alive: true, faction: 'Rome', name: 'Ada' },
    { id: 1, team: 1, alive: true, faction: 'Sparta', name: 'Bo' },
  ],
  diplomacy: { deals: true, proposals: [], relations: [], actions: [], queued: [], superseded: [], peace_cooldowns: [], legacy: false },
}) as unknown as PlayerView;

beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  container = document.body.appendChild(document.createElement('div'));
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
  vi.unstubAllGlobals();
});

it('renders GPT mode buttons, updates GPT via stepper, and enforces solvency cap forecast', () => {
  const captured: number[] = [];
  function Harness({ netGpt }: { netGpt: number }) {
    const [gold, setGold] = useState(0);
    const [gpt, setGpt] = useState(0);
    return (
      <DealGold
        view={mockView(100, netGpt)}
        orders={[]}
        gold={gold}
        onChange={setGold}
        goldPerTurn={gpt}
        onGptChange={(v) => {
          captured.push(v);
          setGpt(v);
        }}
      />
    );
  }

  act(() => root.render(<Harness netGpt={12} />));
  const gptGroup = container.querySelector('[data-testid=deal-gpt]')!;
  expect(gptGroup).toBeTruthy();

  const btn = (label: string) =>
    [...gptGroup.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent === label)!;

  act(() => btn('You pay/turn').click());
  expect(captured.at(-1)).toBe(5);
  expect(container.querySelector('[data-testid=deal-gpt-forecast]')!.textContent).toContain(
    'You pay 5 Gold/turn for 10 turns (50 total). Net income: 12 Gold/turn.',
  );

  // Step up twice (+5 each -> 15 GPT) to exceed net GPT cap of 12.
  const more = gptGroup.querySelector<HTMLButtonElement>('button[aria-label="5 Gold more"]')!;
  act(() => more.click());
  act(() => more.click());
  expect(captured.at(-1)).toBe(15);
  const forecast = container.querySelector('[data-testid=deal-gpt-forecast]')!;
  expect(forecast.getAttribute('role')).toBe('alert');
  expect(forecast.textContent).toContain('Your net income is 12 Gold/turn, so offer at most 12 Gold/turn.');

  // Switching to "You ask/turn" flips sign to -15 without error.
  act(() => btn('You ask/turn').click());
  expect(captured.at(-1)).toBe(-15);
  expect(container.querySelector('[data-testid=deal-gpt-forecast]')!.textContent).toContain(
    'They pay you 15 Gold/turn for 10 turns (150 total).',
  );
});

it('goldTerm formats both lump-sum Gold and 10-turn GPT from the viewer perspective', () => {
  const v = mockView(100, 10);
  const p: PeaceProposal = {
    id: 1,
    kind: 'Peace',
    from: 1,
    to: 0,
    proposer: 1,
    created_turn: 1,
    respond_by: 3,
    relation_version: 0,
    gold: 50,
    gold_per_turn: -8,
  };
  expect(goldTerm(p, v)).toEqual([
    { tone: 'gain', text: 'You get 50 Gold.', icon: 'yield-gold' },
    { tone: 'cost', text: 'You pay 8 Gold/turn for 10 turns.', icon: 'yield-gold' },
  ]);
});
