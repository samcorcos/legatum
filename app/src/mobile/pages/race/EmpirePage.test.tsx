// @vitest-environment happy-dom
// The phone's empire page and offer sheet (02-spec.md, section 11) on a fixture game with deals: Give Gold in place with
// its forecast and its queued line's own Cancel; Make a deal opens the deal table; an offer awaiting your answer is a
// bordered row whose Answer opens the sheet, and Accept queues the answer. Back from the empire returns to the race.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { FixtureClient, meetAll, connectForTrade } from '../../../test/fixtureEngine';
import { useGame } from '../../../store';
import type { PeaceProposal } from '../../../types';
import { PeaceTalksLayer, RaceLayer } from './RaceLayer';

let container: HTMLDivElement, root: Root;
async function start(proposals: PeaceProposal[] = []) {
  const client = new FixtureClient();
  const setup = await client.standardSetup('700040', 'India', 'Byzantium', 'Ada', 'Bo');
  setup.deals = true;
  await client.newGame(setup);
  const s = client.debugState();
  meetAll(s);
  connectForTrade(s);
  s.diplomacy!.proposals = proposals;
  for (const p of s.players) p.gold = 120;
  const view = client.view(0);
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0, vpExpanded: true, diplomacyOpen: true, diplomacyTeam: 1 });
  act(() => root.render(<RaceLayer view={view} />));
  return view;
}
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  container = document.body.appendChild(document.createElement('div')); root = createRoot(container);
  useGame.setState(useGame.getInitialState(), true);
});
afterEach(() => { act(() => root.unmount()); container.remove(); vi.unstubAllGlobals(); });
const $ = <T extends HTMLElement = HTMLButtonElement>(id: string) => document.querySelector<T>(`[data-testid="${id}"]`);
const orders = () => useGame.getState().orders[0];

it('separates agreed terms from current deliveries when a road is cut', async () => {
  const view = await start();
  const rival = view.players.find((p) => p.team === 1)!.id;
  // The known road looks open, but the view says the running deal's is cut (#3695).
  const diplomacy = { ...view.diplomacy, commercial_partners: [rival], blocked_partners: [rival],
    gpt_deals: [{ from: rival, to: view.me, gold_per_turn: 3, turns_left: 7 }],
    resource_deals: [{ from: view.me, to: rival, amount: 2, resource: 'Iron' as const, turns_left: 1 }],
  };
  act(() => root.render(<RaceLayer view={{ ...view, diplomacy }} />));
  expect($('trade-road-missing')?.textContent).toMatch(/^The road to .+ is blocked\. Deliveries and payments pause until a road is open\.$/);
  expect($('active-gpt-deal')?.textContent).toBe('They agreed to send 3 Gold a turn (7 turns left).');
  expect($('active-resource-deal')?.textContent).toBe('You agreed to send 2 Iron (1 turn left).');
  // The other way: the deal passes by a road never seen, so nothing pauses; only a new deal has no known road.
  act(() => root.render(<RaceLayer view={{ ...view, diplomacy: { ...diplomacy, commercial_partners: [], blocked_partners: [] } }} />));
  expect($('trade-road-missing')?.textContent).toMatch(/^No known road for a new deal\./);
  expect($('trade-road-missing')?.textContent).not.toContain('pause');
});

it('Give Gold opens in place, forecasts what you keep, queues the gift with its own Cancel', async () => {
  const view = await start();
  const leader = view.players.find((p) => p.team === 1)!.id;
  expect($('empire-page')).toBeTruthy();
  // The race stays under the empire's page, so back returns to it.
  expect($('race-page')).toBeTruthy();
  act(() => $('give-gold-open')!.click());
  expect($('gift-forecast')!.textContent).toContain('You keep 70 Gold.');
  act(() => $('give-gold')!.click());
  expect(orders()).toEqual([{ type: 'GiveGold', to: leader, amount: 50 }]);
  const queued = $('gift-queued')!;
  expect(queued.textContent).toContain('Gift of 50 Gold');
  act(() => queued.querySelector('button')!.click());
  expect(orders()).toEqual([]);
});

it('a declined Alliance says why under the answer, with the score folded behind How they decided', async () => {
  const view = await start();
  const proposal: PeaceProposal = { id: 7, kind: 'Alliance', from: 0, to: 1, proposer: 0, created_turn: view.turn, respond_by: view.turn + 2, relation_version: 0,
    explanation: { score: -45, reasons: ['Base score: -10', 'Wars we give up: -35', 'Final score -45; accept at zero or higher'] } };
  act(() => useGame.setState({ reportHistory: [{ turn: view.turn, hash: '', lines: [[]], events: [[{ type: 'ProposalRejected', proposal, effective_turn: view.turn }]] }] }));
  expect($('offer-outcome')!.innerHTML).toBe(`Declined your Alliance offer · turn&nbsp;${view.turn}<br>They want to stay free to attack you.`);
  const score = $<HTMLDetailsElement>('offer-score')!;
  expect(score.open).toBe(false);
  expect(score.querySelector('summary')!.getAttribute('aria-label')).toMatch(new RegExp(`^How they decided: .+, turn ${view.turn}$`));
  expect([...score.querySelectorAll('.bd-row')].map((r) => [...r.children].map((c) => c.textContent))).toEqual([
    ['Starting score', '−10'], ['Giving up attacks on you', '−35'], ['Total', '−45']]);
  expect(score.querySelector('p')!.textContent).toBe('They accept at 0 or more.');
});

it('names the empire beside the back control once its title has scrolled away', async () => {
  await start();
  const title = document.querySelector<HTMLElement>('.m-ep-title h1')!, bar = $('empire-bar')!;
  expect(bar.textContent).toBe(title.textContent);
  const body = document.querySelector('.m-ep-body')!;
  const scrollTitleTo = (y: number, scrolled = 50) => act(() => {
    body.scrollTop = scrolled;
    title.getBoundingClientRect = () => ({ top: y }) as DOMRect;
    bar.getBoundingClientRect = () => ({ bottom: 60 }) as DOMRect;
    body.dispatchEvent(new Event('scroll'));
  });
  scrollTitleTo(40);
  expect(bar.classList.contains('on')).toBe(true);
  scrollTitleTo(120);
  expect(bar.classList.contains('on')).toBe(false);
  // At the top the painting always shows, even where a notch or a two-line name starts the title that high.
  scrollTitleTo(40, 0);
  expect(bar.classList.contains('on')).toBe(false);
});

it('a much larger army reads red with how many times yours it is, rounded down', async () => {
  const view = await start();
  const armies = (mine: number, theirs: number) => {
    const next = { ...view, players: view.players.map((p) => ({ ...p, army: p.id === view.me ? mine : p.team === view.team ? 0 : theirs })) };
    act(() => { useGame.setState({ views: [next] }); root.render(<RaceLayer view={next} />); });
    const li = document.querySelector('.m-ep-figs [aria-label^="Army points"]')!;
    return [li.classList.contains('strong'), li.querySelector('small')!.textContent, li.getAttribute('aria-label')];
  };
  expect(armies(113, 628)).toEqual([true, '5.5× yours', 'Army points 628: 5.5 times yours']);
  expect(armies(100, 150)).toEqual([true, '1.5× yours', 'Army points 150: 1.5 times yours']);
  expect(armies(100, 1000)).toEqual([true, '10× yours', 'Army points 1,000: 10 times yours']);
  expect(armies(10, 999)).toEqual([true, '99× yours', 'Army points 999: 99 times yours']);
  expect(armies(1, 100)).toEqual([true, '100+× yours', 'Army points 100: 100 times yours']);
  expect(armies(1, 10600)).toEqual([true, '100+× yours', 'Army points 10,600: 10,600 times yours']);
  expect(armies(100, 149)).toEqual([false, 'Army points', 'Army points 149']);
  expect(armies(0, 40)).toEqual([true, 'Army points', 'Army points 40']);
});

it('Make a deal opens the deal table; back returns to the race', async () => {
  await start();
  const deal = $('make-deal')!;
  expect(deal.disabled).toBe(false);
  expect(deal.classList.contains('pri')).toBe(true);
  act(() => deal.click());
  expect(useGame.getState().diplomacyTakeover).toMatchObject({ mode: 'deal', team: 1 });
  act(() => $('empire-back')!.click());
  expect(useGame.getState().diplomacyOpen).toBe(false);
  expect(useGame.getState().vpExpanded).toBe(true);
});

it('an offer waiting is a bordered row; Answer opens the sheet; Accept queues the answer', async () => {
  const offer: PeaceProposal = { id: 7, kind: 'OpenBorders', from: 1, to: 0, proposer: 1, created_turn: 1, respond_by: 3, relation_version: 0, gold: 0 };
  await start([offer]);
  expect($('empire-offer')!.textContent).toContain('offers Open Borders');
  // Answering is the one filled action while the offer waits; Make a deal steps back.
  expect($('make-deal')!.classList.contains('pri')).toBe(false);
  act(() => $('empire-answer')!.click());
  const sheet = $('offer-sheet')!;
  expect(sheet.querySelector('h2')!.textContent).toMatch(/Open Borders/);
  expect(sheet.querySelectorAll('.m-btn.pri')).toHaveLength(1);
  // Each side's right to enter is said once, in the terms.
  expect([...sheet.querySelectorAll('.m-offer-terms li')].map((li) => li.textContent)).toEqual(['+Gain: Your units may enter their land', '·Their units may enter yours. Either side can close the borders for free']);
  expect(sheet.querySelector('.m-offer-def')).toBeNull();
  expect([...sheet.querySelectorAll('.m-offer-foot button')].map((b) => b.textContent)).toEqual(['Decline', 'Counter-offer', 'Accept']);
  act(() => $('offer-accept')!.click());
  expect(orders()).toContainEqual(expect.objectContaining({ type: 'RespondToProposal', proposal: 7, accept: true }));
  // Answered quietly: no notice over the page, and the offer's row becomes the queued answer with its own Cancel.
  expect(useGame.getState().notice).toBeFalsy();
  expect($('empire-offer')).toBeNull();
  const line = $('empire-answered')!;
  expect(line.textContent).toMatch(/^Accept Open Borders: when you end the turn/);
  act(() => line.querySelector<HTMLButtonElement>('button')!.click());
  expect(orders()).toEqual([]);
  expect($('empire-offer')).toBeTruthy();
});

it('peace talks: an incoming Peace offer opens once as the full-screen plate; Accept queues the answer', async () => {
  const offer: PeaceProposal = { id: 9, kind: 'Peace', from: 1, to: 0, proposer: 1, created_turn: 1, respond_by: 3, relation_version: 0, gold: 0 };
  const client = new FixtureClient();
  const setup = await client.standardSetup('700040', 'India', 'Byzantium', 'Ada', 'Bo');
  setup.deals = true;
  await client.newGame(setup);
  const s = client.debugState();
  meetAll(s);
  connectForTrade(s);
  s.diplomacy!.relations = s.diplomacy!.relations.map((r) => ({ ...r, state: 'War', war_id: 1, declarers: [1], effective_turn: 1, guarantee_until: 0, version: 0 }));
  s.diplomacy!.next_war_id = 2;
  s.diplomacy!.proposals = [offer];
  const view = client.view(0);
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0 });
  act(() => root.render(<PeaceTalksLayer view={view} storyHolds={false} />));
  const plate = $('peace-plate')!;
  expect(plate).toBeTruthy();
  expect(plate.querySelector('.m-war-kicker')!.textContent).toBe('At War since turn 1');
  expect(plate.textContent).toContain('Ends only your war with');
  expect(plate.querySelectorAll('.m-btn.pri:not(:disabled)')).toHaveLength(1);
  act(() => $('peace-accept')!.click());
  expect(orders()).toContainEqual(expect.objectContaining({ type: 'RespondToProposal', proposal: 9, accept: true }));
  expect($('peace-plate')).toBeNull();
});

it('Make a deal opens the phone deal table: a chip per agreement, Gold on your side with a stepper, Offer deal queues it', async () => {
  const view = await start();
  act(() => $('make-deal')!.click());
  act(() => root.render(<RaceLayer view={view} />));
  const page = $('deal-page')!;
  expect(page).toBeTruthy();
  // The deal table is the shell's own page, over the empire's.
  expect(page.querySelector('h1')!.textContent).toMatch(/^Deal with /);
  const kind = useGame.getState().diplomacyTakeover;
  expect(kind).toMatchObject({ mode: 'deal' });
  const open = [...page.querySelectorAll<HTMLButtonElement>('[data-testid^="deal-kind-"]')].find((b) => !b.disabled)!;
  act(() => open.click());
  expect(open.getAttribute('aria-pressed')).toBe('true');
  act(() => $('deal-you-give-add-gold')!.click());
  expect($('deal-amount')!.textContent).toBe('50');
  act(() => page.querySelector<HTMLButtonElement>('[data-testid="deal-you-give"] [aria-label="10 more"]')!.click());
  expect($('deal-amount')!.textContent).toBe('60');
  expect($('deal-forecast')!.textContent).toContain('You pay 60 Gold when they accept.');
  // The forecast sits under its term, not in the dock; the dock says when it starts, above the buttons.
  expect($('deal-forecast')!.closest('[data-testid="deal-term"]')).not.toBeNull();
  const when = page.querySelector('.m-dl-when')!;
  expect(when.textContent).toMatch(/^If accepted, can start on turn \d+\.$/);
  expect(when.nextElementSibling!.classList.contains('m-vr-dock-row')).toBe(true);
  expect(page.querySelector('#deal-hint')!.textContent).toMatch(/Sent when you end the turn; .+ answer within 3 turns\. If they accept, it can start on turn \d+\.$/);
  const offer = $('deal-propose')!;
  if (!offer.disabled) {
    act(() => offer.click());
    expect(orders()).toContainEqual(expect.objectContaining({ type: 'ProposeTreaty', to: 1, gold: 60 }));
    expect(useGame.getState().diplomacyTakeover).toBeNull();
  }
});

it('the deal dock follows their answer: What would it take? only when they want more, a doomed offer quiet with its reason', async () => {
  const base = await start();
  let price: { acceptable: boolean; gold: number; affordable: boolean; reason?: string } = { acceptable: true, gold: 40, affordable: true };
  const client = useGame.getState().client!;
  const stub = Object.assign(Object.create(Object.getPrototypeOf(client)), client, { suggestDealGold: () => price });
  const show = (inca: number | null = null) => {
    const view = { ...base, players: base.players.map((p) => ({ ...p, is_human: p.team === 0, faction: p.team === inca ? 'Inca' as const : p.faction })) };
    act(() => { useGame.setState({ client: stub, views: [view], diplomacyTakeover: { mode: 'deal', team: 1, kind: 'OpenBorders' } }); root.render(<RaceLayer view={view} />); });
  };
  const verdict = () => $('deal-verdict')!.textContent;
  const buttons = () => [...document.querySelectorAll('.m-dl-dock .m-vr-dock-row button')].map((b) => `${b.textContent}${b.classList.contains('pri') ? ' (filled)' : ''}`);
  const hint = () => document.getElementById($('deal-propose')!.getAttribute('aria-describedby')!)!.textContent;
  show();
  expect(verdict()).toContain('want more.');
  // More than you have to give: no start, and the hint is the reason alone.
  act(() => $('deal-you-give-add-gold')!.click());
  for (let i = 0; i < 10; i++) act(() => document.querySelector<HTMLButtonElement>('[data-testid="deal-you-give"] [aria-label="10 more"]')!.click());
  expect($('deal-propose')!.disabled).toBe(true);
  expect(document.querySelector('.m-dl-when')).toBeNull();
  expect(hint()).toBe('You have 120 Gold, so offer at most 120.');
  act(() => document.querySelector<HTMLButtonElement>('[data-testid="deal-you-give"] .m-dl-remove')!.click());
  expect(buttons()).toEqual(['Offer deal', 'What would it take? (filled)']);
  act(() => $('deal-suggest')!.click());
  expect(verdict()).toContain('would accept these terms now.');
  // Offer deal is under the finger now: a double tap queues nothing, and focus is on it.
  expect(document.activeElement).toBe($('deal-propose'));
  act(() => $('deal-propose')!.click());
  expect(orders()).toEqual([]);
  expect(buttons()).toEqual(['Offer deal (filled)']);
  // More than they ask, or Gold they would pay you: a quiet Use their price beside it sets their price.
  price = { acceptable: true, gold: 30, affordable: true }; show();
  expect(buttons()).toEqual(['Use their price', 'Offer deal (filled)']);
  act(() => $('deal-use-price')!.click());
  expect($('deal-amount')!.textContent).toBe('30');
  expect(document.activeElement).toBe($('deal-propose'));
  expect(buttons()).toEqual(['Offer deal (filled)']);
  price = { acceptable: true, gold: -20, affordable: true }; show();
  act(() => $('deal-use-price')!.click());
  expect(document.querySelector('[data-testid="deal-they-give"] [data-testid="deal-amount"]')!.textContent).toBe('20');
  expect(buttons()).toEqual(['Offer deal (filled)']);
  act(() => document.querySelector<HTMLButtonElement>('[data-testid="deal-they-give"] .m-dl-remove')!.click());
  // More Gold than you have, a refusal, and Gold that can't change hands: quiet, and the hint leads with the reason.
  // Their price is out of reach: no button to it, even when the offer is higher still.
  act(() => $('deal-you-give-add-gold')!.click());
  for (let i = 0; i < 12; i++) act(() => document.querySelector<HTMLButtonElement>('[data-testid="deal-you-give"] [aria-label="10 more"]')!.click());
  price = { acceptable: true, gold: 160, affordable: true }; show();
  expect(buttons()).toEqual(['Offer deal']);
  act(() => document.querySelector<HTMLButtonElement>('[data-testid="deal-you-give"] .m-dl-remove')!.click());
  price = { acceptable: true, gold: 500, affordable: true }; show();
  expect(verdict()).toMatch(/ want 500 Gold from you; you have 120\.$/);
  expect(buttons()).toEqual(['Offer deal']);
  expect(hint()!.startsWith(verdict()!)).toBe(true);
  expect(document.querySelector('.m-dl-when')).toBeNull();
  price = { acceptable: false, gold: 0, affordable: false, reason: 'You lead the victory race.' }; show();
  expect(buttons()).toEqual(['Offer deal']);
  expect(hint()).toContain('You lead the victory race. Sent when you end the turn;');
  price = { acceptable: true, gold: 40, affordable: true };
  act(() => useGame.setState({ diplomacyTakeover: null }));
  show(1);
  expect(verdict()).toBe('They want Gold for these terms, but you can’t give Gold to the Inca.');
  expect(buttons()).toEqual(['Offer deal']);
  show(0);
  expect(verdict()).toBe('They want Gold for these terms, but you use no Gold.');
  expect(buttons()).toEqual(['Offer deal']);
});

it('Declare War is last on the page and opens the full-screen war plate: Keep the Peace has focus, the red button declares', async () => {
  const view = await start();
  act(() => $('give-gold-open')!.click());
  expect($('give-gold')).toBeTruthy();
  const war = $('empire-declare-war')!;
  expect(war.closest('[data-testid="empire-war"]')!.nextElementSibling?.getAttribute('data-testid')).toBe('empire-where');
  act(() => war.click());
  act(() => root.render(<RaceLayer view={view} />));
  const plate = $('war-plate')!;
  expect(plate.querySelector('h1')!.textContent).toMatch(/^Declare War on .+\?$/);
  expect(document.activeElement).toBe($('war-keep'));
  // One filled button, the red one; Keep the Peace comes first.
  expect(plate.querySelectorAll('.m-btn.pri')).toHaveLength(1);
  expect(plate.querySelector('.m-btn.pri')!.classList.contains('m-war-go')).toBe(true);
  act(() => $('war-declare')!.click());
  expect(orders()).toContainEqual(expect.objectContaining({ type: 'DeclareWar', against: 1 }));
  expect(useGame.getState().diplomacyTakeover).toBeNull();
  // Back on the empire's page, the open Give Gold panel has been put away: no filled gift beside a queued War.
  act(() => root.render(<RaceLayer view={view} />));
  expect($('give-gold')).toBeNull();
  expect($('give-gold-open')!.getAttribute('aria-expanded')).toBe('false');
});

it('keeps an empire you have not met unnamed on the war plate (#2805)', async () => {
  const met = await start();
  const view = { ...met, diplomacy: { ...met.diplomacy, met: [] } };
  act(() => useGame.setState({ views: [view], diplomacyOpen: false, diplomacyTeam: null, vpExpanded: false, diplomacyTakeover: { mode: 'war', team: 1 } }));
  // Mid-sentence, a people takes "the" (#2883).
  act(() => root.render(<RaceLayer view={{ ...met, players: met.players.map((p) => (p.team === 1 ? { ...p, faction: 'Inca' as const } : p)) }} />));
  expect($('war-plate')!.querySelector('h1')!.textContent).toBe('Declare War on the Inca?');
  act(() => root.render(<RaceLayer view={view} />));
  const plate = $('war-plate')!;
  expect(plate.querySelector('h1')!.textContent).toBe('Declare War on an unknown empire?');
  expect(plate.getAttribute('aria-label')).toBe('Declare War on an unknown empire?');
  expect(plate.querySelector('.m-war-kicker')!.textContent).toBe('Not met yet');
  expect(plate.querySelector('.m-vr-unknown')).toBeTruthy();
  expect(plate.querySelector('img.m-ep-art')).toBeNull();
  expect(plate.querySelector('.m-war-army')!.textContent).toContain('Unknown empire');
  expect(plate.outerHTML).not.toMatch(/Byzanti/i);
  expect($('war-declare')).toBeTruthy();
});
