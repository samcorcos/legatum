// @vitest-environment happy-dom
import { act, cleanup, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.hoisted(() => { vi.stubEnv('VITE_LEGATUM_ASK_URL', 'https://ask.example/'); vi.stubEnv('VITE_LEGATUM_GAMES_URL', 'https://games.example'); });
import { FACTIONS, RULES as rules } from '../../data';
import { missionTree } from '../../missions/catalog';
import * as hosting from '../../net/hosting';
import { askedIn } from '../../platform/askedQuestions';
import { resetSessionUi, useGame } from '../../store';
import { citiesFixture } from '../../test/citiesFixture';
import { viewFromFixture } from '../../test/fixtureEngine';
import type { Suggestion } from '../advisorModel';
import { CommandBar, useCommandBar } from '../CommandBar';
import { choiceNow, MAX_BYTES, requestFor, useAskClaude } from './askClaude';
import { chatOf, NO_CHAT, useChat } from './askState';
import { AskSettings } from './AskSettings';

const openMenu = vi.fn();

const fetched = vi.fn();
const reply = (body: unknown, status = 200) => fetched.mockImplementation(async () => Response.json(body, { status }));
const start = (change = {}) => {
  const view = viewFromFixture(citiesFixture(), 0);
  useGame.setState({ ...useGame.getInitialState(), views: [view], seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false], ...change });
  render(<CommandBar close={vi.fn()} places={{ menu: openMenu, sidebar: vi.fn() }} />);
  return view;
};
/** The choice as saved by an earlier visit. */
const choose = (allowed: boolean | null) => {
  if (allowed === null) localStorage.removeItem('legatum.askClaude'); else localStorage.setItem('legatum.askClaude', allowed ? 'kept' : 'off');
  useAskClaude.setState({ allowed });
};
const type = (text: string) => userEvent.type(screen.getByRole('combobox'), text);
const status = () => screen.getByRole('status').textContent;

beforeEach(() => {
  localStorage.clear();
  useChat.setState(NO_CHAT, true);
  fetched.mockReset();
  vi.stubGlobal('fetch', fetched);
  choose(true);
  reply({ answer: 'Units with Siege.', show: 'win', next: ['gold', 'nope'] });
});
afterEach(cleanup);

it('asks before anything is sent, and Enter alone is not a yes', async () => {
  choose(null);
  start();
  await type('why do my spearmen lose?{Enter}{Enter}');
  expect(status()).toContain('Anthropic');
  expect(fetched).not.toHaveBeenCalled();
  await userEvent.click(screen.getByRole('option', { name: /Yes/ }));
  await waitFor(() => expect(status()).toContain('Units with Siege.'));
  expect(status()).toContain('Answered by Claude');
  expect(localStorage.getItem('legatum.askClaude')).toBe('kept');
  expect(screen.getAllByRole('option').map((o) => o.textContent)).toEqual(['Show me the Victory race', 'How do I get more Gold?Ask']);
});

it('takes no for an answer, then gives the written one and does not ask again', async () => {
  choose(null);
  start();
  await type('how do my units heal?{Enter}');
  await userEvent.click(screen.getByRole('option', { name: /^No/ }));
  expect(status()).toContain('Leave the unit alone');
  await type('how do my units heal?');
  expect(screen.queryByRole('option', { name: /Claude/ })).toBeNull();
  expect(fetched).not.toHaveBeenCalled();
});

it('says before the yes that it covers later questions, then does not ask again', async () => {
  choose(null);
  start();
  await type('why am I poor?{Enter}');
  expect(status()).toContain('this and future typed questions');
  expect(status()).toContain('city names');
  await userEvent.click(screen.getByRole('option', { name: 'Yes, turn on and ask' }));
  await waitFor(() => expect(status()).toContain('Units with Siege.'));
  cleanup();
  start();
  await type('why is my army weak?{Enter}');
  await waitFor(() => expect(status()).toContain('Units with Siege.'));
  expect(fetched).toHaveBeenCalledTimes(2);
});

it('turns on only through Settings, and off from the bar', async () => {
  for (const allowed of [null, false]) {
    openMenu.mockReset();
    choose(allowed);
    start();
    await type('claude{Enter}');
    expect(openMenu).toHaveBeenCalledWith('settings');
    expect(useAskClaude.getState().allowed).toBe(allowed);
    cleanup();
  }
  choose(true);
  start();
  await type('claude');
  await userEvent.click(screen.getByRole('option', { name: /Turn off Claude/ }));
  expect(useAskClaude.getState().allowed).toBe(false);
  expect(fetched).not.toHaveBeenCalled();
});

it.each([['gets a second player', { humans: [0, 1] }], ['moves to another turn', null]])(
  'drops the prompt when the game %s, and sends nothing', async (_, change) => {
    choose(null);
    const view = start();
    await type('why am I poor?{Enter}');
    const yes = screen.getByRole('option', { name: /^Yes/ });
    // The press lands on the row drawn before the change.
    act(() => { useGame.setState(change ?? { views: [{ ...view, turn: view.turn + 1 }] }); yes.click(); });
    await waitFor(() => expect(screen.queryByRole('option', { name: /^Yes/ })).toBeNull());
    expect(status()).not.toContain('Anthropic');
    expect(useAskClaude.getState().allowed).toBeNull();
    expect(fetched).not.toHaveBeenCalled();
  });

it.each(['a question waiting for a yes', 'words not yet sent'])('drops %s when another game takes this one’s place at the same turn', async (what) => {
  const waiting = what.includes('yes');
  choose(waiting ? null : true);
  const view = start();
  cleanup();
  function Bar() { const bar = useCommandBar(vi.fn()); return bar.visible ? <CommandBar close={bar.close} places={{ menu: openMenu, sidebar: vi.fn() }} /> : null; }
  render(<Bar />);
  await userEvent.keyboard('{Control>}k{/Control}');
  await type('why did my private troops lose?' + (waiting ? '{Enter}' : ''));
  const send = screen.getByRole('option', { name: waiting ? /^Yes/ : /Claude/ });
  // The press lands on the row drawn before the change, then on whatever is left.
  act(() => { useGame.setState({ ...resetSessionUi(), views: [{ ...view }] }); send.click(); });
  expect(screen.queryByRole('dialog')).toBeNull();
  await userEvent.keyboard('{Control>}k{/Control}{Enter}');
  expect(document.body.textContent).not.toContain('private troops');
  expect(fetched).not.toHaveBeenCalled();
  expect(useAskClaude.getState().allowed).toBe(waiting ? null : true);
});

it('does not send from a row drawn before a second player shared the screen', async () => {
  start();
  await type('why am I poor?');
  const row = screen.getByRole('option', { name: /Claude/ });
  act(() => { useGame.setState({ humans: [0, 1] }); row.click(); });
  expect(fetched).not.toHaveBeenCalled();
});

it('comes after a thing asked for by name, and before the Guide where it only mentions the words', async () => {
  start();
  const rows = () => screen.getAllByRole('option').map((o) => o.textContent!);
  await type('what is a granary?');
  await waitFor(() => expect(rows()[0]).toMatch(/^Granary/));
  expect(rows()).toContain('Ask “what is a granary?”Claude');
  await userEvent.clear(screen.getByRole('combobox'));
  await type('end turn');
  expect(rows().join()).not.toContain('Claude');
  await userEvent.clear(screen.getByRole('combobox'));
  await type('soldiers hungry');
  expect(rows()[0]).toBe('Ask “soldiers hungry”Claude');
  expect(fetched).not.toHaveBeenCalled();
});

/** Another tab turns Claude off: its row goes, and the rest move up. */
const off = () => act(() => { localStorage.setItem('legatum.askClaude', 'off'); window.dispatchEvent(new StorageEvent('storage', { key: 'legatum.askClaude' })); });

it('gives no order when the rows move between a press and its release', async () => {
  const pressed = vi.fn(), card = document.createElement('div');
  card.className = 'unit-panel';
  card.innerHTML = '<button>Heal</button>';
  card.addEventListener('click', pressed);
  document.body.append(card);
  const user = userEvent.setup();
  start();
  await type('how do I heal?');
  const rows = () => screen.getAllByRole('option');
  expect(rows()[1]!.textContent).toBe('How do I heal my units?Ask');
  await user.pointer({ keys: '[MouseLeft>]', target: rows()[1]! });
  off();
  expect(rows()[1]!.textContent).toMatch(/^Heal/);
  await user.pointer({ keys: '[/MouseLeft]', target: rows()[1]! });
  expect(pressed).not.toHaveBeenCalled();
  // A press and release on the row itself still does.
  await user.click(rows()[1]!);
  expect(pressed).toHaveBeenCalledOnce();
  card.remove();
});

it('takes the unit that was picked, of two that read the same', async () => {
  const view = viewFromFixture(citiesFixture(), 0), unit = view.units.find((u) => u.owner === view.me)!;
  start({ views: [{ ...view, units: [{ ...unit, id: 901, name: 'Boudica' }, { ...unit, id: 902, name: 'Boudica' }] }] });
  await type('how is boudica?');
  const rows = screen.getAllByRole('option'), at = rows.findIndex((o) => o.textContent!.startsWith('Boudica'));
  expect(rows[0]!.textContent).toContain('Claude');
  expect(rows[at + 1]!.textContent).toBe(rows[at]!.textContent);
  await userEvent.keyboard('{ArrowDown}'.repeat(at));
  off();
  await userEvent.keyboard('{Enter}');
  expect(useGame.getState().selection).toMatchObject({ kind: 'unit', id: 901 });
});

it('never lets Enter take a row the player did not pick when the rows change under it', async () => {
  const pressed = vi.fn(), card = document.createElement('div');
  card.className = 'unit-panel';
  card.innerHTML = '<button>Heal</button>';
  card.addEventListener('click', pressed);
  document.body.append(card);
  const highlighted = () => screen.queryByRole('option', { selected: true })?.textContent;
  start();
  await type('how do I heal?{ArrowDown}');
  expect(highlighted()).toBe('How do I heal my units?Ask');
  off();
  expect(highlighted()).toBe('How do I heal my units?Ask');
  await userEvent.keyboard('{Enter}');
  expect(status()).toContain('Leave the unit alone');
  cleanup();
  // The picked row itself goes: nothing is highlighted, and Enter does nothing.
  choose(true);
  start();
  await type('how do I heal?{ArrowDown}{ArrowUp}');
  expect(highlighted()).toContain('Claude');
  off();
  expect(highlighted()).toBeUndefined();
  await userEvent.keyboard('{Enter}');
  expect(pressed).not.toHaveBeenCalled();
  expect(fetched).not.toHaveBeenCalled();
  card.remove();
});

it.each(['arrives', 'fails'])('does not send a word on Enter before the Guide %s, but does send a question', async (end) => {
  let settle!: () => void;
  const real = await vi.importActual<typeof import('../guideIndex')>('../guideIndex');
  vi.doMock('../guideIndex', () => new Promise((yes, no) => { settle = () => end === 'arrives' ? yes(real) : no(new Error('offline')); }));
  try {
    start();
    await waitFor(() => expect(settle).toBeTruthy());
    await type('bankruptcy{Enter}');
    expect(fetched).not.toHaveBeenCalled();
    await act(async () => { settle(); await new Promise((r) => setTimeout(r, 20)); });
    if (end === 'arrives') await waitFor(() => expect(screen.getAllByRole('option')[0]!.textContent).toMatch(/^Bankruptcy/));
    else await userEvent.keyboard('{Enter}');
    expect(fetched).not.toHaveBeenCalled();
    await userEvent.clear(screen.getByRole('combobox'));
    await type('why am I poor?{Enter}');
    expect(fetched).toHaveBeenCalledOnce();
  } finally { vi.doUnmock('../guideIndex'); }
});

it('sends the question and the written answers, and nothing else of the game', async () => {
  const view = start();
  await type('why am I poor?{Enter}');
  const [url, init] = fetched.mock.calls[0]!;
  expect(url).toBe('https://ask.example/v1/ask');
  expect(init.credentials).toBe('omit');
  const body = JSON.parse(init.body);
  expect(Object.keys(body)).toEqual(['rules', 'question', 'facts']);
  // The Worker compares it with this file's.
  expect(body.rules).toBe(rules.saveVersion);
  expect(body.question).toBe('why am I poor?');
  for (const f of body.facts) {
    expect(Object.keys(f)).toEqual(['id', 'question', 'text', 'can_show']);
    // The Worker's limits (infra/ask/src/model.ts).
    expect(f.id).toMatch(/^[a-z]{2,16}$/);
    expect(f.question.length).toBeLessThanOrEqual(120);
    expect(f.text.length).toBeGreaterThan(0);
    expect(f.text.length).toBeLessThanOrEqual(2000);
  }
  expect(body.facts.length).toBeLessThanOrEqual(20);
  expect(init.body.length).toBeLessThan(16 * 1024);
  for (const p of view.players) expect(init.body).not.toContain(p.name);
});

it('never sends a name the player typed, or a place they cannot see', async () => {
  const view = viewFromFixture(citiesFixture(), 0);
  const rival = view.cities.find((c) => c.owner !== view.me) ?? view.cities[0]!;
  start({ views: [{ ...view, players: view.players.map((p) => ({ ...p, name: 'SENTINEL' + p.id })),
    cities: [...view.cities, { ...rival, id: 9999, owner: view.players.find((p) => p.id !== view.me)!.id, name: 'HIDDENTOWN', visible: false, detail: undefined }] }] });
  await type('what is going on?{Enter}');
  expect(fetched.mock.calls[0]![1].body).not.toMatch(/SENTINEL|HIDDENTOWN/);
});

it.each([
  [{ error: 'today', retry_after: 17_000 }, 429, 'No questions left for Claude today. Ask again in 5 hours.'],
  [{ error: 'today', retry_after: 60 }, 429, 'Ask again in an hour.'],
  [{ error: 'credit' }, 503, 'Claude’s questions are used up for now.'],
  [{ error: 'busy' }, 503, 'Claude is busy. Try again in a minute.'],
  [{ error: 'answer', why: 'too long' }, 502, 'Claude’s answer failed a check'],
  [{ error: 'rules' }, 409, 'Claude can’t answer for this version of the game.'],
  [{ error: 'off' }, 503, 'turned off for now'],
  [{ error: 'key' }, 503, 'Claude can’t answer right now.'],
  [{ error: 'failed' }, 502, 'Claude can’t answer right now.'],
  [{ error: 'constructor' }, 500, 'Claude can’t answer right now.'],
])('says why when the server gives %o, then the written answer', async (body, code, words) => {
  reply(body, code);
  start();
  await type('how do my units heal?{Enter}');
  await waitFor(() => expect(status()).toContain(words));
  expect(status()).toContain('Leave the unit alone');
});

it.each([['how do i heal my units', 1], ['how do my units heal?', 2]])('heads the written answer to %s with %i question(s)', async (typed, headings) => {
  reply({ error: 'busy' }, 503);
  start();
  await type(typed + '{Enter}');
  await waitFor(() => expect(status()).toContain('Leave the unit alone'));
  expect(document.querySelectorAll('.command-answer h3')).toHaveLength(headings);
});

it.each([
  ['the connection fails', new TypeError('Failed to fetch'), true, 'Claude can’t answer right now.'],
  ['the player is offline', new TypeError('Failed to fetch'), false, 'You’re offline'],
  ['it takes too long', new DOMException('', 'TimeoutError'), true, 'Claude took too long. Try again.'],
])('says so when %s', async (_, error, online, words) => {
  vi.spyOn(navigator, 'onLine', 'get').mockReturnValue(online);
  fetched.mockRejectedValue(error);
  start();
  await type('how do my units heal?{Enter}');
  await waitFor(() => expect(status()).toContain(words));
  expect(status()).toContain('Leave the unit alone');
});

it('says it does not know when Claude does not', async () => {
  reply({ answer: null, show: null, next: [] });
  start();
  await type('who was napoleon?{Enter}');
  await waitFor(() => expect(status()).toContain('don’t know'));
});

it('drops a reply to a game or a question left behind, and keeps one that comes a turn later', async () => {
  let answer!: (r: Response) => void;
  const late = () => fetched.mockImplementation(() => new Promise((r) => { answer = r; }));
  late();
  const view = start();
  await type('how do my units heal?{Enter}');
  expect(status()).toContain('Thinking');
  act(() => useGame.setState({ views: [{ ...view, turn: view.turn + 1 }] }));
  answer(Response.json({ answer: 'A turn later.', show: null, next: [] }));
  await waitFor(() => expect(status()).toContain('A turn later.'));
  await type('and then?{Enter}');
  act(() => useGame.setState({ sessionResets: useGame.getState().sessionResets + 1 }));
  answer(Response.json({ answer: 'Late words.', show: null, next: [] }));
  await new Promise((r) => setTimeout(r, 20));
  expect(status()).not.toMatch(/later|Late words/);
  await type('how do my units heal?{Enter}');
  const first = answer;
  await userEvent.keyboard('{Backspace}');
  expect(status()).toBe('');
  await type('why am I poor?{Enter}');
  first(Response.json({ answer: 'Late words.', show: null, next: [] }));
  await new Promise((r) => setTimeout(r, 20));
  expect(status()).toContain('Thinking');
  expect(status()).not.toContain('Late words');
});

const sent = (call: number) => JSON.parse(fetched.mock.calls[call]![1].body) as { question: string; facts: { id: string; question: string; text: string }[] };
const fact = (call: number, id: string) => sent(call).facts.find((f) => f.id === id)?.text;

it('is a chat: a follow-up keeps what was said on show and sends it along', async () => {
  start();
  await type('why am I poor?{Enter}');
  await waitFor(() => expect(status()).toContain('Units with Siege.'));
  expect(fact(0, 'chat')).toBeUndefined();
  reply({ answer: 'Horsemen too.', show: null, next: [] });
  // Not a question, and the name of a place: in a chat both still go to Claude.
  await type('and cities');
  expect(status()).toContain('Units with Siege.');
  expect(screen.getAllByRole('option')[0]!.textContent).toBe('Ask “and cities”Claude');
  await userEvent.keyboard('{Enter}');
  await waitFor(() => expect(status()).toContain('Horsemen too.'));
  expect(status()).toMatch(/why am I poor\?.*Units with Siege\..*and cities.*Horsemen too\./);
  expect(sent(1).question).toBe('and cities');
  expect(fact(1, 'chat')).toBe('Player: why am I poor?\nYou: Units with Siege.');
});

it('follows on from a written answer', async () => {
  start();
  await userEvent.click(screen.getByRole('option', { name: /^How do I get more Gold/ }));
  expect(fetched).not.toHaveBeenCalled();
  await type('is that a lot?{Enter}');
  await waitFor(() => expect(status()).toContain('Units with Siege.'));
  expect(fact(0, 'chat')).toMatch(/^Player: How do I get more Gold\?\nYou: .+/);
});

it('is one row away when the bar opens again, but a new question there starts a new chat', async () => {
  start();
  await type('why am I poor?{Enter}');
  await waitFor(() => expect(status()).toContain('Units with Siege.'));
  cleanup();
  render(<CommandBar close={vi.fn()} places={{ menu: openMenu, sidebar: vi.fn() }} />);
  expect(status()).toBe('');
  await userEvent.click(screen.getByRole('option', { name: 'Back to your chat' }));
  expect(status()).toContain('Units with Siege.');
  await userEvent.keyboard('{Backspace}');
  await type('why is my army weak?{Enter}');
  await waitFor(() => expect(status()).toContain('Units with Siege.'));
  expect(status()).not.toContain('poor');
  expect(fact(1, 'chat')).toBeUndefined();
});

it('keeps a long chat within the server’s limits', async () => {
  useChat.setState({ of: chatOf({ sessionResets: useGame.getInitialState().sessionResets, seat: 0 }), asked: 'win', typed: null,
    past: Array.from({ length: 30 }, (_, i) => ({ question: 'q'.repeat(200) + i, answer: 'a'.repeat(700), claude: true })) });
  start({ sessionResets: useGame.getInitialState().sessionResets });
  await userEvent.click(screen.getByRole('option', { name: 'Back to your chat' }));
  await type('what are granaries, spearmen, archers, walls and barracks for?{Enter}');
  const { facts } = sent(0);
  expect(facts.length).toBeLessThanOrEqual(20);
  for (const f of facts) { expect(f.id).toMatch(/^[a-z]{2,16}$/); expect(f.text.length).toBeLessThanOrEqual(2000); expect(f.question.length).toBeLessThanOrEqual(120); }
  expect(fetched.mock.calls[0]![1].body.length).toBeLessThan(16 * 1024);
});

it('tells Claude what the player has, and the card of a thing the question names', async () => {
  const view = viewFromFixture(citiesFixture(), 0);
  start({ views: [{ ...view, industry: {} as never }] });
  await type('why do I need munitions?{Enter}');
  const facts = sent(0).facts;
  expect(facts.find((f) => f.question.startsWith('What is Munitions'))!.text).toMatch(/costs Munitions: .*20 for Riflemen/);
  expect(fact(0, 'empire')).toContain(view.cities.find((c) => c.owner === view.me)!.name);
  expect(fact(0, 'game')).toContain('Industry is on');
});

it('tries once more when an answer fails the check', async () => {
  reply({ answer: 'Second try.', show: null, next: [] });
  fetched.mockImplementationOnce(async () => Response.json({ error: 'answer', why: 'unknown place' }, { status: 502 }));
  start();
  await type('why am I poor?{Enter}');
  await waitFor(() => expect(status()).toContain('Second try.'));
  expect(fetched).toHaveBeenCalledTimes(2);
  expect(fetched.mock.calls[1]![1].body).toBe(fetched.mock.calls[0]![1].body);
});

it.each([
  ['another game is open', () => { cleanup(); useGame.setState({ sessionResets: useGame.getState().sessionResets + 1 }); }],
  ['the other player has the screen', () => { cleanup(); useGame.setState({ seat: 1, humans: [0, 1], views: [useGame.getState().views![0]!, viewFromFixture(citiesFixture(), 1)] }); }],
  ['the host has removed the player', () => { cleanup(); useGame.setState({ client: null, views: null, screen: 'join', busy: null }); }],
  ['the online game has ended', () => { cleanup(); useGame.setState({ client: null, views: null, screen: 'title', busy: null }); }],
  ['a second player shares the screen', () => useGame.setState({ humans: [0, 1] })],
  ['the player has said no', () => localStorage.setItem('legatum.askClaude', 'off')],
  ['the player has said no and yes again', () => { useAskClaude.getState().allow(false); useAskClaude.getState().allow(true); }],
  ['the choice was cleared and made again in another tab', () => { for (const newValue of [null, 'kept']) window.dispatchEvent(new StorageEvent('storage', { key: 'legatum.askClaude', newValue })); }],
  ['a no and a yes came from another tab', () => window.dispatchEvent(new StorageEvent('storage', { key: 'legatum.askClaude', newValue: 'off' }))],
])('does not try again once %s', async (_, change) => {
  let answer!: (r: Response) => void;
  fetched.mockImplementation(() => new Promise((r) => { answer = r; }));
  start();
  await type('why do I need mathematics?{Enter}');
  act(change);
  await act(async () => { answer(Response.json({ error: 'answer', why: 'unknown place' }, { status: 502 })); await new Promise((r) => setTimeout(r, 20)); });
  expect(fetched).toHaveBeenCalledOnce();
});

it('sends the same request again a turn later in the same game', async () => {
  let answer!: (r: Response) => void;
  fetched.mockImplementationOnce(() => new Promise((r) => { answer = r; }));
  const view = start();
  await type('why am I poor?{Enter}');
  act(() => useGame.setState({ views: [{ ...view, turn: view.turn + 1 }] }));
  await act(async () => { answer(Response.json({ error: 'answer', why: 'unknown place' }, { status: 502 })); });
  await waitFor(() => expect(status()).toContain('Units with Siege.'));
  expect(fetched).toHaveBeenCalledTimes(2);
  expect(fetched.mock.calls[1]![1].body).toBe(fetched.mock.calls[0]![1].body);
});

it('answers in an online game, where each player has their own device', async () => {
  start({ net: {} as never });
  await type('what are my units for?{Enter}');
  await waitFor(() => expect(status()).toContain('Units with Siege.'));
});

it('keeps to the written answers when two players share the screen', async () => {
  start({ humans: [0, 1] });
  await type('how do my units heal?');
  expect(screen.queryByRole('option', { name: /Claude/ })).toBeNull();
});

it.each([['turns it off', 'off'], ['clears the site data', null]])('sends nothing once another tab %s', async (_, value) => {
  start();
  await type('how do my units heal?');
  if (value) localStorage.setItem('legatum.askClaude', value); else localStorage.removeItem('legatum.askClaude');
  await userEvent.keyboard('{Enter}');
  await waitFor(() => expect(status()).toContain('Leave the unit alone'));
  expect(status()).not.toContain('Claude');
  expect(fetched).not.toHaveBeenCalled();
});

it('follows a choice made in another tab', () => {
  localStorage.setItem('legatum.askClaude', 'off');
  act(() => { window.dispatchEvent(new StorageEvent('storage', { key: 'legatum.askClaude' })); });
  expect(useAskClaude.getState().allowed).toBe(false);
});

it('a no that full storage refuses still ends the saved yes', () => {
  let kept: string | null = 'kept';
  vi.stubGlobal('localStorage', { getItem: () => kept, setItem: () => { throw new DOMException('', 'QuotaExceededError'); }, removeItem: () => { kept = null; } });
  useAskClaude.getState().allow(false);
  expect(kept).toBeNull();
  expect(useAskClaude.getState()).toMatchObject({ allowed: false, unsaved: 'no' });
  vi.unstubAllGlobals();
  // Stored as soon as the browser lets it be.
  expect(choiceNow()).toMatchObject({ allowed: false, unsaved: null });
  expect(localStorage.getItem('legatum.askClaude')).toBe('off');
});

it('a no holds while storage is blocked, and the old yes does not come back with it', () => {
  const { container } = render(<AskSettings />);
  const blocked = () => { throw new DOMException('', 'SecurityError'); };
  vi.stubGlobal('localStorage', { getItem: blocked, setItem: blocked, removeItem: blocked });
  act(() => useAskClaude.getState().allow(false));
  expect(container.textContent).toContain('Claude is off until you close this page.');
  vi.unstubAllGlobals();
  expect(localStorage.getItem('legatum.askClaude')).toBe('kept');
  act(() => { choiceNow(); });
  expect(useAskClaude.getState().allowed).toBe(false);
  expect(container.textContent).not.toContain('until you close');
});

it('stops saying a yes was not saved once one from another tab is', () => {
  choose(null);
  const { container } = render(<AskSettings />);
  const blocked = () => { throw new DOMException('', 'SecurityError'); };
  vi.stubGlobal('localStorage', { getItem: () => null, setItem: blocked, removeItem: blocked });
  act(() => useAskClaude.getState().allow(true));
  vi.unstubAllGlobals();
  expect(container.textContent).toContain('so Claude is still off');
  elsewhere('kept');
  heard('kept');
  expect(useAskClaude.getState()).toMatchObject({ allowed: true, unsaved: null });
  expect(container.textContent).not.toContain('still off');
});

it('says so when the browser cannot save a yes, and sends nothing', async () => {
  choose(null);
  start();
  await type('how do my units heal?{Enter}');
  const blocked = () => { throw new DOMException('', 'SecurityError'); };
  vi.stubGlobal('localStorage', { getItem: () => null, setItem: blocked, removeItem: blocked });
  await userEvent.click(screen.getByRole('option', { name: /^Yes/ }));
  vi.unstubAllGlobals();
  vi.stubGlobal('fetch', fetched);
  expect(status()).toContain('so Claude is still off');
  expect(status()).toContain('Leave the unit alone');
  expect(fetched).not.toHaveBeenCalled();
});

it('says what is sent beside the switch', () => {
  const { container } = render(<AskSettings />);
  expect(container.textContent).toContain('Let Claude answer typed questions');
  expect(container.textContent).toContain('In solo and online games, Anthropic gets your typed questions, the chat so far and game facts, including city names');
});

/** As kept once Claude is back on, from Settings. */
const on = () => act(() => { useAskClaude.getState().allow(true); });

it('never sends a question the player said no to, even in a later chat', async () => {
  choose(null);
  start();
  await userEvent.click(screen.getByRole('option', { name: /^How do I get more Gold/ }));
  await type('why is my gold for munitions private?{Enter}');
  await userEvent.click(screen.getByRole('option', { name: /^No/ }));
  on();
  await type('and why?{Enter}');
  await waitFor(() => expect(status()).toContain('Units with Siege.'));
  expect(status()).toContain('private');
  expect(fetched.mock.calls[0]![1].body).not.toMatch(/private|"chat"|thinga/);
  await type('go on{Enter}');
  await waitFor(() => expect(fetched).toHaveBeenCalledTimes(2));
  expect(fact(1, 'chat')).toBe('Player: and why?\nYou: Units with Siege.');
});

it('never sends what was asked while Claude was off, or refused in another tab', async () => {
  choose(false);
  start();
  await type('what is a granary?{Enter}');
  expect(status()).toContain('granary');
  on();
  await type('and why?');
  localStorage.setItem('legatum.askClaude', 'off');
  await userEvent.keyboard('{Enter}');
  await waitFor(() => expect(status()).not.toContain('Thinking'));
  expect(fetched).not.toHaveBeenCalled();
  on();
  await type('go on{Enter}');
  await waitFor(() => expect(status()).toContain('Units with Siege.'));
  expect(fact(0, 'chat')).toBeUndefined();
  expect(fetched.mock.calls[0]![1].body).not.toMatch(/granary\?|and why/);
});

/** The saved choice as another tab leaves it, before this one hears of it. */
const elsewhere = (choice: 'kept' | 'off') => localStorage.setItem('legatum.askClaude', choice);
const heard = (newValue: string) => act(() => { window.dispatchEvent(new StorageEvent('storage', { key: 'legatum.askClaude', newValue: newValue || null })); });

it('keeps a card’s answer private when another tab turned Claude off just before', async () => {
  start();
  await type('what is a granary?');
  elsewhere('off');
  await userEvent.keyboard('{Enter}');
  heard('off');
  expect(status()).toContain('granary');
  on();
  await type('and why?{Enter}');
  await waitFor(() => expect(status()).toContain('Units with Siege.'));
  await type('go on{Enter}');
  await waitFor(() => expect(fetched).toHaveBeenCalledTimes(2));
  for (const call of [0, 1]) expect(fetched.mock.calls[call]![1].body).not.toMatch(/granary\?/);
  expect(sent(0).facts.some((f) => f.id === 'thinga')).toBe(false);
});

it.each([['is heard at once', true], ['is not heard yet', false]])('does not send words typed while Claude was off when a yes elsewhere %s', async (_, known) => {
  choose(false);
  start();
  await type('how do my private units heal?');
  elsewhere('kept');
  if (known) heard('kept');
  await userEvent.keyboard('{Enter}');
  expect(fetched).not.toHaveBeenCalled();
  if (!known) {
    // Answered here, so the next question goes without it.
    expect(status()).toContain('Leave the unit alone');
    await type('and now?{Enter}');
    await waitFor(() => expect(fetched).toHaveBeenCalledOnce());
    expect(fetched.mock.calls[0]![1].body).not.toContain('private');
    return;
  }
  // Typing on doesn't make them words for Claude, but picking its row does.
  await type(' or not{Enter}');
  expect(fetched).not.toHaveBeenCalled();
  await userEvent.click(screen.getByRole('option', { name: /Claude/ }));
  await waitFor(() => expect(fetched).toHaveBeenCalledOnce());
});

it.each([
  ['a yes heard, then one more key', null, [['kept', true]], '?'],
  ['a yes not heard, then one more key', null, [['kept', false]], '?'],
  ['off then on', true, [['off', true], ['kept', true]], ''],
  ['off then on, then one more key', true, [['off', true], ['kept', true]], '?'],
  ['off then on, heard only once on', true, [['off', false], ['kept', false], ['off', 'late']], ''],
  ['cleared then on, heard only once on', true, [['', false], ['kept', false], ['', 'late'], ['kept', 'late']], ''],
  ['off, cleared, then on', true, [['off', true], ['', true], ['kept', true]], '?'],
] as const)('sends no words on Enter after %s', async (_, first, steps, more) => {
  choose(first);
  start();
  await type('how do my private units heal');
  for (const [choice, hears] of steps) {
    if (hears === 'late') { heard(choice); continue; }
    if (choice) elsewhere(choice); else localStorage.removeItem('legatum.askClaude');
    if (hears) heard(choice);
  }
  await type(more + '{Enter}');
  expect(fetched).not.toHaveBeenCalled();
  await userEvent.click(screen.getByRole('option', { name: /Claude/ }));
  await waitFor(() => expect(fetched).toHaveBeenCalledOnce());
});

it('drops a prompt when a no comes from another tab, heard or not', async () => {
  for (const known of [true, false]) {
    choose(null);
    useChat.setState(NO_CHAT, true);
    fetched.mockClear();
    start();
    await type('what is a granary?{Enter}');
    await type('and why?{Enter}{ArrowDown}');
    expect(screen.getByRole('option', { selected: true }).textContent).toMatch(/^Yes/);
    elsewhere('off');
    if (known) heard('off');
    await userEvent.keyboard('{Enter}');
    expect(fetched).not.toHaveBeenCalled();
    expect(localStorage.getItem('legatum.askClaude')).toBe('off');
    expect(screen.queryByRole('option', { name: /^Yes/ })).toBeNull();
    // What came before the no stays here after a new yes.
    on();
    const back = screen.queryByRole('option', { name: 'Back to your chat' });
    if (back) await userEvent.click(back);
    expect(status()).toContain('granary');
    await type('go on{Enter}');
    await waitFor(() => expect(fetched).toHaveBeenCalledOnce());
    expect(fact(0, 'chat')).toBeUndefined();
    cleanup();
  }
});

it('answers here when another tab said no before the prompt could open', async () => {
  choose(null);
  start();
  await type('how do my units heal?');
  elsewhere('off');
  await userEvent.keyboard('{Enter}');
  expect(status()).toContain('Leave the unit alone');
  expect(screen.queryByRole('option', { name: /^Yes/ })).toBeNull();
  expect(localStorage.getItem('legatum.askClaude')).toBe('off');
});

it('keeps the chat private after a no that full storage refused', async () => {
  start();
  await type('what is a granary?{Enter}');
  let kept: string | null = 'kept', full = true;
  vi.stubGlobal('localStorage', { getItem: () => kept, removeItem: () => { kept = null; },
    setItem: (_: string, value: string) => { if (full) throw new DOMException('', 'QuotaExceededError'); kept = value; } });
  act(() => useAskClaude.getState().allow(false));
  full = false;
  expect(useAskClaude.getState().allowed).toBe(false);
  on();
  await type('and why?{Enter}');
  await waitFor(() => expect(status()).toContain('Units with Siege.'));
  vi.unstubAllGlobals();
  expect(fact(0, 'chat')).toBeUndefined();
});

it('sends what was answered here before a first yes, as the prompt says', async () => {
  choose(null);
  start();
  await type('what is a granary?{Enter}');
  await type('and why?{Enter}');
  await userEvent.click(screen.getByRole('option', { name: /^Yes/ }));
  await waitFor(() => expect(fetched).toHaveBeenCalledOnce());
  expect(fact(0, 'chat')).toContain('Player: what is a granary?');
});

it('forgets that Claude’s row was picked once the choice has changed', async () => {
  start();
  await type('how do I heal?{ArrowDown}{ArrowUp}');
  expect(screen.getByRole('option', { selected: true }).textContent).toContain('Claude');
  off();
  on();
  expect(screen.queryByRole('option', { selected: true })).toBeNull();
  await userEvent.keyboard('{Enter}');
  expect(fetched).not.toHaveBeenCalled();
});

it('takes Enter as usual for words begun after the change', async () => {
  start();
  await type('why');
  off();
  on();
  await userEvent.clear(screen.getByRole('combobox'));
  await type('why am I poor?{Enter}');
  await waitFor(() => expect(fetched).toHaveBeenCalledOnce());
});

it('keeps what was asked under no choice yet once Claude is turned off, however that is done', async () => {
  for (const turnOff of [() => { useAskClaude.getState().allow(false); }, () => { elsewhere('off'); heard('off'); }, () => { elsewhere('kept'); heard('off'); }]) {
    choose(null);
    fetched.mockClear();
    useChat.setState(NO_CHAT, true);
    start();
    await type('what is a granary?{Enter}');
    act(turnOff);
    on();
    await type('and why?{Enter}');
    await waitFor(() => expect(status()).toContain('Units with Siege.'));
    expect(fact(0, 'chat')).toBeUndefined();
    cleanup();
  }
});

it('keeps each player’s chat from the other on a shared screen', async () => {
  const view = viewFromFixture(citiesFixture(), 0);
  start({ humans: [0, 1], views: [view, viewFromFixture(citiesFixture(), 1)], orders: [[], []], errors: [[], []], ready: [false, false] });
  await userEvent.click(screen.getByRole('option', { name: /^How do I get more Gold/ }));
  expect(status()).toContain('Gold');
  act(() => useGame.setState({ seat: 1 }));
  expect(status()).toBe('');
  expect(screen.queryByRole('option', { name: 'Back to your chat' })).toBeNull();
});

it('gives no order when Claude goes and an order moves up into its place', async () => {
  const pressed = vi.fn(), card = document.createElement('div');
  card.className = 'unit-panel';
  card.innerHTML = '<button>Fortify</button>';
  card.addEventListener('click', pressed);
  document.body.append(card);
  start();
  await userEvent.click(screen.getByRole('option', { name: /^How do I get more Gold/ }));
  await type('fortify');
  expect(screen.getAllByRole('option')[0]!.textContent).toBe('Ask “fortify”Claude');
  off();
  expect(screen.getAllByRole('option')[0]!.textContent).toMatch(/^Fortify/);
  expect(screen.queryByRole('option', { selected: true })).toBeNull();
  await userEvent.keyboard('{Enter}');
  expect(pressed).not.toHaveBeenCalled();
  // Picked, it is meant.
  await userEvent.keyboard('{ArrowDown}{Enter}');
  expect(pressed).toHaveBeenCalledOnce();
  card.remove();
});

const industry = () => ({ views: [{ ...viewFromFixture(citiesFixture(), 0), industry: {} as never }] });
it('answers “what units need munitions” directly even with online answers enabled', async () => {
  start(industry());
  await type('what units need munitions{Enter}');
  expect(status()).toMatch(/costs Munitions: 10 for Musketmen and Arquebusiers; 20 for Riflemen/);
  expect(fetched).not.toHaveBeenCalled();
});

it('answers “what are munitions for?” in the bar, and Claude can go on from it', async () => {
  start(industry());
  await type('what are munitions for?{Enter}');
  expect(status()).toMatch(/what are munitions for\?.*20 for Riflemen/);
  expect(fetched).not.toHaveBeenCalled();
  expect(screen.getByPlaceholderText('Ask a follow-up')).toBeTruthy();
  await type('how do I get them?{Enter}');
  await waitFor(() => expect(status()).toContain('Units with Siege.'));
  expect(fact(0, 'chat')).toMatch(/^Player: what are munitions for\?\nYou: Each of these .*Riflemen/);
  expect(sent(0).facts.some((f) => f.question.startsWith('What is Munitions'))).toBe(true);
});

it.each([['off', false], ['on', true]])('explains it with Claude %s', async (_, allowed) => {
  choose(allowed);
  useGame.setState({ ...useGame.getInitialState(), ...industry(), seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false] });
  render(<CommandBar close={vi.fn()} places={{ menu: openMenu, sidebar: vi.fn() }} />);
  await type('what are munitions for?{Enter}');
  expect(status()).toMatch(/costs Munitions: .*20 for Riflemen/);
  expect(status()).not.toContain('don’t know');
  expect(fetched).not.toHaveBeenCalled();
});

it('asks again after a yes to solo games only, and keeps an old no', async () => {
  localStorage.setItem('legatum.askClaude', 'on');
  act(() => { window.dispatchEvent(new StorageEvent('storage', { key: 'legatum.askClaude' })); });
  expect(useAskClaude.getState().allowed).toBeNull();
  start({ net: {} as never });
  await type('why am I poor?{Enter}');
  expect(status()).toContain('in solo and online games');
  expect(fetched).not.toHaveBeenCalled();
  await userEvent.click(screen.getByRole('option', { name: /^Yes/ }));
  await waitFor(() => expect(fetched).toHaveBeenCalledOnce());
  await type('and now?{Enter}');
  await waitFor(() => expect(fetched).toHaveBeenCalledTimes(2));
});

it('tells two empires of one people apart without a player’s name, in the facts and the chat', async () => {
  const view = viewFromFixture(citiesFixture(), 0), mine = view.players.find((p) => p.id === view.me)!;
  const at = { ...view, players: view.players.map((p) => ({ ...p, faction: mine.faction, name: 'SENTINEL' + p.id })),
    diplomacy: { ...view.diplomacy, relations: view.diplomacy.relations.map((r) => ({ ...r, state: 'War' as const })) } };
  start({ views: [at] });
  await type('declare war');
  await userEvent.click(screen.getByRole('option', { name: /^How do I declare War/ }));
  expect(status()).toContain('SENTINEL');
  await type('who is that?{Enter}');
  await waitFor(() => expect(fetched).toHaveBeenCalledOnce());
  expect(fact(0, 'war')).toMatch(/at War with .* · Player \d/);
  expect(fact(0, 'chat')).toMatch(/at War with .* · Player \d/);
  expect(fetched.mock.calls[0]![1].body).not.toContain('SENTINEL');
});

it.each([['Chinese', '城'], ['control characters', '\u001f'], ['quotes', '"'], ['emoji', '🏰'], ['plain letters', 'q']])('fits the server’s limit in bytes with %s', (_, sign) => {
  const view = viewFromFixture(citiesFixture(), 0), own = view.cities.find((c) => c.owner === view.me)!;
  const cities = Array.from({ length: 45 }, (_, i) => ({ ...own, id: 5000 + i, name: sign.repeat(20) }));
  const c = { view: { ...view, cities }, orders: [], errors: [], city: cities[0] };
  useGame.setState({ ...useGame.getInitialState(), views: [c.view], seat: 0 });
  const past = Array.from({ length: 4 }, () => ({ question: sign.repeat(200 / sign.length), answer: sign.repeat(280), claude: true }));
  const text = requestFor(c, 'granaries spearmen archers walls ' + sign.repeat(80), past);
  expect(new TextEncoder().encode(text).length).toBeLessThanOrEqual(MAX_BYTES);
  const { facts } = JSON.parse(text) as { facts: { id: string; text: string }[] };
  expect(facts.length).toBeLessThanOrEqual(20);
  for (const id of ['game', 'empire', 'chat', 'siege', 'next']) expect(facts.find((f) => f.id === id)!.text.length).toBeGreaterThan(20);
  expect(text).not.toMatch(/\\ud[89a-f]/i);
});

it('tells Claude what a city builds after this turn’s orders', async () => {
  const view = viewFromFixture(citiesFixture(), 0), city = view.cities.find((c) => c.name === 'Bern')!;
  const order = { type: 'SetProduction', city: city.id, item: { kind: 'Unit', unit: 'Spearman' } } as never;
  start({ views: [view], orders: [[order]] });
  await type('why am I poor?{Enter}');
  expect(fact(0, 'empire')).toMatch(/Bern \(population \d+, building Spearman|building Spearmen/);
});

it('tells Claude the player’s active and open missions, subsidy eligibility, and stays within 20 facts', async () => {
  const base = viewFromFixture(citiesFixture(), 0), city = base.cities.find((c) => c.owner === base.me)!;
  const players = [
    { ...base.players[0]!, id: 0, team: 0, faction: 'Byzantium' as const, name: 'SECRET_ME', alive: true },
    { ...base.players[1]!, id: 1, team: 1, faction: 'Rome' as const, name: 'SECRET_ROME', alive: true },
    { ...base.players[1]!, id: 2, team: 2, faction: 'Egypt' as const, name: 'SECRET_EGYPT', alive: true },
  ];
  const view = {
    ...base,
    world_age: 2,
    players,
    diplomacy: {
      ...base.diplomacy,
      deals: true,
      met: [1, 2],
      relations: [
        { a: 0, b: 1, state: 'Peace' as const, since: 1, guarantee_until: 0, effective_turn: 1, version: 1, war_id: 0, declarers: [] },
        { a: 0, b: 2, state: 'Peace' as const, since: 1, guarantee_until: 0, effective_turn: 1, version: 1, war_id: 0, declarers: [] },
        { a: 1, b: 2, state: 'War' as const, since: 1, guarantee_until: 0, effective_turn: 1, version: 1, war_id: 1, declarers: [1] },
      ],
    },
    missions: [
      {
        player: 0, chapter: 1, route: 2, status: 'active' as const, city: city.id, city_name: city.name,
        deeds: [{ have: 0, need: 100, done: false }, { have: 0, need: 1, done: false }],
      },
      { player: 0, chapter: 1, route: 1, status: 'available' as const },
    ],
  };
  start({ views: [view] });
  await type('who do I give gold to for set foe against foe?{Enter}');
  await waitFor(() => expect(fetched).toHaveBeenCalledOnce());
  const body = JSON.parse(fetched.mock.calls[0]![1].body) as { facts: { id: string; text: string }[] };
  expect(body.facts.length).toBeLessThanOrEqual(20);
  const m = body.facts.find((f) => f.id === 'missions')?.text ?? '';
  expect(m).toContain('Set foe against foe');
  expect(m).toContain(`(in ${city.name})`);
  expect(m).toContain('0/100');
  expect(m).toContain('100 Gold still to go.');
  expect(m).toContain('Only an empire at War counts, while you are at Peace with both sides.');
  expect(m).toContain('Each team’s gifts back to yours count against what you give them.');
  expect(m).toContain('Eligible right now: Rome, Egypt.');
  expect(m).not.toContain('(0/1)');
  expect(m).toContain('Open missions: Win back Carthage');
  expect(fetched.mock.calls[0]![1].body).not.toMatch(/SECRET_ME|SECRET_ROME|SECRET_EGYPT/);

  // Deals off reports the real reason instead of "none"; an open subsidy mission warns gifts count only after beginning.
  const noDeals = { ...view, diplomacy: { ...view.diplomacy, deals: false } };
  const noDealsMission = (JSON.parse(requestFor({ view: noDeals, orders: [], errors: [], city }, 'set foe', [])) as { facts: { id: string; text: string }[] })
    .facts.find((f) => f.id === 'missions')!.text;
  expect(noDealsMission).toContain('Gifts to other teams are off in this game.');
  expect(noDealsMission).not.toContain('Eligible right now:');

  const openSubsidy = { ...view, missions: [{ player: 0, chapter: 1, route: 2, status: 'available' as const }] };
  const openText = (JSON.parse(requestFor({ view: openSubsidy, orders: [], errors: [], city }, 'set foe', [])) as { facts: { id: string; text: string }[] })
    .facts.find((f) => f.id === 'missions')!.text;
  expect(openText).toContain('Gifts count only after the mission begins.');
  expect(openText).not.toContain('Eligible right now:');

  // Even with missions + chat history + many named topics, facts never exceed the Worker's 20-fact limit.
  const c = { view, orders: [], errors: [], city };
  const past = [{ question: 'granaries spearmen archers walls', answer: 'ok', claude: true }];
  const parsed = JSON.parse(requestFor(c, 'granaries spearmen archers walls library market', past)) as { facts: { id: string }[] };
  expect(parsed.facts.length).toBeLessThanOrEqual(20);
  expect(parsed.facts.some((f) => f.id === 'missions')).toBe(true);
});

it('matches the mission card’s deed counts for treasury, growth, great deed totals, and current counts', () => {
  const base = viewFromFixture(citiesFixture(), 0), city = base.cities.find((c) => c.owner === base.me)!;
  const find = (pred: (m: NonNullable<ReturnType<typeof missionTree>>['missions'][number]) => boolean) =>
    FACTIONS.flatMap((f) => (missionTree(f)?.missions ?? []).filter(pred).map((m) => [f, m] as const))[0]!;

  const askMission = (faction: typeof FACTIONS[number], m: { chapter: number; route: number }, deeds: unknown[], gold = base.economy.gold) => {
    const view = {
      ...base,
      world_age: 6,
      economy: { ...base.economy, gold },
      players: base.players.map((p) => (p.id === base.me ? { ...p, faction } : p)),
      missions: [{ player: base.me, chapter: m.chapter, route: m.route, status: 'active' as const, city: city.id, city_name: city.name, deeds }],
    };
    useGame.setState({ ...useGame.getInitialState(), views: [view as never], seat: 0 });
    const parsed = JSON.parse(requestFor({ view: view as never, orders: [], errors: [], city }, 'my mission', [])) as { facts: { id: string; text: string }[] };
    return parsed.facts.find((f) => f.id === 'missions')!.text;
  };

  // Saving Gold (treasury): shows current treasury against total goal, not stale high-water mark.
  const [tf, tm] = find((m) => m.treasury !== undefined);
  const tDeeds = tm.deeds.map((_, i) => (i === tm.treasury ? { have: 300, need: 500, saved: -40, done: false } : { have: 0, need: 1, done: false }));
  const tText = askMission(tf, tm, tDeeds, 300);
  expect(tText).toContain('300 of 840 Gold');
  expect(tText).not.toContain('300/500');

  // City growth (grow + total): shows current and target population.
  const [gf, gm] = find((m) => m.grow !== undefined);
  const gDeeds = gm.deeds.map((_, i) => (i === gm.grow ? { have: 1, need: 4, done: false, total: [6, 9] } : { have: 0, need: 1, done: false }));
  expect(askMission(gf, gm, gDeeds)).toContain('6 of 9 population');

  // Great deed with total + garrison/turns with now: shows total count and "there now".
  const [df, dm] = find((m) => m.great_deed !== undefined);
  const dDeeds = dm.deeds.map((_, i) => (i === dm.great_deed
    ? { have: 0, need: 1, done: false, total: [1200, 2500] }
    : { have: 1, need: 4, done: false, now: [2, 4] }));
  const dText = askMission(df, dm, dDeeds);
  expect(dText).toContain('1,200/2,500');
  if (dm.deeds.length > 1) expect(dText).toContain('1/4 · 2/4 there now');
});

describe('the questions kept for the game’s record', () => {
  const recorded = { client: { kind: 'wasm', archive: () => '{"metadata":{"game_id":"web-1"}}' } as never };
  const kept = () => askedIn('web-1').map(({ ts, ...asked }) => { expect(Date.parse(ts)).toBeGreaterThan(0); return asked; });

  it('keeps a typed one with what became of it, without a player’s name, and a picked one by its id', async () => {
    const view = start(recorded), rival = view.players.find((p) => p.id !== view.me)!;
    rival.name = 'Joan Smith';
    reply({ answer: 'JOAN SMITH will not.', show: null, next: [] });
    await type('will joan ask joan SMITH for peace?{Enter}');
    await waitFor(() => expect(status()).toContain('JOAN SMITH will not.'));
    await type('how do I get gold?');
    await userEvent.click(screen.getByRole('option', { name: /^How do I get more Gold/ }));
    reply({ answer: null, show: null, next: [] });
    await type('who are you?{Enter}');
    await waitFor(() => expect(kept()).toHaveLength(3));
    reply({ error: 'busy' }, 503);
    await type('and now?{Enter}');
    await waitFor(() => expect(kept()).toHaveLength(4));
    expect(kept()).toEqual([
      { turn: view.turn, text: `will joan ask Player ${rival.id + 1} for peace?`, answer: 'claude', reply: `Player ${rival.id + 1} will not.` }, { turn: view.turn, id: 'gold' },
      { turn: view.turn, text: 'who are you?', answer: 'unknown' }, { turn: view.turn, text: 'and now?', answer: 'failed', reply: expect.stringContaining('Claude is busy') }]);
  });

  it('keeps no typed words without the yes that says so, and drops them when it is taken back', async () => {
    choose(null);
    start(recorded);
    await type('what is a granary?{Enter}');
    expect(kept()).toEqual([]);
    cleanup();
    choose(true);
    start(recorded);
    await type('what is a granary?{Enter}');
    expect(kept()).toMatchObject([{ text: 'what is a granary?', answer: 'card', reply: expect.stringContaining('Food') }]);
    act(() => useAskClaude.getState().allow(false));
    expect(kept()).toEqual([]);
    await type('how do my units heal?{Enter}');
    expect(kept().some((q) => 'text' in q)).toBe(false);
  });

  it.each([['is heard', true], ['is not heard yet', false]])('keeps no words begun while Claude was off when a yes elsewhere %s', async (_, known) => {
    choose(false);
    start(recorded);
    await type('what is a granary?');
    elsewhere('kept');
    if (known) heard('kept');
    await userEvent.click(screen.getAllByRole('option', { name: /^Granary/ })[0]!);
    expect(status()).toContain('granary');
    expect(kept()).toEqual([]);
    // Words begun after it are.
    await type('what is a library?');
    await userEvent.click(screen.getAllByRole('option', { name: /^Library/ })[0]!);
    expect(kept()).toMatchObject([{ text: 'what is a library?', answer: 'card' }]);
  });

  it('keeps an online host’s under the id of the record this tab uploads, and none of a guest’s', async () => {
    const id = vi.spyOn(hosting, 'hostedGameId').mockReturnValue(null);
    const online = { client: { kind: 'remote' } as never, net: {} as never };
    start(online);
    await type('why am I poor?{Enter}');
    await waitFor(() => expect(status()).toContain('Units with Siege.'));
    expect(localStorage.getItem('legatum.asked.v1')).toBeNull();
    id.mockReturnValue('web-1');
    await type('and now?{Enter}');
    await waitFor(() => expect(kept()).toMatchObject([{ text: 'and now?', answer: 'claude' }]));
    id.mockRestore();
  });

  it('keeps nothing if the yes was taken back while Claude was thinking', async () => {
    let answer = (_: Response) => {};
    fetched.mockImplementation(() => new Promise<Response>((r) => { answer = r; }));
    start(recorded);
    await type('why am I poor?{Enter}');
    act(() => { useAskClaude.getState().allow(false); useAskClaude.getState().allow(true); });
    await act(async () => answer(Response.json({ answer: 'Because.', show: null, next: [] })));
    expect(kept()).toEqual([]);
  });

  it('asks a player again whose yes was to questions that nobody kept', async () => {
    localStorage.setItem('legatum.askClaude', 'chat');
    act(() => { window.dispatchEvent(new StorageEvent('storage', { key: 'legatum.askClaude' })); });
    start(recorded);
    await type('why am I poor?{Enter}');
    expect(status()).toContain('In solo games and games you host, we may save your typed questions and answers to improve the game.');
    expect(fetched).not.toHaveBeenCalled();
    expect(kept()).toEqual([]);
  });

  it('counts the advisor’s link as a question, but not what he brings up himself', () => {
    const view = viewFromFixture(citiesFixture(), 0);
    useGame.setState({ ...useGame.getInitialState(), views: [view], seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false], ...recorded });
    const bar = (beside: { stage: 'audience'; moment: Suggestion } | null) => render(<CommandBar close={vi.fn()} ask="war" beside={beside} places={{ menu: openMenu, sidebar: vi.fn() }} />);
    bar({ stage: 'audience', moment: { id: 'moment:war:1', title: 'War', why: 'War.', steps: [], current: 0 } });
    expect(kept()).toEqual([]);
    cleanup();
    bar(null);
    expect(kept()).toEqual([{ turn: view.turn, id: 'war' }]);
  });
});
