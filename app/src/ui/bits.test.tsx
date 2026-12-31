// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { CityYields } from '../types';
import { YieldSourceTable } from './bits';

let host: HTMLElement, root: Root;
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => { act(() => root.unmount()); host.remove(); vi.unstubAllGlobals(); });

it('a city\'s Food table ends in the figure the panel shows, after its people eat', () => {
  const yields: CityYields = {
    total: { food: 8, production: 8, gold: 5, science: 4 },
    sources: [{ label: 'Citizens', yields: { food: 8, production: 8, gold: 5, science: 4 } }],
    worked: [], focus: 'Balanced', focus_reason: 'default',
  };
  act(() => root.render(<YieldSourceTable yields={yields} k="food" population={5} />));
  const rows = [...host.querySelectorAll('.bd-row')].map((r) => r.textContent);
  expect(rows).toEqual(['Citizens+8', 'Eaten by 5 population−10', 'Left over−2']);
  act(() => root.render(<YieldSourceTable yields={yields} k="gold" population={5} />));
  expect(host.querySelector('.bd-total')!.textContent).toBe('Total per turn5');
});
