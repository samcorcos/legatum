// @vitest-environment happy-dom
// A refusal links the material it is short of to its top-bar chip: "10 Iron" keeps its number and painted icon inside the link.
import { renderToStaticMarkup } from 'react-dom/server';
import { fireEvent, render as mount, waitFor } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { stockRow } from '../test/stockFixture';
import type { PlayerView } from '../types';
import { SupplyChips } from './SupplyChips';
import { ResourceReason } from './ResourceReason';

const render = (text: string) => {
  const host = document.createElement('div');
  host.innerHTML = renderToStaticMarkup(<ResourceReason text={text} resource="Iron" inButton />);
  return host;
};

it('links the whole amount, icon and all, and leaves the rest as text', () => {
  const host = render('Needs 10 Iron: you have 4. +2 a turn, ready in 3 turns.');
  const link = host.querySelector('.resource-reason-link')!;
  expect(link.textContent).toBe('10 Iron');
  expect(link.querySelector('.amt-iron .amt-icon')).not.toBeNull();
  expect(host.textContent).toBe('Needs 10 Iron: you have 4. +2 a turn, ready in 3 turns.');
});

it('links nothing in a refusal about something else', () => {
  expect(render('Research Gunpowder first.').querySelector('.resource-reason-link')).toBeNull();
});

it('where the materials are one list, opens it at the material and puts the keyboard there', async () => {
  vi.stubGlobal('matchMedia', (q: string) => ({ matches: q.includes('coarse'), addEventListener: () => {}, removeEventListener: () => {} }));
  const rects = vi.spyOn(HTMLElement.prototype, 'getClientRects').mockReturnValue([new DOMRect(0, 0, 44, 44)] as unknown as DOMRectList);
  const stock = (['Iron', 'Niter', 'Coal', 'Oil', 'Silicon', 'Steel'] as const).map((k) => stockRow(k, 4));
  const view = { turn: 1, me: 0, players: [{ id: 0, alive: true }], research: { era: 7, known: [] }, cities: [{ id: 1, owner: 0, name: 'Astra', pos: { q: 0, r: 0 } }], units: [], stockpiles: stock } as unknown as PlayerView;
  const { container, unmount } = mount(<><SupplyChips view={view} /><ResourceReason text="Needs 10 Coal: you have 4." resource="Coal" /></>);
  try {
    fireEvent.click(container.querySelector('.resource-reason-link')!);
    await waitFor(() => expect(document.querySelector('.materials-list details[open]')?.getAttribute('data-material')).toBe('Coal'));
    expect(document.querySelectorAll('.materials-list details[open]')).toHaveLength(1);
    expect(document.activeElement).toBe(document.querySelector('.materials-list [data-material="Coal"] summary'));
  } finally { unmount(); rects.mockRestore(); vi.unstubAllGlobals(); }
});
