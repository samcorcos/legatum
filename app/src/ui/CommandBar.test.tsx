// @vitest-environment happy-dom
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

vi.hoisted(() => {
  vi.stubEnv('VITE_LEGATUM_MAP_PREVIEW', '1');
  Object.defineProperty(navigator, 'gpu', { value: {}, configurable: true });
});
vi.mock('../commands', async (original) => ({ ...(await original<typeof import('../commands')>()), readySelected: vi.fn() }));
import { readySelected } from '../commands';
import { useSound } from '../feel';
import { useMapDisplay } from '../platform/mapDisplay';
import { useGame } from '../store';
import { citiesFixture } from '../test/citiesFixture';
import { viewFromFixture } from '../test/fixtureEngine';
import { NO_CHAT, useChat } from './ask/askState';
import { CommandBar, useCommandBar } from './CommandBar';
import { openPanel, useEmpirePanel } from '../map/empirePanelShown';
import { RazeConfirm } from './RazeConfirm';
import { ImproveRow } from './UnitImprovements';

const close = vi.fn(), menu = vi.fn();
beforeEach(() => {
  useChat.setState(NO_CHAT, true);
  close.mockClear();
  menu.mockClear();
  useMapDisplay.setState({ enabled: false });
  useSound.getState().update({ muted: false });
  useGame.setState({ ...useGame.getInitialState(), screen: 'game', views: [viewFromFixture(citiesFixture(), 0)], seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false] });
  render(<CommandBar close={close} places={{ menu, sidebar: vi.fn() }} />);
});
afterEach(cleanup);
const search = async (text: string) => {
  const input = screen.getByRole('combobox');
  await userEvent.clear(input);
  await userEvent.type(input, text);
};
const first = () => screen.getAllByRole('option')[0];

it('switches between the 2D and 3D map and closes', async () => {
  await search('3d');
  expect(first().textContent).toContain('Switch to the 3D map');
  await userEvent.keyboard('{Enter}');
  expect(useMapDisplay.getState().enabled).toBe(true);
  expect(close).toHaveBeenCalledOnce();
  await search('3d');
  expect(first().textContent).toContain('Switch to the 2D map');
});

it('offers graphics quality only on the 3D map and changes the same setting as the dialog', async () => {
  await search('graphics quality');
  expect(screen.queryByText('Set graphics quality to low')).toBeNull();
  act(() => useMapDisplay.setState({ enabled: true, quality: 'high' }));
  expect(first().textContent).toContain('Set graphics quality to low');
  await userEvent.keyboard('{Enter}');
  expect(useMapDisplay.getState().quality).toBe('low');
});

it('offers 3D unit squads (Beta) only on the 3D map and toggles it in place', async () => {
  await search('unit squads');
  expect(screen.queryByText('Turn on 3D unit squads (Beta)')).toBeNull();
  act(() => useMapDisplay.setState({ enabled: true, unitSquads: false }));
  expect(first().textContent).toContain('Turn on 3D unit squads (Beta)');
  await userEvent.keyboard('{Enter}');
  expect(useMapDisplay.getState().unitSquads).toBe(true);
  expect(first().textContent).toContain('Turn off 3D unit squads (Beta)');
});

it('changes an on/off setting in place, leaving the bar and the screen behind it open', async () => {
  act(() => openPanel('Cities'));
  await search('sound');
  expect(first().textContent).toContain('Turn off sound');
  await userEvent.keyboard('{Enter}');
  expect(useSound.getState().muted).toBe(true);
  expect(first().textContent).toContain('Turn on sound');
  expect(close).not.toHaveBeenCalled();
  expect(useEmpirePanel.getState()).toMatchObject({ beside: true, section: 'Cities' });
});

it('lists Settings first, then its switches', async () => {
  await search('settings');
  expect(first().textContent).toContain('Settings');
  expect(screen.queryByText('Turn on only important tips for this game')).not.toBeNull();
  // Turning the advisor off is only in Settings itself.
  expect(screen.queryByText('Advisor settings')).not.toBeNull();
  expect(screen.queryByText('Turn off the advisor for this game')).toBeNull();
  await userEvent.keyboard('{Enter}');
  expect(menu).toHaveBeenCalledWith('settings');
});

it('keeps a changed setting under the highlight, so Enter again changes it back', async () => {
  const selected = () => screen.getByRole('option', { selected: true }).textContent;
  for (const query of ['turn off', 'turn on']) {
    await search(query);
    const before = selected();
    await userEvent.keyboard('{Enter}');
    expect(selected()).not.toBe(before);
    await userEvent.keyboard('{Enter}');
    expect(selected()).toBe(before);
  }
});

it('selects a clicked setting', async () => {
  await search('settings');
  await userEvent.click(screen.getByText('Turn off sound'));
  expect(screen.getByRole('option', { selected: true }).textContent).toContain('Turn on sound');
});

it('does what the menu does, and never by an Enter in a bar just opened', async () => {
  const run = vi.fn();
  cleanup();
  render(<CommandBar close={close} places={{ menu, sidebar: vi.fn(), actions: [{ id: 'pause', label: 'Pause the game', aliases: 'pause break', run }] }} />);
  expect(first().textContent).toContain('Ask');
  await search('pause');
  expect(first().textContent).toContain('Pause the game');
  await userEvent.keyboard('{Enter}');
  expect(run).toHaveBeenCalledOnce();
  expect(close).toHaveBeenCalledOnce();
});

it('says why an action can’t be done, and stays open', async () => {
  for (const [query, says] of [['pause', 'waits until you end'], ['fortify', 'Select a unit first'], ['raze', 'Select a city first']] as const) {
    await search(query);
    expect(document.querySelector('.command-text')?.textContent).toContain(says);
    await userEvent.keyboard('{Enter}');
  }
  expect(close).not.toHaveBeenCalled();
});

it('presses the selected card’s own buttons, and gives a blocked one’s reason', async () => {
  cleanup();
  const pressed = vi.fn(), card = document.createElement('div');
  card.className = 'unit-panel';
  card.innerHTML = '<button>Fortify<kbd>F</kbd></button><button class="ask-link">Where is Troy?</button><button disabled aria-describedby="why price">Found city</button><p id="why">Too close to Bern</p>';
  card.querySelector('button')!.addEventListener('click', pressed);
  document.body.append(card);
  render(<CommandBar close={close} places={{ menu, sidebar: vi.fn() }} />);
  await search('where is troy');
  expect(screen.queryAllByRole('option').map((o) => o.querySelector('strong')?.textContent)).not.toContain('Where is Troy?');
  await search('settle a city');
  expect(document.querySelector('.command-text')?.textContent).toContain('Too close to Bern');
  await userEvent.keyboard('{Enter}');
  expect(close).not.toHaveBeenCalled();
  await search('fortify');
  await userEvent.keyboard('{Enter}');
  expect(pressed).toHaveBeenCalledOnce();
  card.remove();
});

it('never presses a button that moved on, a confirmation, or one that would undo what is on', async () => {
  cleanup();
  const pressed = vi.fn(), card = document.createElement('div');
  card.className = 'city-panel';
  card.innerHTML = '<button>Fortify</button><button aria-pressed="true">Automate Bern</button><div role="note"><button>Raze Bern</button></div>';
  card.addEventListener('click', pressed);
  document.body.append(card);
  render(<CommandBar close={close} places={{ menu, sidebar: vi.fn() }} />);
  await search('automate');
  expect(document.querySelector('.command-text')?.textContent).toContain('Already chosen');
  await userEvent.keyboard('{Enter}');
  // A question is not an order: Enter waits until one is picked.
  await search('how do I fortify?');
  await userEvent.keyboard('{Enter}');
  expect(close).not.toHaveBeenCalled();
  await search('fortify');
  card.querySelector('button')!.textContent = 'Disband';
  await userEvent.keyboard('{Enter}');
  expect(pressed).not.toHaveBeenCalled();
  await search('raze bern');
  expect(first().textContent).toContain('Raze Bern');
  card.querySelector('div')!.setAttribute('role', 'alertdialog');
  await userEvent.keyboard('{Enter}');
  expect(pressed).not.toHaveBeenCalled();
  act(() => useGame.setState({ selection: null, orders: [[]] }));
  await search('raze bern');
  expect(screen.queryByRole('option', { name: /Raze Bern/ })).toBeNull();
  card.remove();
});

it('takes a deliberate pick to leave by a question, or to cancel by asking to buy', async () => {
  cleanup();
  const leave = vi.fn(), cancel = vi.fn(), card = document.createElement('div');
  card.className = 'city-panel';
  card.innerHTML = '<button aria-label="Cancel buying Spearman">Cancel</button><button aria-label="Cancel buying Spearman">120</button>';
  card.addEventListener('click', cancel);
  document.body.append(card);
  render(<CommandBar close={close} places={{ menu, sidebar: vi.fn(), actions: [{ id: 'exit', label: 'Leave the game (free this seat)', aliases: 'exit quit leave', run: leave }] }} />);
  await search('how do I quit?');
  await userEvent.keyboard('{Enter}');
  expect(leave).not.toHaveBeenCalled();
  await userEvent.keyboard('{ArrowDown}{Enter}');
  expect(leave).toHaveBeenCalledOnce();
  await search('buy spearman');
  expect(first().textContent).toContain('Cancel buying Spearman');
  await userEvent.keyboard('{Enter}');
  expect(cancel).not.toHaveBeenCalled();
  await search('cancel buying spearman');
  expect(screen.getAllByRole('option', { name: /Cancel buying/ })).toHaveLength(1);
  await userEvent.keyboard('{Enter}');
  expect(cancel).toHaveBeenCalledOnce();
  card.remove();
});

it('acts at once only on an action’s own name, for each state it can be in', async () => {
  cleanup();
  const pressed: string[] = [], card = document.createElement('div');
  card.className = 'city-panel';
  card.innerHTML = '<button aria-label="Undo stop razing">Stop ordered · Undo</button><button class="queue-remove">Stop building Forge</button><button class="queue-move">Move Archer up</button><button class="queue-move" disabled>Move Archer down</button>'
    + '<button class="queue-remove">Remove Archer from queue</button><button class="queue-remove">Remove Archer from queue</button><button>Build Archer</button><button>Build Forge</button>';
  card.addEventListener('click', (e) => pressed.push((e.target as HTMLElement).getAttribute('aria-label') ?? (e.target as HTMLElement).textContent!));
  document.body.append(card);
  render(<CommandBar close={close} places={{ menu, sidebar: vi.fn() }} />);
  for (const query of ['stop', 'stop building forge', 'move', 'move archer', 'raze', 'attack', 'walk', 'go', 'charge', 'build', 'remove archer from queue']) {
    await search(query);
    await userEvent.keyboard('{Enter}');
    expect(pressed, query).toEqual([]);
  }
  await search('remove archer from queue');
  expect(screen.getAllByRole('option', { name: /Remove Archer/ }).map((o) => o.textContent)).toEqual([expect.stringContaining('1 of 2'), expect.stringContaining('2 of 2')]);
  await search('move archer up');
  await userEvent.keyboard('{ArrowDown}{Enter}');
  await search('build arc');
  await userEvent.keyboard('{Enter}');
  await search('undo stop razing');
  await userEvent.keyboard('{Enter}');
  expect(pressed).toHaveLength(2);
  await userEvent.keyboard('{ArrowDown}{Enter}');
  expect(pressed).toEqual(['Move Archer up', 'Build Archer', 'Undo stop razing']);
  card.remove();
});

it('puts help and lookups before a card’s other choices, which wait for a pick', async () => {
  cleanup();
  const pressed: string[] = [], card = document.createElement('div');
  card.innerHTML = `<div class="unit-panel"><button class="air-target"><b>Archer</b><span>2 tiles north</span></button>
    <ul class="air-rebase-targets"><button class="air-target"><b>Basel</b></button></ul><button class="promote-choice"><span>Drill</span><small>+3 strength</small></button></div>
    <div class="city-panel"><button>Resume Uluru</button><button>Stop razing</button>
    <button class="cp-mission"><span>Buy back the oil: 1 VP while you hold this city</span><span aria-hidden="true">›</span></button>
    <div role="radiogroup" aria-label="Standing programme"><button role="radio" aria-checked="false">Fortify</button><button role="radio" aria-checked="true">Develop</button></div></div>`;
  card.addEventListener('click', (e) => pressed.push(((e.target as HTMLElement).closest('button')!.textContent!)));
  document.body.append(card);
  render(<CommandBar close={close} places={{ menu, sidebar: vi.fn(), actions: [{ id: 'feedback', label: 'Turn on live game feedback', aliases: 'voice', run: () => pressed.push('feedback') }] }} />);
  const label = () => first().querySelector('strong')?.textContent;
  for (const [query, top] of [['archer', 'Archer'], ['resume', 'Pause the game'], ['stop', 'Pause the game'], ['pause', 'Pause the game'], ['fortify', 'Fortify'],
    ['strike archer', 'Strike Archer'], ['rebase to basel', 'Rebase to Basel'], ['promote', 'Promote to Drill'], ['turn o', null], ['turn on', null], ['standing programme: develop', null], ['buy back', null], ['buy back the oil: 1 vp while you hold this city', null]] as const) {
    await search(query);
    if (top) expect(label(), query).toBe(top);
    // Looking up an Archer opens Research; nothing on a card may be pressed.
    if (query !== 'archer') await userEvent.keyboard('{Enter}');
    expect(pressed, query).toEqual([]);
  }
  await search('strike archer');
  await userEvent.keyboard('{ArrowDown}');
  expect(document.querySelector('.command-text')?.textContent).toContain('2 tiles north');
  await userEvent.keyboard('{Enter}');
  expect(pressed).toEqual(['Archer2 tiles north']);
  card.remove();
});

it('names an improvement by its order, with what it does and costs, or why not', async () => {
  const equip = vi.fn();
  for (const blocked of [false, true]) {
    cleanup();
    render(<><div className="unit-panel"><ImproveRow label="Siege" effect="Full damage to Walls up to level I" icon="ui-siege" cost={60} primary={false} active={false}
      blocked={blocked} reasonId="why" onClick={equip} tip="" />{blocked && <p id="why">Siege needs 60 Gold</p>}</div>
      <CommandBar close={close} places={{ menu, sidebar: vi.fn() }} /></>);
    await search('equip siege');
    expect(screen.getAllByRole('option', { name: /^Equip Siege/ })).toHaveLength(1);
    expect(document.querySelector('.command-text')?.textContent).toContain(blocked ? 'Siege needs 60 Gold' : 'up to level I · Costs 60 Gold');
    await userEvent.keyboard('{Enter}');
    expect(equip).toHaveBeenCalledOnce();
  }
  await search('siege');
  expect(first().querySelector('strong')?.textContent).toBe('Siege');
  cleanup();
  const remove = vi.fn();
  render(<><div className="unit-panel"><ImproveRow label="Remove Siege" effect="Half damage to Walls again" icon="ui-siege" cost={0} primary={false} active={false} blocked={false} onClick={remove} tip="" /></div>
    <CommandBar close={close} places={{ menu, sidebar: vi.fn() }} /></>);
  await search('remove siege');
  expect(document.querySelector('.command-text')?.textContent).toContain('Half damage to Walls again');
  await userEvent.keyboard('{Enter}');
  expect(remove).toHaveBeenCalledOnce();
});

it('keeps planning and pings when told to by name', async () => {
  cleanup();
  const setReady = vi.fn(), setPingMode = vi.fn();
  useGame.setState({ ready: [true], canPing: () => true, setPingMode });
  vi.mocked(readySelected).mockImplementation(setReady);
  render(<CommandBar close={close} places={{ menu, sidebar: vi.fn() }} />);
  await search('ready');
  await userEvent.keyboard('{Enter}');
  expect(setReady).not.toHaveBeenCalled();
  await search('keep planning');
  await userEvent.keyboard('{Enter}');
  expect(setReady).toHaveBeenCalledOnce();
  await search('ping');
  await userEvent.keyboard('{Enter}');
  expect(setPingMode).toHaveBeenCalledWith(true);
});

it('says you are Ready rather than taking it back, when asked to end the turn', async () => {
  cleanup();
  useGame.setState({ ready: [true] });
  render(<CommandBar close={close} places={{ menu, sidebar: vi.fn() }} />);
  await search('end turn');
  expect(document.querySelector('.command-text')?.textContent).toContain('You are Ready');
  await userEvent.keyboard('{Enter}');
  expect(close).not.toHaveBeenCalled();
  expect(useGame.getState().ready).toEqual([true]);
});

it('lets only the raze prompt itself confirm', async () => {
  cleanup();
  const Panel = () => {
    const [asked, ask] = useState(false);
    const s = useGame(), view = s.views![0]!;
    return <div className="city-panel">{asked ? <RazeConfirm view={view} city={view.cities[0]!} orders={[]} reward="Gold" onCancel={vi.fn()} onConfirm={raze} />
      : <button onClick={() => ask(true)}>Raze city</button>}</div>;
  };
  const raze = vi.fn();
  render(<><Panel /><CommandBar close={close} places={{ menu, sidebar: vi.fn() }} /></>);
  await search('raze');
  await userEvent.keyboard('{Enter}');
  expect(screen.getByTestId('raze-confirm')).toBeTruthy();
  await userEvent.click(screen.getByRole('combobox'));
  await search('raze');
  await userEvent.keyboard('{Enter}');
  expect(raze).not.toHaveBeenCalled();
  await userEvent.click(screen.getByTestId('raze-confirm-go'));
  expect(raze).toHaveBeenCalledOnce();
});

it('closes when the turn or Ready changes under it, so its Enter never answers the next turn', () => {
  cleanup();
  const Host = () => { const bar = useCommandBar(vi.fn()); return bar.visible ? <CommandBar close={bar.close} places={{ menu, sidebar: vi.fn() }} /> : null; };
  render(<Host />);
  const view = useGame.getState().views![0]!;
  for (const next of [{ ready: [true] }, { views: [{ ...view, turn: view.turn + 1 }], ready: [false] }]) {
    fireEvent.keyDown(window, { key: 'k', ctrlKey: true });
    expect(screen.queryByRole('combobox')).not.toBeNull();
    act(() => useGame.setState(next));
    expect(screen.queryByRole('combobox')).toBeNull();
  }
});

it('finds what to use by the words for what a player wants to do', async () => {
  cleanup();
  const game = citiesFixture();
  game.setup.deals = true;
  useGame.setState({ views: [viewFromFixture(game, 0)] });
  render(<CommandBar close={close} places={{ menu, sidebar: vi.fn() }} />);
  for (const [query, label] of [['mute', 'Turn off sound'], ['declare war', 'Diplomacy'], ['give gold', 'Diplomacy'], ['change production', 'Cities'],
    ['next unit', 'Next decision'], ['explore', 'Auto-explore'], ['buy tile', 'Buy a tile'], ['buy', 'Buy materials'], ['buy resources', 'Buy materials'], ['world market', 'Trade'], ['quick deals', 'Diplomacy'], ['stats', 'Rivals'], ['zoom', 'Controls'], ['end turn', 'End turn'], ['orders', 'This Turn']] as const) {
    await search(query);
    expect(first().textContent, query).toContain(label);
  }
});

it('answers a typed question, then its follow-ups, without giving an order', async () => {
  await search('what units are good for attacking cities?');
  expect(first().textContent).toContain('attacking cities');
  await userEvent.keyboard('{Enter}');
  expect(screen.getByRole('status').textContent).toContain('half damage');
  expect((screen.getByRole('combobox') as HTMLInputElement).value).toBe('');
  await userEvent.click(screen.getByRole('option', { name: /capture a city/ }));
  expect(screen.getByRole('status').textContent).toContain('health is 0');
  expect(close).not.toHaveBeenCalled();
  await userEvent.keyboard('{Backspace}');
  expect(screen.getByRole('status').textContent).toBe('');
  expect(useGame.getState().orders).toEqual([[]]);
});

it('says when it has no answer and offers questions it can answer', async () => {
  await search('who was napoleon?');
  expect(screen.getByRole('status').textContent).toContain('don’t know');
  expect(screen.getAllByRole('option').length).toBeGreaterThan(1);
  // Enter does not pick one of them for you; the arrows do.
  await userEvent.keyboard('{Enter}');
  expect(screen.getByRole('status').textContent).toContain('don’t know');
  await userEvent.keyboard('{ArrowDown}{Enter}');
  expect(screen.getByRole('status').textContent).not.toContain('don’t know');
});

it('explains a named thing first when asked what it is, and answers other questions first', async () => {
  for (const query of ['what is siege?', 'what are the Archers']) {
    await search(query);
    expect(first().textContent, query).not.toContain('Ask');
  }
  await search('what is siege?');
  expect(first().textContent).toContain('SiegeCombat');
  expect(screen.getByText('What units are good for attacking cities?')).toBeTruthy();
  await search('how do I heal my units');
  expect(first().textContent).toContain('How do I heal my units?');
});
