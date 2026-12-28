// @vitest-environment happy-dom
import { act, StrictMode } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { TitleScreen } from './TitleScreen';
import { AUTOSAVE_KEY, currentCampaign, saveFile, useGame, type SaveFile } from '../store';
import { FixtureClient } from '../test/fixtureEngine';
import { coopVsAiSetup } from '../gameSetup';
import { IDBFactory } from 'fake-indexeddb';
import { RULES } from '../data';
import { loadFromFile } from '../platform/files';
import { listAutosaves, resetAutosaveStoreForTests, writeAutosave } from '../platform/autosaveStore';
import { refreshCloudSaves, resetAccountStateForTest, setAccountsUrlForTest, signOut } from '../platform/accounts';
import * as gameUpload from '../platform/gameUpload';

vi.mock('./TitleArt', () => ({ TitleArt: () => null }));
vi.mock('../platform/files', async (orig) => ({ ...(await orig<typeof import('../platform/files')>()), loadFromFile: vi.fn() }));
let root: Root;
const wait = (ms: number) => act(async () => { await new Promise((r) => setTimeout(r, ms)); });
const show = async (el: import('react').ReactElement) => { await act(async () => root.render(el)); await act(async () => { await new Promise((r) => setTimeout(r, 300)); }); };
const press = async (b: HTMLElement) => { await act(async () => b.click()); await wait(800); };
let host: HTMLDivElement;
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  localStorage.clear();
  resetAutosaveStoreForTests();
  vi.stubGlobal('indexedDB', new IDBFactory());
  useGame.setState(useGame.getInitialState(), true);
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => {
  act(() => root.unmount());
  host.remove();
  window.history.replaceState(null, '', '/');
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

it.each([['?playtest=astra', false], ['?playtest=other', true], ['', true]] as const)(
  'sets the hosted upload notice for %s based on the exact playtest value', async (query, visible) => {
    vi.spyOn(gameUpload, 'uploadsGames').mockReturnValue(true);
    window.history.replaceState(null, '', `/${query}`);
    await show(<TitleScreen />);
    expect(Boolean(host.querySelector('.title-upload-note'))).toBe(visible);
  },
);

async function twoHumanAutosave() {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  const save = saveFile(client, [client.view(0), client.view(1)]);
  localStorage.setItem(AUTOSAVE_KEY, JSON.stringify(save));
  return save;
}

it('a game with other players continues as an online host: Continue opens Multiplayer with that save ready', async () => {
  const save = await twoHumanAutosave();
  useGame.setState({ online: { relay: 'http://relay.test', build: 'test', rules_version: 0, protocol: 0 } });
  await show(<StrictMode><TitleScreen /></StrictMode>);
  const button = continueButton();
  expect(button.disabled).toBe(false);
  expect(button.classList.contains('primary')).toBe(true);
  expect(button.textContent).toContain('Ada & Bo');
  expect(button.textContent).toContain('host this save online');
  await press(button);
  expect(useGame.getState().screen).toBe('title');
  expect(useGame.getState().error).toBeNull();
  // The save is carried over: hosting it is the one primary action, with no file to pick again.
  const primary = host.querySelectorAll('.title-actions .primary');
  expect(primary).toHaveLength(1);
  expect(primary[0].textContent).toMatch(/^Host this save/);
  expect(primary[0].textContent).toContain(`Ada & Bo · Turn ${save.turn}`);
});

it('a game with other players cannot Continue in a build with no online play, and says why before it is pressed', async () => {
  await twoHumanAutosave();
  await show(<StrictMode><TitleScreen /></StrictMode>);
  const button = continueButton();
  expect(button.disabled).toBe(true);
  expect(button.textContent).toContain('This game has other players');
  // The reason is said once, under Multiplayer.
  expect(button.textContent).not.toContain('Online play is unavailable');
  expect([...host.querySelectorAll('button')].find((b) => b.textContent?.startsWith('Multiplayer'))!.textContent).toContain('Online play is unavailable');
  expect(host.querySelector('.title-actions .primary')?.textContent).toMatch(/^Single Player/);
});

it('keeps Single Player primary when there is no autosave', async () => {
  await show(<TitleScreen />);
  const button = [...host.querySelectorAll('button')].find((b) => b.textContent?.startsWith('Continue'))!;
  expect(button.disabled).toBe(true);
  expect(button.textContent).toContain('No autosave yet');
  expect(host.querySelector('.title-actions .primary')?.textContent).toMatch(/^Single Player/);
});

it('keeps Resume as the sole primary when a game is already open', async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  const views = [client.view(0), client.view(1)];
  localStorage.setItem(AUTOSAVE_KEY, JSON.stringify(saveFile(client, views)));
  useGame.setState({ client, views });
  await show(<TitleScreen />);
  expect(host.querySelectorAll('.title-actions .primary')).toHaveLength(1);
  expect(host.querySelector('.title-actions .primary')?.textContent).toMatch(/^Resume/);
});

it('after watching an AI game, the title still offers Continue for your own saved game', async () => {
  const mine = coopVsAiSetup('42', [{ name: 'Ada', faction: 'India' }]);
  await act(async () => useGame.getState().startGame(mine));
  await vi.waitFor(async () => expect(await listAutosaves()).toHaveLength(1));
  const kept = currentCampaign();
  await act(async () => useGame.getState().startGame({ ...mine, players: mine.players.map((p) => ({ ...p, is_human: false })) }));
  expect(useGame.getState().observer.active).toBe(true);
  // Load an earlier turn reads this id too: a watched game must not list your own game's turns.
  expect(currentCampaign()).not.toBe(kept);
  await show(<TitleScreen />);
  const buttons = [...host.querySelectorAll('button')].map((b) => b.textContent);
  expect(buttons.some((t) => t?.startsWith('Resume'))).toBe(true);
  expect(buttons.some((t) => t?.startsWith('Continue') && t.includes('India'))).toBe(true);
});

// Each test is its own game: the title screen remembers (per slot id) which saves would not open.
let game = '';
beforeEach(() => { game = `game-${Math.random()}`; });
const slot = (save: SaveFile, turn: number, text = JSON.stringify({ ...save, turn })) => writeAutosave({ campaign: game, turn, savedAt: new Date(Date.UTC(2026, 10, 22, 10, turn)).toISOString(), label: 'Ada & Bo', text });
const aSave = async () => {
  const client = new FixtureClient();
  await client.newGame(coopVsAiSetup('42', [{ name: 'Ada', faction: 'India' }]));
  return saveFile(client, [client.view(0)]);
};
const continueButton = () => [...host.querySelectorAll('button')].find((b) => b.textContent?.startsWith('Continue') || b.textContent?.startsWith('Saved game'))!;
const refusing = (save: SaveFile) => JSON.stringify({ ...save, game: JSON.stringify({ save_version: RULES.saveVersion, nothing: true }) });

it('lists the newest autosave from the browser database, not only the old localStorage slot', async () => {
  const save = await aSave();
  await slot(save, 1);
  await slot(save, 2);
  await show(<TitleScreen />);
  expect(continueButton().textContent).toContain('Turn 2');
  expect(continueButton().disabled).toBe(false);
});

it('offers the turn before when the newest save will not open, instead of a dead end', async () => {
  const save = await aSave();
  await slot(save, 1);
  await slot(save, 2, refusing({ ...save, turn: 2 }));
  await show(<TitleScreen />);
  expect(continueButton().textContent).toContain('Turn 2');
  await press(continueButton());
  expect(useGame.getState().screen).not.toBe('game');
  expect(continueButton().textContent).toContain('Turn 1');
  expect(continueButton().disabled).toBe(false);
  expect(continueButton().classList.contains('primary')).toBe(true);
  expect(host.querySelector('.title-notice')?.textContent).toBe('Your latest save (turn 2) could not be opened. Continue opens turn 1 instead.');
  await press(continueButton());
  expect(useGame.getState().screen).toBe('game');
});

it('skips a newest save that is damaged text, and says so', async () => {
  const save = await aSave();
  await slot(save, 1);
  await slot(save, 2, '{"format":"legatum-save"');
  await show(<TitleScreen />);
  expect(continueButton().textContent).toContain('Turn 1');
  expect(host.querySelector('.title-notice')?.textContent).toBe('Your latest save (turn 2) could not be opened. Continue opens turn 1 instead.');
});

it('with no earlier turn to fall back on, Continue is retitled and disabled and a new game is primary', async () => {
  const save = await aSave();
  await slot(save, 2, refusing({ ...save, turn: 2 }));
  await show(<TitleScreen />);
  await press(continueButton());
  expect(continueButton().textContent).toContain('Saved game (unreadable)');
  expect(continueButton().disabled).toBe(true);
  expect(host.querySelector('.title-actions .primary')?.textContent).toMatch(/^Single Player/);
});

it('Load Game asks before a chosen file replaces a saved game, and loads at once when none is saved', async () => {
  const save = await aSave();
  vi.mocked(loadFromFile).mockResolvedValue(JSON.stringify(save));
  const loadButton = () => [...host.querySelectorAll('button')].find((b) => b.textContent?.startsWith('Load Game'))!;
  const dialog = () => host.querySelector('[data-testid="replace-game"]');
  HTMLDialogElement.prototype.showModal = function showModal(this: HTMLDialogElement) { this.setAttribute('open', ''); };
  // Nothing saved: no question.
  await show(<TitleScreen />);
  await press(loadButton());
  expect(dialog()).toBeNull();
  expect(useGame.getState().screen).toBe('game');
  // A saved game: the question comes first and Go back changes nothing.
  act(() => root.unmount());
  useGame.setState(useGame.getInitialState(), true);
  root = createRoot(host);
  await slot(save, 3);
  await show(<TitleScreen />);
  await press(loadButton());
  expect(dialog()).not.toBeNull();
  expect(dialog()!.textContent).toContain('Loading this file replaces it');
  expect(useGame.getState().screen).not.toBe('game');
  const buttons = [...dialog()!.querySelectorAll('button')];
  await press(buttons.find((b) => b.textContent === 'Go back')!);
  expect(dialog()).toBeNull();
  expect(useGame.getState().screen).not.toBe('game');
  await press(loadButton());
  await press([...dialog()!.querySelectorAll('button')].find((b) => b.textContent === 'Load the file')!);
  expect(useGame.getState().screen).toBe('game');
});

it('Load Game opens a watched AI vs AI game without a question, and your own saved game stays', async () => {
  const save = await aSave();
  const setup = coopVsAiSetup('42', [{ name: 'Ada', faction: 'India' }]);
  const client = new FixtureClient();
  await client.newGame({ ...setup, players: setup.players.map((p) => ({ ...p, is_human: false })) });
  vi.mocked(loadFromFile).mockResolvedValue(JSON.stringify(saveFile(client, [client.view(0)])));
  await slot(save, 3);
  await show(<TitleScreen />);
  await press([...host.querySelectorAll('button')].find((b) => b.textContent?.startsWith('Load Game'))!);
  expect(host.querySelector('[data-testid="replace-game"]')).toBeNull();
  expect(useGame.getState()).toMatchObject({ screen: 'game', error: null, observer: { active: true } });
  expect((await listAutosaves()).map((r) => [r.campaign, r.turn])).toEqual([[game, 3]]);
  expect(currentCampaign()).not.toBe(game);
});

it('offers the same synced game after a failed download, then the local save after a second one', async () => {
  const client = new FixtureClient();
  await client.newGame(coopVsAiSetup('42', [{ name: 'Sam', faction: 'Rome' }]));
  const localSave = saveFile(client, [client.view(0)]);
  await writeAutosave({
    campaign: 'local-camp',
    turn: 1,
    savedAt: '2026-12-13T10:00:00.000Z',
    label: 'Sam',
    faction: 'Rome',
    text: JSON.stringify(localSave),
  });

  localStorage.setItem(
    'legatum.account.v1',
    JSON.stringify({ token: 'a'.repeat(64), account: { id: 'acc-1', email: 'sam@example.com' } }),
  );
  setAccountsUrlForTest('https://accounts.playlegatum.com');
  resetAccountStateForTest();
  const origFetch = globalThis.fetch;
  globalThis.fetch = vi.fn(async (input: RequestInfo | URL) => {
    const url = String(input);
    if (url.endsWith('/v1/saves')) {
      return new Response(
        JSON.stringify({
          saves: [
            // An older game whose turn reached the server last, so the server lists it first.
            { campaignId: 'late-camp', turn: 30, savedAt: '2026-12-13T09:00:00.000Z', label: 'Sam', faction: 'Egypt', rulesVersion: 148, sizeBytes: 512, updatedAt: 1797163300000 },
            {
              campaignId: 'cloud-camp',
              turn: 9,
              savedAt: '2026-12-13T12:00:00.000Z',
              label: 'Sam',
              faction: 'Athens',
              rulesVersion: 148,
              sizeBytes: 512,
              updatedAt: 1797163200000,
            },
          ],
        }),
        { status: 200 },
      );
    }
    return new Response('unavailable', { status: 503 });
  }) as unknown as typeof fetch;

  try {
    await show(<TitleScreen />);
    const cloudBtn = host.querySelector('[data-testid="continue-cloud"]') as HTMLButtonElement | null;
    expect(cloudBtn?.textContent).toContain('Turn 9 ');
    await press(cloudBtn!);

    // The message says to try again, so Continue still names the same game.
    expect(host.querySelector('[role="alert"]')?.textContent).toContain('try again');
    const again = host.querySelector('[data-testid="continue-cloud"]') as HTMLButtonElement;
    expect(again.textContent).toContain('Turn 9 ');
    expect(again.classList.contains('primary')).toBe(true);
    await press(again);

    // Failed twice: the local autosave is untouched and Continue opens it, never a different synced game.
    expect(host.querySelector('[role="alert"]')?.textContent).toContain('Continue opens this device\'s save');
    expect(host.querySelector('[role="alert"]')?.textContent).toContain('Could not download your synced game. Continue opens this device');
    expect(host.querySelector('[data-testid="continue-cloud"]')).toBeNull();
    const fallbackBtn = [...host.querySelectorAll('button')].find((b) => b.textContent?.startsWith('Continue'))!;
    expect(fallbackBtn.textContent).toContain('Rome');
    const localAfter = await listAutosaves();
    expect(localAfter.map((r) => r.campaign)).toEqual(['local-camp']);

    // Multiplayer and back starts afresh: no notice left over to contradict Continue.
    await act(async () => useGame.setState({ online: { relay: 'http://relay.test', build: 'test', rules_version: 0, protocol: 0 } }));
    const named = (name: string) => [...host.querySelectorAll('button')].find((b) => b.textContent?.startsWith(name))!;
    await press(named('Multiplayer'));
    expect(host.textContent).not.toContain('Could not download');
    await press(named('← Back'));
    expect(host.querySelector('[role="alert"]')).toBeNull();
    expect(host.querySelector('[data-testid="continue-cloud"]')?.classList.contains('primary')).toBe(true);
  } finally {
    globalThis.fetch = origFetch;
    setAccountsUrlForTest(null);
    resetAccountStateForTest();
  }
});

it('says an expired sign-in signed you out, and offers the same synced game after signing in again', async () => {
  const signIn = () => {
    localStorage.setItem('legatum.account.v1', JSON.stringify({ token: 'a'.repeat(64), account: { id: 'acc-1', email: 'sam@example.com' } }));
    resetAccountStateForTest();
  };
  setAccountsUrlForTest('https://accounts.playlegatum.com');
  signIn();
  vi.stubGlobal('fetch', vi.fn(async (input: RequestInfo | URL) => (String(input).endsWith('/v1/saves')
    ? Response.json({ saves: [{ campaignId: 'expired-camp', turn: 9, savedAt: '2026-12-13T12:00:00.000Z', label: 'Sam', faction: 'Athens', rulesVersion: 148, sizeBytes: 512, updatedAt: 1797163200000 }] })
    : new Response('expired', { status: 401 }))));
  try {
    await show(<TitleScreen />);
    const cloud = () => host.querySelector('[data-testid="continue-cloud"]') as HTMLButtonElement | null;
    await press(cloud()!);
    expect(host.querySelector('[role="alert"]')?.textContent).toBe('You were signed out. Sign in again to open your synced games.');
    expect(cloud()).toBeNull();
    // With no save on this device, signing in is the way on.
    expect(document.activeElement).toBe(host.querySelector('[data-testid="title-account-btn"]'));
    act(signIn);
    await wait(50);
    expect(host.querySelector('[role="alert"]')).toBeNull();
    expect(cloud()?.textContent).toContain('Turn 9 ');
  } finally {
    setAccountsUrlForTest(null);
    resetAccountStateForTest();
  }
});

it('a synced game still loading says nothing after Sign out, and a failed one gives Continue the focus back', async () => {
  const signIn = () => {
    localStorage.setItem('legatum.account.v1', JSON.stringify({ token: 'a'.repeat(64), account: { id: 'acc-1', email: 'sam@example.com' } }));
    resetAccountStateForTest();
  };
  setAccountsUrlForTest('https://accounts.playlegatum.com');
  signIn();
  let answer!: (r: Response) => void;
  vi.stubGlobal('fetch', vi.fn((input: RequestInfo | URL) => (
    String(input).endsWith('/v1/saves') ? Promise.resolve(Response.json({ saves: [{ campaignId: 'slow-camp', turn: 9, savedAt: '2026-12-13T12:00:00.000Z', label: 'Sam', faction: 'Athens', rulesVersion: 148, sizeBytes: 512, updatedAt: 1797163200000 }] }))
      : String(input).endsWith('/sign-out') ? Promise.resolve(Response.json({ ok: true })) : new Promise<Response>((r) => { answer = r; }))));
  try {
    await show(<TitleScreen />);
    const cloud = () => host.querySelector('[data-testid="continue-cloud"]') as HTMLButtonElement;
    await press(cloud());
    // A browser drops the focus of a button that is disabled. happy-dom does not, but never focuses a pressed one either.
    expect(document.activeElement).toBe(document.body);
    await act(async () => answer(new Response('unavailable', { status: 503 })));
    await wait(50);
    expect(host.querySelector('[role="alert"]')?.textContent).toContain('try again');
    expect(document.activeElement).toBe(cloud());

    // Signed out and in again before the download ends: nothing failed, and the game is still offered.
    await press(cloud());
    await act(async () => { await signOut(); });
    act(signIn);
    await wait(50);
    await act(async () => answer(new Response('late', { status: 503 })));
    await wait(50);
    expect(host.querySelector('[role="alert"]')).toBeNull();
    expect(cloud().disabled).toBe(false);

    // Signed out after a failed download: no synced game is left to try again.
    await press(cloud());
    await act(async () => answer(new Response('unavailable', { status: 503 })));
    await wait(50);
    expect(host.querySelector('[role="alert"]')?.textContent).toContain('try again');
    await act(async () => { await signOut(); });
    await wait(50);
    expect(cloud()).toBeNull();
    expect(host.querySelector('[role="alert"]')).toBeNull();

    act(signIn);
    await wait(50);
    await press(cloud());
    await act(async () => { await signOut(); });
    await act(async () => answer(new Response('expired', { status: 401 })));
    await wait(50);
    expect(cloud()).toBeNull();
    expect(host.querySelector('[role="alert"]')).toBeNull();
  } finally {
    setAccountsUrlForTest(null);
    resetAccountStateForTest();
  }
});

describe('a synced game whose download ends late', () => {
  let answer: (r: Response) => void;
  let expired: boolean;
  beforeEach(() => {
    expired = false;
    localStorage.setItem('legatum.account.v1', JSON.stringify({ token: 'a'.repeat(64), account: { id: 'acc-1', email: 'sam@example.com' } }));
    setAccountsUrlForTest('https://accounts.playlegatum.com');
    resetAccountStateForTest();
    vi.stubGlobal('fetch', vi.fn((input: RequestInfo | URL) => (
      !String(input).endsWith('/v1/saves') ? new Promise<Response>((r) => { answer = r; })
        : Promise.resolve(expired ? new Response('expired', { status: 401 })
          : Response.json({ saves: [{ campaignId: 'late-end', turn: 9, savedAt: '2026-12-13T12:00:00.000Z', label: 'Sam', faction: 'Rome', rulesVersion: 148, sizeBytes: 512, updatedAt: 1797163200000 }] })))));
  });
  afterEach(() => {
    setAccountsUrlForTest(null);
    resetAccountStateForTest();
  });
  const cloud = () => host.querySelector('[data-testid="continue-cloud"]') as HTMLButtonElement | null;
  const named = (name: string) => [...host.querySelectorAll('button')].find((b) => b.textContent?.startsWith(name))!;
  const alert = () => host.querySelector('[role="alert"]')?.textContent;
  const end = async (r: Response) => { await act(async () => answer(r)); await wait(50); };
  // The app shows the title only while the screen is the title.
  function Title() { return useGame((s) => s.screen) === 'title' ? <TitleScreen /> : null; }

  it.each(['a game', 'an error'])('does nothing once the player has gone to the new game setup (%s)', async (ends) => {
    const client = new FixtureClient();
    await client.newGame(coopVsAiSetup('42', [{ name: 'Sam', faction: 'Rome' }]));
    const text = JSON.stringify(saveFile(client, [client.view(0)]));
    await show(<StrictMode><Title /></StrictMode>);
    await press(cloud()!);
    await press(named('Single Player'));
    expect(useGame.getState().screen).toBe('setup');
    await end(ends === 'a game' ? new Response(text) : new Response('unavailable', { status: 503 }));
    expect(useGame.getState().screen).toBe('setup');
    expect(useGame.getState().error).toBeNull();
  });

  it.each([['How to Play', 'a game'], ['Settings', 'a game'], ['Load Game', 'a game'], ['How to Play', 'an error']])(
    'does nothing once the player has pressed %s, and Continue is ready again (%s)', async (door, ends) => {
      vi.mocked(loadFromFile).mockResolvedValue(null);
      const client = new FixtureClient();
      await client.newGame(coopVsAiSetup('42', [{ name: 'Sam', faction: 'Rome' }]));
      await show(<StrictMode><Title /></StrictMode>);
      await press(cloud()!);
      expect(cloud()!.disabled).toBe(true);
      await press(named(door));
      expect(cloud()!.disabled).toBe(false);
      await end(ends === 'a game' ? new Response(JSON.stringify(saveFile(client, [client.view(0)]))) : new Response('unavailable', { status: 503 }));
      expect(useGame.getState().screen).toBe('title');
      expect(alert()).toBeUndefined();
      // Asked for again, it opens.
      await press(cloud()!);
      await end(new Response(JSON.stringify(saveFile(client, [client.view(0)]))));
      expect(useGame.getState().screen).toBe('game');
    },
  );

  it('still opens for a player who waits', async () => {
    const client = new FixtureClient();
    await client.newGame(coopVsAiSetup('42', [{ name: 'Sam', faction: 'Rome' }]));
    await show(<StrictMode><Title /></StrictMode>);
    await press(cloud()!);
    await end(new Response(JSON.stringify(saveFile(client, [client.view(0)]))));
    expect(useGame.getState().screen).toBe('game');
  });

  it('says you were signed out when the sign-in expires after a failed download', async () => {
    await show(<TitleScreen />);
    await press(cloud()!);
    await end(new Response('unavailable', { status: 503 }));
    expect(alert()).toContain('try again');
    expired = true;
    await act(async () => { await refreshCloudSaves(); });
    await wait(50);
    expect(cloud()).toBeNull();
    expect(alert()).toBe('You were signed out. Sign in again to open your synced games.');
  });

  it('gives Single Player the focus when the game cannot be read and nothing else can be continued', async () => {
    await show(<TitleScreen />);
    await press(cloud()!);
    await end(new Response('not a save'));
    expect(alert()).toBe('Your synced game could not be read. Try the device you last played it on.');
    expect(document.activeElement).toBe(named('Single Player'));
  });
});

it.each([
  ['a failed download keeps the same synced game when this device has no save', new Response('unavailable', { status: 503 }), 'Turn 9 ', false],
  ['a failed download keeps the same synced game when this device has only an older version\'s save', new Response('unavailable', { status: 503 }), 'Turn 9 ', true],
  ['a synced save that cannot be read gives way to the next synced game', new Response('not a save'), 'Turn 30 ', false],
])('%s', async (_name, download, offered, olderSave) => {
  if (olderSave) {
    const client = new FixtureClient();
    await client.newGame(coopVsAiSetup('42', [{ name: 'Sam', faction: 'Rome' }]));
    const save = saveFile(client, [client.view(0)]);
    const game = JSON.stringify({ ...JSON.parse(save.game), save_version: 1 });
    await writeAutosave({ campaign: 'older-rules', turn: 1, savedAt: '2026-12-13T08:00:00.000Z', label: 'Sam', faction: 'Rome', text: JSON.stringify({ ...save, game }) });
  }
  localStorage.setItem('legatum.account.v1', JSON.stringify({ token: 'a'.repeat(64), account: { id: 'acc-1', email: 'sam@example.com' } }));
  setAccountsUrlForTest('https://accounts.playlegatum.com');
  resetAccountStateForTest();
  const save = { label: 'Sam', rulesVersion: 148, sizeBytes: 512 };
  vi.stubGlobal('fetch', vi.fn(async (input: RequestInfo | URL) => (String(input).endsWith('/v1/saves')
    ? Response.json({ saves: [
        { ...save, campaignId: 'older', turn: 30, savedAt: '2026-12-13T09:00:00.000Z', faction: 'Egypt', updatedAt: 1797163300000 },
        { ...save, campaignId: `newer-${offered}-${olderSave}`, turn: 9, savedAt: '2026-12-13T12:00:00.000Z', faction: 'Athens', updatedAt: 1797163200000 },
      ] })
    : download.clone())));
  try {
    await show(<TitleScreen />);
    const cloud = () => host.querySelector('[data-testid="continue-cloud"]') as HTMLButtonElement;
    for (let i = 0; i < 3; i++) if (i === 0 || download.status === 503) await press(cloud());
    expect(cloud().textContent).toContain(offered);
    if (download.status === 503) expect(host.querySelector('[role="alert"]')?.textContent).toContain('try again');
    // The older save really is on this device, and really cannot be continued.
    if (olderSave) {
      act(() => localStorage.removeItem('legatum.account.v1'));
      resetAccountStateForTest();
      await wait(50);
      expect(host.textContent).toContain('Saved game (older version)');
    }
  } finally {
    setAccountsUrlForTest(null);
    resetAccountStateForTest();
  }
});

it.each([
  ['Settings', '.title-settings button', false],
  ['Sign in', '.title-account-trigger', false],
  ["A phone's Settings", '.title-gear', true],
])(
  '%s takes the focus before its window opens, so closing the window gives it back', async (_name, selector, phone) => {
    setAccountsUrlForTest('https://accounts.playlegatum.com');
    await show(<TitleScreen phone={phone} />);
    // Neither Safari nor happy-dom focuses a clicked button. The dialog's own fields come second: a browser can't focus
    // them until it is open, though happy-dom can.
    const focused: (EventTarget | null)[] = [];
    host.addEventListener('focusin', (e) => focused.push(e.target));
    const button = host.querySelector<HTMLButtonElement>(selector)!;
    await press(button);
    expect(host.querySelector('dialog')).toBeTruthy();
    expect(focused[0]).toBe(button);
    resetAccountStateForTest();
    setAccountsUrlForTest(null);
  },
);
