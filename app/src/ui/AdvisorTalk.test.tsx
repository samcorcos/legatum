// @vitest-environment happy-dom
// Asking beside the advisor: the command bar's questions and chat, with the map still in play.
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { useGame } from '../store';
import { citiesFixture } from '../test/citiesFixture';
import { viewFromFixture } from '../test/fixtureEngine';
import type { PlayerView } from '../types';
import { useAdvisor, type Suggestion } from './advisorModel';
import { NO_CHAT, openAsk, turnOf, useAsk, useChat } from './ask/askState';
import { CommandBar, useCommandBar } from './CommandBar';

const laptop = { width: 1000, height: 600, dock: new DOMRect(704, 434, 280, 166), foot: 600, above: [], open: 0, map: 299 };
vi.mock('./advisorStage', async (original) => {
  const m = await original<typeof import('./advisorStage')>();
  return { ...m, readScreen: () => laptop, useStage: (stage: 'talk' | 'audience') => m.stageLayout(stage, laptop) };
});
let view: PlayerView;
const keys = vi.fn();
function Bar() {
  const bar = useCommandBar(() => {});
  return bar.visible ? <CommandBar close={bar.close} ask={bar.ask} beside={bar.beside} places={{ menu: () => {}, sidebar: () => {} }} /> : null;
}
beforeEach(() => {
  view = viewFromFixture(citiesFixture(), 0);
  useChat.setState(NO_CHAT);
  useAdvisor.setState({ enabled: true, quiet: false, tips: {} });
  useGame.setState({ ...useGame.getInitialState(), views: [view], seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false] });
  window.addEventListener('keydown', keys); keys.mockClear();
  render(<Bar />);
});
afterEach(() => { window.removeEventListener('keydown', keys); cleanup(); });
const talk = () => screen.queryByTestId('advisor-talk');
const ask = (id?: string, moment?: Suggestion) => act(() => openAsk(id, moment));

it('opens beside him with a few questions, answers, and keeps the talk so far', async () => {
  ask();
  expect(document.activeElement).toBe(screen.getByRole('combobox'));
  expect(useAsk.getState().talking).toBe('talk');
  expect(document.querySelector('dialog, [data-game-overlay]')).toBeNull();
  // Return on an empty line picks nothing for the player.
  await userEvent.keyboard('{Enter}');
  expect(useChat.getState().asked).toBeNull();
  await userEvent.click(screen.getByRole('option', { name: 'How do I win?' }));
  const [next] = screen.getAllByRole('option').filter((o) => !o.classList.contains('command-show'));
  await userEvent.click(next);
  expect(talk()!.textContent).toContain('How do I win?');
  expect(useChat.getState().past).toHaveLength(1);
  // What he has answered is not offered again.
  expect(screen.queryByRole('option', { name: 'How do I win?' })).toBeNull();
});
it('keeps typing from the game, and Escape closes it', async () => {
  ask('win');
  await userEvent.keyboard('ab');
  expect(keys).not.toHaveBeenCalled();
  await userEvent.keyboard('{Escape}');
  expect(talk()).toBeNull();
  expect(useAsk.getState().talking).toBeNull();
});
it('points without ending the talk', async () => {
  const jump = vi.fn();
  useGame.setState({ jumpTo: jump });
  const hex = view.cities[0].pos;
  ask('advice', { id: 'x', title: 'Look here', why: 'A reason.', current: 0, steps: [{ instruction: '', target: { kind: 'tile', hex } }] });
  await userEvent.click(screen.getByRole('option', { name: 'Show me' }));
  expect(jump).toHaveBeenCalledWith(hex, true);
  expect(useAsk.getState().ring).toEqual({ kind: 'tile', hex });
  expect(talk()).not.toBeNull();
});
it('steps forward for a big moment once, without taking the keys, and goes when the player picks something', () => {
  ask('advice', { id: 'moment:win', title: 'You are 1 VP from winning', why: 'Hold it.', current: 0, steps: [], next: ['win'] });
  expect(talk()!.className).toContain('audience');
  expect(screen.getByRole('heading', { level: 2 }).textContent).toBe('You are 1 VP from winning');
  // His heading says it: the question is not repeated under it.
  expect(document.querySelector('.command-typed')).toBeNull();
  expect(document.activeElement).not.toBe(screen.getByRole('combobox'));
  expect(useAdvisor.getState().tips['moment:win']).toBe(view.turn);
  act(() => useGame.getState().select({ kind: 'city', id: view.cities[0].id }));
  expect(talk()).toBeNull();
});
it('never brings up the command bar for a big moment', () => {
  useGame.setState({ techOpen: true });
  ask('advice', { id: 'moment:win', title: 'You are 1 VP from winning', why: 'Hold it.', current: 0, steps: [], next: ['win'] });
  expect(talk()).toBeNull();
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(useAdvisor.getState().tips['moment:win']).toBeUndefined();
});
it('heads a chat with his suggestion only when it is about that', async () => {
  const said: Suggestion = { id: 'x', title: 'Build an Archer', why: 'A reason.', current: 0, steps: [] };
  useAsk.setState({ advice: { at: turnOf(useGame.getState()), said } });
  ask();
  await userEvent.click(screen.getByRole('option', { name: 'How do I win?' }));
  expect(screen.queryByRole('heading', { level: 2 })).toBeNull();
  ask('advice');
  await userEvent.keyboard('{Escape}');
  ask('advice');
  expect(screen.getByRole('heading', { level: 2 }).textContent).toBe('Build an Archer');
  await userEvent.click(screen.getAllByRole('option')[0]);
  expect(screen.getByRole('heading', { level: 2 }).textContent).toBe('Build an Archer');
});
it('gives the keys back to what opened it, or to what has taken its place', async () => {
  const button = document.createElement('button'), spare = document.createElement('button');
  spare.className = 'ask-top';
  document.body.append(button, spare);
  button.focus(); ask('win');
  await userEvent.keyboard('{Escape}');
  await waitFor(() => expect(document.activeElement).toBe(button));
  ask('win'); button.remove();
  await userEvent.keyboard('{Escape}');
  await waitFor(() => expect(document.activeElement).toBe(spare));
  spare.remove();
});
it('leaves Escape to a dialog open over it', async () => {
  ask('win');
  const dialog = document.createElement('dialog');
  dialog.open = true; dialog.dataset.dismissible = '';
  document.body.append(dialog);
  await userEvent.keyboard('{Escape}');
  expect(talk()).not.toBeNull();
  dialog.remove();
});
it('gives way to Research, a new turn and the advisor standing down', () => {
  for (const end of [() => useGame.setState({ techOpen: true }), () => useAdvisor.setState({ quiet: true }), () => useGame.setState({ views: [{ ...view, turn: view.turn + 1 }] })]) {
    useGame.setState({ techOpen: false, views: [view] }); useAdvisor.setState({ quiet: false });
    ask();
    expect(talk()).not.toBeNull();
    act(end);
    expect(talk()).toBeNull();
  }
});
it('leaves the command bar as it was for ⌘K and with the advisor off', () => {
  fireEvent.keyDown(window, { key: 'k', metaKey: true });
  expect(screen.getByRole('dialog').className).toBe('command-bar');
  fireEvent.keyDown(window, { key: 'k', metaKey: true });
  act(() => useAdvisor.setState({ enabled: false }));
  ask('win');
  expect(talk()).toBeNull();
  expect(screen.getByRole('dialog').className).toBe('command-bar');
});
it('gives the keys back to the face on his card, drawn afresh, not to the question under it (#4780)', async () => {
  const card = document.body.appendChild(document.createElement('aside'));
  card.className = 'advisor-card';
  const draw = () => { card.innerHTML = '<button class="advisor-seal"></button><button class="advisor-reply"></button>'; };
  try {
    draw(); card.querySelector<HTMLElement>('.advisor-seal')!.focus(); ask('win');
    // His card is off the screen while he talks, and comes back as a new one.
    draw();
    await userEvent.keyboard('{Escape}');
    await waitFor(() => expect(document.activeElement).toBe(card.querySelector('.advisor-seal')));
  } finally { card.remove(); }
});
