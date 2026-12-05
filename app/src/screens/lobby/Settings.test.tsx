// @vitest-environment happy-dom
// World Ages is the only way Ages score (2026-11-22), so the lobby has no rule switch: setups and LAN room configs carry none.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { buildSetup, newLobby, setSlot } from '../../lobby';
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

it.each(['solo', 'host'] as const)('applies team presets for %s and identifies custom seating', (mode) => {
  const onChange = vi.fn();
  const lobby = newLobby(mode, '42');
  const group = () => host.querySelector('[role=radiogroup][aria-label=Preset]');
  const choice = (label: string) => Array.from(group()!.querySelectorAll('button')).find((button) => button.textContent === label)!;

  act(() => root.render(<Settings lobby={lobby} onChange={onChange} />));
  expect(choice('Free-for-all').getAttribute('aria-checked')).toBe('true');
  act(() => choice('Free-for-all').click());
  expect(onChange).not.toHaveBeenCalled();
  act(() => choice('Co-op').click());
  const changed = onChange.mock.calls[0][0];
  expect(changed.preset).toBe('coop');
  expect(changed.slots[0].team).toBe(changed.slots[1].team);

  const custom = setSlot(changed, 1, { team: 4 });
  act(() => root.render(<Settings lobby={custom} onChange={onChange} />));
  expect(choice('Custom').getAttribute('aria-checked')).toBe('true');
  expect(choice('Custom').disabled).toBe(true);
  act(() => choice('Teams').click());
  expect(onChange.mock.calls[1][0].preset).toBe('teams');

  act(() => root.render(<Settings lobby={custom} />));
  expect(group()).toBeNull();
});
