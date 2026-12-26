// @vitest-environment happy-dom
// World Ages is the only way Ages score (2026-11-22), so the lobby has no rule switch: setups and LAN room configs carry none.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { buildSetup, newLobby } from '../../lobby';
import { configFromLobby } from '../../staging';
import { Settings } from './Settings';

let root: Root, host: HTMLDivElement;
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => { act(() => root.unmount()); host.remove(); vi.unstubAllGlobals(); });

it('the lobby offers no rule experiment, and setups and room configs carry no switch', () => {
  const lobby = newLobby('solo', '42');
  act(() => root.render(<Settings lobby={lobby} onChange={() => {}} />));
  expect(host.querySelector('[data-testid=rule-experiments]')).toBeNull();
  expect(host.textContent).not.toContain('World Ages (experiment)');
  expect('rule_experiments' in buildSetup(lobby)).toBe(false);
  expect('rule_experiments' in configFromLobby(newLobby('host', '42'))).toBe(false);
});

it('offers a multiplayer timer to the host and shows it read-only to guests', () => {
  const onChange = vi.fn();
  const lobby = newLobby('host', '42');
  act(() => root.render(<Settings lobby={lobby} onChange={onChange} />));
  const select = host.querySelector<HTMLSelectElement>('#turn-timer')!;
  expect(select.value).toBe('0');
  act(() => { select.value = '120'; select.dispatchEvent(new Event('change', { bubbles: true })); });
  const changed = onChange.mock.calls[0][0];
  expect(configFromLobby(changed).turn_timer_seconds).toBe(120);
  act(() => root.render(<Settings lobby={changed} />));
  expect(host.querySelector<HTMLSelectElement>('#turn-timer')!.disabled).toBe(true);
  expect(host.querySelector<HTMLSelectElement>('#turn-timer')!.value).toBe('120');
  act(() => root.render(<Settings lobby={newLobby('solo', '42')} onChange={onChange} />));
  expect(host.querySelector('#turn-timer')).toBeNull();
});

it.each(['solo', 'host'] as const)('has no team preset control for %s: teams are set per seat', (mode) => {
  act(() => root.render(<Settings lobby={newLobby(mode, '42')} onChange={vi.fn()} />));
  expect(host.querySelector('[role=radiogroup][aria-label=Preset]')).toBeNull();
  expect(host.textContent).not.toContain('Co-op');
});

it('flags Blitz mode with a clear Beta badge in solo setup', () => {
  act(() => root.render(<Settings lobby={newLobby('solo', '42')} onChange={vi.fn()} />));
  const tag = host.querySelector('[data-testid=seg-tag-blitz]');
  expect(tag?.textContent).toBe('Beta');
  expect(host.querySelector('[data-testid=seg-tag-standard]')).toBeNull();
});
