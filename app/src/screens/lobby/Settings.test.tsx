// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { buildSetup, newLobby, setBlitz, type Lobby } from '../../lobby';
import { configFromLobby } from '../../staging';
import { Settings } from './Settings';

let root: Root, host: HTMLDivElement;
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => { act(() => root.unmount()); host.remove(); vi.unstubAllGlobals(); });

it('default setups and room configs carry no rule experiments', () => {
  const lobby = newLobby('solo', '42');
  act(() => root.render(<Settings lobby={lobby} onChange={() => {}} />));
  expect(host.querySelector('[data-testid=rule-experiments]')).toBeNull();
  expect(host.textContent).not.toContain('World Ages (experiment)');
  expect(host.textContent).not.toContain('Mission trees');
  expect(buildSetup(lobby).rule_experiments).toBeUndefined();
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

it('offers Limited wars as a beta, off by default and off in Blitz', () => {
  let lobby = newLobby('solo', '42');
  const render = () => act(() => root.render(<Settings lobby={lobby} onChange={(next) => { lobby = next; render(); }} />));
  render();
  const input = host.querySelector<HTMLInputElement>('[data-testid=beta-toggle-limited-wars] input')!;
  expect(input.checked).toBe(false);
  expect(buildSetup(lobby).rule_experiments?.limited_wars).toBeFalsy();
  act(() => { input.click(); });
  expect(buildSetup(lobby).rule_experiments).toMatchObject({ limited_wars: true });
  expect(buildSetup(setBlitz(lobby, true)).rule_experiments?.limited_wars).toBeFalsy();
});

it('offers Provinces & Outposts in Advanced settings', () => {
  let lobby = newLobby('solo', '42');
  const render = () => act(() => root.render(<Settings lobby={lobby} onChange={(next) => { lobby = next; render(); }} />));
  render();
  expect(host.querySelector('[data-testid=beta-tag-provinces]')?.textContent).toBe('Beta');
  const provInput = host.querySelector<HTMLInputElement>('[data-testid=beta-toggle-provinces] input')!;
  expect(provInput.checked).toBe(false);
  expect(buildSetup(lobby).rule_experiments).toBeUndefined();

  expect(lobby.provinces).toBeFalsy();
  expect(buildSetup(lobby).industry).toBe(true);

  // Toggle Provinces independently.
  act(() => { provInput.click(); });
  expect(lobby.provinces).toBe(true);
  expect(buildSetup(lobby).rule_experiments).toMatchObject({ provinces: true });

  // Turning Provinces off keeps Industry.
  act(() => { provInput.click(); });
  expect(buildSetup(lobby).industry).toBe(true);
  expect(buildSetup(lobby).rule_experiments).toBeUndefined();
});

it('gates beta rules to Standard games and clears them when switching to Blitz', () => {
  let lobby: Lobby = { ...newLobby('solo', '42'), provinces: true };
  const render = () => act(() => root.render(<Settings lobby={lobby} onChange={(next) => { lobby = next; render(); }} />));
  render();
  expect(buildSetup(lobby).industry).toBe(true);
  expect(buildSetup(lobby).rule_experiments).toMatchObject({ provinces: true });

  // Switch to Blitz: Provinces turns off.
  lobby = setBlitz(lobby, true);
  render();
  expect(lobby.blitz).toBe(true);
  expect(lobby.provinces).toBeFalsy();
  expect(host.querySelector('[data-testid=beta-toggle-provinces]')?.textContent).toContain('Available in Standard games.');
  const provInput = host.querySelector<HTMLInputElement>('[data-testid=beta-toggle-provinces] input')!;
  expect(provInput.disabled).toBe(true);
  expect(provInput.checked).toBe(false);
  expect(buildSetup({ ...lobby, provinces: true }).industry).toBe(true);
  expect(buildSetup({ ...lobby, provinces: true }).rule_experiments).toBeUndefined();

  // Switching back to Standard re-enables Provinces.
  lobby = setBlitz(lobby, false);
  render();
  expect(host.querySelector<HTMLInputElement>('[data-testid=beta-toggle-provinces] input')!.disabled).toBe(false);
});

it('keeps Campaigns opt-in and available in both Standard and Blitz', () => {
  let lobby = newLobby('solo', '42');
  const render = () => act(() => root.render(<Settings lobby={lobby} onChange={(next) => { lobby = next; render(); }} />));
  render();
  const input = host.querySelector<HTMLInputElement>('[data-testid=beta-toggle-campaigns] input')!;
  expect(input.checked).toBe(false);
  expect(buildSetup(lobby).rule_experiments?.campaigns).toBeFalsy();
  act(() => { input.click(); });
  expect(buildSetup(lobby).rule_experiments?.campaigns).toBe(true);
  lobby = setBlitz(lobby, true);
  render();
  expect(input.disabled).toBe(false);
  expect(buildSetup(lobby).rule_experiments?.campaigns).toBe(true);
  act(() => { input.click(); });
  expect(buildSetup(lobby).rule_experiments?.campaigns).toBeFalsy();
});
