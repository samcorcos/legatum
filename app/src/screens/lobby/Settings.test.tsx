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

it('offers Mission trees independently and shows guests the host’s choice', () => {
  let lobby = newLobby('host', '42');
  const render = () => act(() => root.render(<Settings lobby={lobby} onChange={(next) => { lobby = next; render(); }} />));
  render();
  const toggle = host.querySelector<HTMLInputElement>('[data-testid=beta-toggle-missions] input')!;
  expect(toggle.checked).toBe(false);
  act(() => { toggle.click(); });
  expect(toggle.checked).toBe(true);
  expect(buildSetup(lobby).rule_experiments?.missions).toBe(true);
  expect(buildSetup(lobby).industry).toBeFalsy();
  expect(configFromLobby(lobby).missions).toBe(true);
  act(() => root.render(<Settings lobby={lobby} />));
  expect(host.querySelector('[data-testid=beta-tag-missions]')?.textContent).toBe('Beta');
  expect(host.querySelector('[data-testid=beta-toggle-missions]')).toBeNull();
});

it('offers separate Industry, Provinces & Outposts, and Campaign Mobilization Beta toggles in Advanced settings', () => {
  let lobby = newLobby('solo', '42');
  const render = () => act(() => root.render(<Settings lobby={lobby} onChange={(next) => { lobby = next; render(); }} />));
  render();
  expect(host.querySelector('[data-testid=industry-beta]')?.textContent).toBe('Beta');
  expect(host.querySelector('[data-testid=beta-tag-provinces]')?.textContent).toBe('Beta');
  expect(host.querySelector('[data-testid=beta-tag-mobilization]')?.textContent).toBe('Beta');
  const indInput = host.querySelector<HTMLInputElement>('[data-testid=industry-toggle]')!;
  const provInput = host.querySelector<HTMLInputElement>('[data-testid=beta-toggle-provinces] input')!;
  const mobInput = host.querySelector<HTMLInputElement>('[data-testid=beta-toggle-mobilization] input')!;
  expect(indInput.checked).toBe(false);
  expect(provInput.checked).toBe(false);
  expect(mobInput.checked).toBe(false);
  expect('rule_experiments' in buildSetup(lobby)).toBe(false);

  // Toggle Industry independently.
  act(() => { indInput.click(); });
  expect(lobby.industry).toBe(true);
  expect(lobby.provinces).toBeFalsy();
  expect(lobby.mobilization).toBeFalsy();
  expect(buildSetup(lobby).industry).toBe(true);

  // Toggle Provinces independently.
  act(() => { provInput.click(); });
  expect(lobby.industry).toBe(true);
  expect(lobby.provinces).toBe(true);
  expect(lobby.mobilization).toBeFalsy();
  expect(buildSetup(lobby).rule_experiments).toMatchObject({ provinces: true });
  expect(buildSetup(lobby).rule_experiments?.mobilization).toBeFalsy();

  // Toggle Mobilization independently too.
  act(() => { mobInput.click(); });
  expect(lobby.provinces).toBe(true);
  expect(lobby.mobilization).toBe(true);
  expect(buildSetup(lobby).rule_experiments).toMatchObject({ provinces: true, mobilization: true });

  // Turning all three off restores the default setup with no rule_experiments key.
  act(() => { indInput.click(); provInput.click(); mobInput.click(); });
  expect(buildSetup(lobby).industry).toBeFalsy();
  expect('rule_experiments' in buildSetup(lobby)).toBe(false);
});

it('gates beta rules to Standard games and clears them when switching to Blitz', () => {
  let lobby: Lobby = { ...newLobby('solo', '42'), industry: true, provinces: true, mobilization: true, missions: true };
  const render = () => act(() => root.render(<Settings lobby={lobby} onChange={(next) => { lobby = next; render(); }} />));
  render();
  expect(buildSetup(lobby).industry).toBe(true);
  expect(buildSetup(lobby).rule_experiments).toMatchObject({ provinces: true, mobilization: true });

  // Switch to Blitz: all toggles become disabled/unchecked and buildSetup omits all experiments.
  lobby = setBlitz(lobby, true);
  render();
  expect(lobby.blitz).toBe(true);
  expect(lobby.missions).toBeFalsy();
  const missions = host.querySelector<HTMLInputElement>('[data-testid=beta-toggle-missions] input')!;
  expect(missions.disabled).toBe(true);
  expect(missions.checked).toBe(false);
  expect(lobby.industry).toBeFalsy();
  expect(lobby.provinces).toBeFalsy();
  expect(lobby.mobilization).toBeFalsy();
  expect(host.querySelector('[data-testid=beta-toggle-provinces]')?.textContent).toContain('Available in Standard games.');
  const indInput = host.querySelector<HTMLInputElement>('[data-testid=industry-toggle]')!;
  const provInput = host.querySelector<HTMLInputElement>('[data-testid=beta-toggle-provinces] input')!;
  const mobInput = host.querySelector<HTMLInputElement>('[data-testid=beta-toggle-mobilization] input')!;
  expect(indInput.disabled).toBe(true);
  expect(provInput.disabled).toBe(true);
  expect(mobInput.disabled).toBe(true);
  expect(indInput.checked).toBe(false);
  expect(provInput.checked).toBe(false);
  expect(mobInput.checked).toBe(false);
  expect(buildSetup({ ...lobby, industry: true, provinces: true, mobilization: true }).industry).toBeFalsy();
  expect('rule_experiments' in buildSetup({ ...lobby, provinces: true, mobilization: true, missions: true })).toBe(false);

  // Switching back to Standard re-enables all toggles.
  lobby = setBlitz(lobby, false);
  render();
  expect(host.querySelector<HTMLInputElement>('[data-testid=industry-toggle]')!.disabled).toBe(false);
  expect(host.querySelector<HTMLInputElement>('[data-testid=beta-toggle-provinces] input')!.disabled).toBe(false);
  expect(host.querySelector<HTMLInputElement>('[data-testid=beta-toggle-mobilization] input')!.disabled).toBe(false);
});
