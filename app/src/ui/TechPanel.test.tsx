// @vitest-environment happy-dom
import { act, createElement, type ReactNode } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { BreakdownTable } from './bits';
import { TechPanel } from './TechPanel';
import { useGame } from '../store';
import { FixtureClient } from '../test/fixtureEngine';
import { stockRow } from '../test/stockFixture';
import type { PlayerView, TechId } from '../types';
import { effectiveResearchQueue } from '../orders';
import { legalQueue, researchCatalog } from './eraResearch';

let container: HTMLDivElement;
let root: Root;
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  localStorage.setItem('legatum.tech-tree-details.v2', 'shown');
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} });
  document.body.innerHTML = '';
  container = document.body.appendChild(document.createElement('div'));
  root = createRoot(container);
  useGame.setState(useGame.getInitialState(), true);
});
afterEach(() => { act(() => root.unmount()); vi.restoreAllMocks(); vi.unstubAllGlobals(); });
const render = (node: ReactNode) => act(() => root.render(node));
const click = (target: Element) => act(() => (target as HTMLElement).click());
async function game(): Promise<PlayerView> {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  const views = [client.view(0), client.view(1)];
  views[0].research.queue = []; views[0].research.current = null;
  useGame.setState({ client, views, humans: [0, 1], orders: [[], []], errors: [[], []], ready: [false, false], techOpen: true });
  return views[0];
}
const node = (tech: string) => container.querySelector<HTMLElement>(`.tree-node[data-tech="${tech}"]`)!;
const button = (id: string) => container.querySelector<HTMLButtonElement>(`[data-testid="${id}"]`)!;
const orders = () => useGame.getState().orders[0];
const queue = () => effectiveResearchQueue(orders(), useGame.getState().views![0].research);
const select = (tech: TechId) => click(node(tech));

it('always opens one full-screen tree, even with an old era-view preference', async () => {
  localStorage.setItem('legatum.research-view.v1', 'era');
  const v = await game(); render(createElement(TechPanel));
  expect(container.querySelector('dialog.research-takeover')).not.toBeNull();
  expect(container.querySelector('.research-mode')).toBeNull();
  expect(container.querySelectorAll('.tree-node')).toHaveLength(researchCatalog(v.research).length);
  expect(container.querySelector('.tree-inspector .benefit-ledger')).not.toBeNull();
});
it('a click queues the technology at once, Civ-style, and numbers it', async () => {
  const v = await game(); render(createElement(TechPanel));
  const t = v.research.available[1].tech; select(t);
  expect(queue()).toEqual([t]);
  expect(node(t).getAttribute('aria-pressed')).toBe('true');
  expect(node(t).dataset.state).toBe('researching');
  expect(node(t).querySelector('[data-testid="tree-order-badge"]')?.textContent).toBe('1');
  expect(node(t).querySelector('[role="progressbar"]')).not.toBeNull();
  expect([...container.querySelectorAll<HTMLElement>('[data-testid="tree-queue"] [data-queue-tech]')].map((el) => el.dataset.queueTech)).toEqual([t]);
});
it('lists every benefit on the card, with no "+n more" summary', async () => {
  const v = await game(); render(createElement(TechPanel));
  for (const t of researchCatalog(v.research)) {
    const card = node(t.tech);
    expect(card.textContent).not.toMatch(/more benefit/);
  }
  expect(node('Masonry').textContent).toContain('Walls');
});
it('keeps an icon on each of the new effects that has no painting', async () => {
  await game();
  render(createElement(TechPanel));
  for (const [tech, copy] of [
    ['Flight', 'Cities see 1 tile farther'],
    ['MassMobilisation', 'Units heal 10 more in your territory'],
  ] as const) {
    const row = Array.from(node(tech).querySelectorAll('.tn-benefit[data-kind="Effect"]'))
      .find((entry) => entry.textContent?.includes(copy));
    expect(row?.querySelector('.tn-glyph')).not.toBeNull();
    expect(row?.querySelector('img')).toBeNull();
  }
  expect(node('Cannonry').textContent).toContain('Ranged land units earn 1 more experience per shot at a unit.');
});
it('plain click replaces the research queue; Shift+click and + button append to it', async () => {
  const v = await game(); const [a, b, c] = v.research.available.map((t) => t.tech); render(createElement(TechPanel));
  select(a);
  expect(queue()).toEqual([a]);
  // Plain click on another unqueued technology replaces the existing queue.
  select(b);
  expect(queue()).toEqual([b]);
  expect(node(b).querySelector('[data-testid="tree-order-badge"]')?.textContent).toBe('1');
  expect(node(a).querySelector('[data-testid="tree-order-badge"]')).toBeNull();
  // Clicking the card's + button appends without triggering plain-click replace.
  click(container.querySelector(`[data-tech-add="${a}"]`)!);
  expect(queue()).toEqual([b, a]);
  expect(node(a).querySelector('[data-testid="tree-order-badge"]')?.textContent).toBe('2');
  // Shift+click appends to the end as well.
  act(() => node(c).dispatchEvent(new MouseEvent('click', { bubbles: true, shiftKey: true })));
  expect(queue()).toEqual([b, a, c]);
  expect(node(c).querySelector('[data-testid="tree-order-badge"]')?.textContent).toBe('3');
  // Plain click on an already-queued technology selects it without wiping the queue, so it can be moved first or removed.
  select(c); expect(queue()).toEqual([b, a, c]);
  click(button('research-now')); expect(queue()).toEqual([c, b, a]);
  click(container.querySelector(`[data-queue-tech="${b}"] + .tree-queue-remove`)!);
  expect(queue()).toEqual([c, a]);
  expect(node(a).querySelector('[data-testid="tree-order-badge"]')?.textContent).toBe('2');
});
it('a click one era ahead replaces the path with the whole prerequisite chain; removing a prerequisite removes the steps after it', async () => {
  const v = await game(); render(createElement(TechPanel));
  const future = v.research.catalog.find((t) => t.era === v.research.era + 1 && !t.researchable)!.tech;
  const unrelated = v.research.available.find((t) => t.tech !== future)!.tech;
  select(unrelated);
  expect(queue()).toEqual([unrelated]);
  select(future);
  expect(queue().at(-1)).toBe(future);
  expect(queue().length).toBeGreaterThan(1);
  for (const [i, t] of queue().entries()) expect(node(t).querySelector('[data-testid="tree-order-badge"]')?.textContent).toBe(String(i + 1));
  const first = queue()[0]; click(container.querySelector(`[data-queue-tech="${first}"] + .tree-queue-remove`)!);
  expect(queue()).not.toContain(future);
});
it('a click several eras ahead queues every technology on the way, never refuses', async () => {
  const v = await game(); render(createElement(TechPanel));
  const far = v.research.catalog.find((t) => t.era === v.research.era + 3)!.tech;
  expect(node(far).dataset.state).toBe('locked');
  select(far);
  const q = queue();
  expect(q.at(-1)).toBe(far);
  // Every technology of the era two before it is on the way, and the order is one the engine accepts.
  for (const t of v.research.catalog.filter((t) => t.era <= v.research.era + 1 && !v.research.known.includes(t.tech))) expect(q).toContain(t.tech);
  expect(legalQueue(v.research, q)).toEqual(q);
  expect(container.querySelector('[data-testid="tree-refusal"]')).toBeNull();
  for (const [i, t] of q.entries()) expect(node(t).querySelector('[data-testid="tree-order-badge"]')?.textContent).toBe(String(i + 1));
});
it('Shift+click adds a technology to the end of the queue, never the front', async () => {
  const v = await game(); render(createElement(TechPanel));
  const [a, b] = v.research.available.map((t) => t.tech);
  select(a);
  act(() => node(b).dispatchEvent(new MouseEvent('click', { bubbles: true, shiftKey: true })));
  expect(queue()).toEqual([a, b]);
  // Shift+click on a technology already queued leaves the order alone.
  act(() => node(b).dispatchEvent(new MouseEvent('click', { bubbles: true, shiftKey: true })));
  expect(queue()).toEqual([a, b]);
  const future = v.research.catalog.find((t) => t.era === v.research.era + 1 && !t.researchable)!.tech;
  act(() => node(future).dispatchEvent(new MouseEvent('click', { bubbles: true, shiftKey: true })));
  const q = queue();
  expect(q.slice(0, 2)).toEqual([a, b]);
  expect(q.at(-1)).toBe(future);
});
it('hovering a card previews the order a click would give its path, and hovering + previews appending', async () => {
  const v = await game(); render(createElement(TechPanel));
  const [a, b] = v.research.available.map((t) => t.tech);
  const future = v.research.catalog.find((t) => t.era === v.research.era + 1 && !t.researchable)!.tech;
  act(() => node(future).dispatchEvent(new PointerEvent('pointerover', { bubbles: true, pointerType: 'mouse' })));
  const previews = container.querySelectorAll('[data-testid="tree-preview-badge"]');
  expect(previews.length).toBeGreaterThan(1);
  expect(node(future).querySelector('[data-testid="tree-preview-badge"]')?.textContent).toBe(String(previews.length));
  expect(button('tree-status').textContent).toMatch(new RegExp(`^Click to research ${previews.length} technologies`));
  expect(queue()).toEqual([]);
  act(() => node(future).dispatchEvent(new PointerEvent('pointerout', { bubbles: true, pointerType: 'mouse' })));
  expect(container.querySelectorAll('[data-testid="tree-preview-badge"]')).toHaveLength(0);
  // With a queue active, hovering another card previews switching, and hovering its + button previews appending.
  select(a);
  act(() => node(b).dispatchEvent(new PointerEvent('pointerover', { bubbles: true, pointerType: 'mouse' })));
  expect(button('tree-status').textContent).toContain('Click to switch to');
  expect(button('tree-status').textContent).toContain('Shift+click to queue');
  const addBtn = container.querySelector(`[data-tech-add="${b}"]`)!;
  act(() => addBtn.dispatchEvent(new PointerEvent('pointerover', { bubbles: true, pointerType: 'mouse' })));
  expect(button('tree-status').textContent).toContain('Click to add');
  expect(node(b).querySelector('[data-testid="tree-preview-badge"]')?.textContent).toBe('2');
});
it('the side panel starts hidden under a mouse, and can be shown and hidden again', async () => {
  localStorage.removeItem('legatum.tech-tree-details.v2');
  await game(); render(createElement(TechPanel));
  expect(container.querySelector('.tree-inspector')).toBeNull();
  click(button('tree-details-toggle'));
  expect(container.querySelector('.tree-inspector')).not.toBeNull();
  click(button('tree-details-toggle'));
  expect(container.querySelector('.tree-inspector')).toBeNull();
  expect(button('tree-details-toggle').textContent).toBe('Show details');
  click(button('tree-details-toggle'));
  expect(container.querySelector('.tree-inspector')).not.toBeNull();
});
it.each(['god', 0] as const)('allows inspecting but no mutations when observing %s', async (perspective) => {
  const v = await game();
  act(() => useGame.setState({ observer: { ...useGame.getState().observer, active: true, perspective } }));
  render(createElement(TechPanel)); select(v.research.available[1].tech);
  expect(container.querySelector('.tree-action')?.textContent).toContain('Viewing only');
  expect(container.querySelector('[data-primary-action]')).toBeNull();
  expect(orders()).toEqual([]);
});
it('retains all three Science conversions and their forecasts after the final technology', async () => {
  const v = await game(); v.research.known = v.research.catalog.map((t) => t.tech);
  v.research.science_conversion = 'Gold';
  const own = { name: 'Test city', owner: v.me } as PlayerView['cities'][number]; v.cities.push(own);
  v.economy.science_per_turn = { total: 11, parts: [[own.name, 11]] };
  render(createElement(TechPanel));
  const options = [...container.querySelectorAll<HTMLButtonElement>('[data-conversion]')];
  expect(options).toHaveLength(3);
  expect(options[1].textContent).toContain('+5 Food per turn');
  // The cards say the rule and the total; which city gives what is in the tooltip.
  expect(options[1].textContent).toContain('Each city turns half its own Science into Food.');
  expect(options[1].textContent).not.toContain(own.name);
  expect(document.getElementById(options[1].getAttribute('aria-describedby')!)!.textContent).toContain(`Food from each city: ${own.name} +5`);
  expect(options[0].hasAttribute('aria-describedby')).toBe(false);
  click(options[2]); expect(orders()).toContainEqual({ type: 'SetScienceConversion', to: 'Production' });
  act(() => useGame.setState({ observer: { ...useGame.getState().observer, active: true } }));
  // Someone who can't choose (only watching, or after the game) has no buttons: a line says what the Science becomes.
  const line = () => container.querySelector('.science-conversion p')!.textContent;
  expect(container.querySelector('[data-conversion]')).toBeNull();
  expect(line()).toBe('Every technology is known. Half the Science becomes 5 Production per turn.');
  act(() => useGame.setState({ observer: { ...useGame.getState().observer, active: false }, views: [{ ...v, finished: true }] }));
  expect(container.querySelector('[data-conversion]')).toBeNull();
  expect(line()).toBe('Every technology is known. Half your Science becomes 5 Production per turn.');
});
it('offers Recursive AI again beside the conversions, with what it gives, takes and when it is done', async () => {
  const v = await game(); v.research.known = v.research.catalog.map((t) => t.tech);
  v.research.progress = 10; v.turn = 210;
  v.economy.science_per_turn = { total: 500, parts: [['Bern', 500]] };
  // The fixture engine still has a tree to research; this view is past it.
  vi.spyOn(useGame.getState().client!, 'validate').mockReturnValue([]);
  v.research.again = { percent: 10, cost: 1510, microchips: 10, under_way: false, gain: 24, turns: 3 };
  v.stockpiles = [stockRow('Microchips', 10)];
  render(createElement(TechPanel));
  const again = () => button('recursive-ai-again');
  expect(again().textContent).toContain('+24 Production per turn');
  expect(again().textContent).toContain('10 Microchips and all your Science until turn 213, so no 250 Gold per turn. Can’t be stopped.');
  click(again());
  expect(orders()).toEqual([{ type: 'SetResearch', tech: 'RecursiveAi' }]);
  expect(again().getAttribute('aria-pressed')).toBe('true');
  expect(container.querySelector('.science-conversion p')!.textContent).toContain('All your Science goes to Recursive AI.');
  expect(container.querySelector('[data-conversion="Gold"] .science-choice-mark')!.textContent).toContain('Next');
  // What follows can still be chosen, and until the turn ends the step can be taken back.
  click(container.querySelector('[data-conversion="Food"]')!);
  expect(orders()).toHaveLength(2);
  click(again());
  expect(orders()).toEqual([{ type: 'SetScienceConversion', to: 'Food' }]);
  // Without the chips it says what is missing.
  act(() => useGame.setState({ views: [{ ...v, stockpiles: [stockRow('Microchips', 4)] }] }));
  expect(again().disabled).toBe(true);
  // No market and no deals in this game: only the engine's own words.
  expect(again().querySelector('small')!.textContent).toBe('Needs 10 Microchips: you have 4. How to earn Microchips.');
  // Once the player can trade them, it names the world market, as other shortages do.
  act(() => useGame.setState({ views: [{ ...v, stockpiles: [stockRow('Microchips', 4)], market: [{ kind: 'Microchips', q: 0, buy_price: 1920, sell_price: 1280, can_sell: 0 }] }] }));
  expect(again().querySelector('small')!.textContent).toMatch(/^Needs 10 Microchips: you have 4\. How to earn Microchips\. Or buy Microchips at the world market\.$/);
  // Under way it can't be stopped.
  act(() => useGame.setState({ views: [{ ...v, stockpiles: [stockRow('Microchips', 0)], research: { ...v.research, current: 'RecursiveAi', queue: ['RecursiveAi'], again: { ...v.research.again!, under_way: true } } }] }));
  expect(again().disabled).toBe(true);
  expect(again().textContent).toContain('Under way');
  expect(again().textContent).toContain('Takes all your Science until turn 213.');
  // The finished tree numbers nothing.
  expect(container.querySelector('[data-testid="tree-order-badge"]')).toBeNull();
});
const againView = async (faction?: 'Inca' | 'Egypt'): Promise<PlayerView> => {
  const v = await game(); v.research.known = v.research.catalog.map((t) => t.tech);
  if (faction) v.players.find((p) => p.id === v.me)!.faction = faction;
  v.economy.science_per_turn = { total: 500, parts: [['Bern', 500]] };
  v.research.again = { percent: 20, cost: 1510, microchips: 10, under_way: false, gain: 24, turns: 3 };
  v.stockpiles = [stockRow('Microchips', 10)];
  return v;
};
it.each([['Egypt', 'Surplus Food adds 20% more build progress now, and 30% after this.'], [undefined, 'Every city has +20% Production now, and +30% after this.']] as const)('explains the price and the percentages of Recursive AI again (%s)', async (faction, line) => {
  await againView(faction);
  render(createElement(TechPanel));
  click(container.querySelector('[aria-label="Details of Recursive AI again"]')!);
  const described = document.getElementById(button('recursive-ai-again').getAttribute('aria-describedby')!)!.textContent;
  expect(described).toContain(line);
  expect(described).toContain('Costs 1,510 Science and 10 Microchips.');
});
it('never offers the Inca Gold, before or during Recursive AI again', async () => {
  const v = await againView('Inca'); v.research.science_conversion = 'Gold';
  render(createElement(TechPanel));
  const section = () => container.querySelector('.science-conversion')!;
  for (const under_way of [false, true]) {
    act(() => useGame.setState({ views: [{ ...v, research: { ...v.research, again: { ...v.research.again!, under_way } } }] }));
    expect([...section().querySelectorAll('[data-conversion]')].map((b) => b.getAttribute('data-conversion'))).toEqual(['Food', 'Production']);
    expect(section().textContent).not.toContain('Gold');
  }
});
it('shows why Recursive AI again was refused, and lets the order be removed', async () => {
  const v = await againView(); v.stockpiles = [stockRow('Microchips', 0)];
  // The order that freed the chips was taken back, so the core now refuses this one.
  useGame.setState({ orders: [[{ type: 'SetResearch', tech: 'RecursiveAi' }]], errors: [[{ index: 0, message: 'Needs 10 Microchips: you have 0. +2 a turn, ready in 5 turns.' }]] });
  render(createElement(TechPanel));
  const again = button('recursive-ai-again');
  expect(again.getAttribute('aria-pressed')).toBe('false');
  expect(again.textContent).toContain('Can’t start');
  // The card says what is missing and how to take the order back; the details have the whole refusal.
  expect(again.querySelector('small')!.textContent).toBe('Needs 10 Microchips: you have 0. Choose this again to remove the order.');
  click(container.querySelector('[aria-label="Details of Recursive AI again"]')!);
  expect(document.getElementById(again.getAttribute('aria-describedby')!)!.textContent).toContain('Needs 10 Microchips: you have 0. +2 a turn, ready in 5 turns.');
  expect(container.querySelector('.science-conversion p')!.textContent).not.toContain('All your Science goes to Recursive AI.');
  expect(again.disabled).toBe(false);
  click(again);
  expect(orders()).toEqual([]);
});
it('keeps the finished tree under the Science choice, with nothing left to research (#2459)', async () => {
  const v = await game(); v.research.known = v.research.catalog.map((t) => t.tech); v.research.queue = [];
  render(createElement(TechPanel));
  expect(container.querySelector('.science-conversion')).not.toBeNull();
  expect(container.querySelectorAll('.tree-node')).toHaveLength(researchCatalog(v.research).length);
  expect(container.querySelector('[data-testid="tree-status"]')!.textContent).toBe('Click a technology to see what it gives.');
  expect(container.querySelector('[data-testid="tree-queue"]')).toBeNull();
  // The details open on a technology at the head of the era the tree opens on, so its name stays in view.
  const opened = container.querySelector<HTMLElement>('.tree-inspector')!.dataset.tech;
  expect(v.research.catalog.find((t) => t.tech === opened)!.era).toBe(v.research.era);
  click(container.querySelector('.tree-node')!);
  expect(container.querySelector<HTMLElement>('.tree-inspector')!.dataset.tech).toBe(container.querySelector<HTMLElement>('.tree-node')!.dataset.tech);
  // With the details hidden, a click brings them back: the line above promises them.
  click(container.querySelector('[data-testid="tree-details-toggle"]')!);
  expect(container.querySelector('.tree-inspector')).toBeNull();
  click(container.querySelector('.tree-node')!);
  expect(container.querySelector('.tree-inspector')).not.toBeNull();
  expect(orders()).toEqual([]);
});
it('Science is written with a thousands separator, in the head and on a technology (#2459)', async () => {
  const v = await game();
  v.economy.science_per_turn = { ...v.economy.science_per_turn, total: 1234 }; v.research.progress = 5678;
  const far = v.research.catalog.find((t) => t.cost.total >= 1000)!;
  render(createElement(TechPanel));
  expect(container.querySelector('.research-head-main')!.textContent).toContain('1,234 Science per turn · 5,678 Science stored');
  select(far.tech);
  expect(container.querySelector('.tree-inspector')!.textContent).toContain(`${far.cost.total.toLocaleString('en-US')} Science`);
  expect(container.querySelector('.tree-inspector .bd-total')!.textContent).toBe(`Total Science${far.cost.total.toLocaleString('en-US')}`);
});
it('every row of a breakdown groups thousands, signed ones too (#2459)', () => {
  render(createElement(BreakdownTable, { b: { total: 2400, parts: [['Listed', 4600], ['Bonus', 1200], ['Discount', -3400]] } }));
  expect([...container.querySelectorAll('.bd-row')].map((r) => r.lastElementChild!.textContent)).toEqual(['4,600', '+1,200', '−3,400', '2,400']);
});
it('Escape closes the takeover and restores keyboard opener focus', async () => {
  await game(); const opener = document.body.appendChild(document.createElement('button')); opener.focus();
  render(createElement(TechPanel));
  act(() => container.querySelector('dialog')!.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })));
  expect(useGame.getState().techOpen).toBe(false); expect(document.activeElement).toBe(opener);
});
it('activating + via keyboard restores focus to the persistent card so next Tab and Enter keep working', async () => {
  const v = await game();
  const [a, b] = v.research.available.map((t) => t.tech);
  render(createElement(TechPanel));
  select(a);
  const addBtn = container.querySelector<HTMLButtonElement>(`[data-tech-add="${b}"]`)!;
  expect(addBtn).not.toBeNull();
  expect(addBtn.hasAttribute('data-enter-activates')).toBe(true);
  // Focus the + button and activate it as keyboard Enter/Space does.
  act(() => { addBtn.focus(); });
  expect(document.activeElement).toBe(addBtn);
  act(() => { addBtn.dispatchEvent(new MouseEvent('click', { bubbles: true, detail: 0 })); });
  // The + button is removed once queued; focus lands on the persistent card button instead of document.body.
  expect(queue()).toEqual([a, b]);
  expect(container.querySelector(`[data-tech-add="${b}"]`)).toBeNull();
  const card = node(b);
  expect(document.activeElement).toBe(card);
  expect(card.tabIndex).toBe(0);
  // Pressing Enter on the focused card keeps the modal open (data-enter-activates).
  const enter = new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true });
  act(() => { card.dispatchEvent(enter); });
  expect(useGame.getState().techOpen).toBe(true);
  // Tabbing forward from the focused card reaches the next tabbable control inside the dialog (Research now in the inspector).
  const tabbable = [...container.querySelectorAll<HTMLElement>('button:not([disabled]), summary, [tabindex="0"]')].filter((el) => el.tabIndex >= 0);
  const cardIdx = tabbable.indexOf(card);
  expect(cardIdx).toBeGreaterThanOrEqual(0);
  expect(tabbable.slice(cardIdx + 1).some((el) => el.dataset.testid === 'research-now')).toBe(true);
  // Focusing and activating Research now works after Tabbing from the card.
  const researchNow = button('research-now');
  act(() => { researchNow.focus(); researchNow.click(); });
  expect(queue()).toEqual([b, a]);
});
it('someone only watching is told whose research it is, and the page never says "your" (#2459)', async () => {
  const v = await game(); render(createElement(TechPanel));
  const title = () => container.querySelector('h2')!.textContent;
  expect(title()).toBe('Research');
  expect(container.querySelector('.tree-eras .current')!.getAttribute('aria-label')).toMatch(/, your era$/);
  const none = structuredClone(v);
  none.economy.science_per_turn.total = 0;
  act(() => useGame.setState((s) => ({ views: [none], observer: { ...s.observer, active: true, perspective: 'god' } })));
  expect(title()).toBe("India's research");
  expect(container.textContent).toContain('No Science income.');
  // The page's own words; a technology's rule keeps its wording ("in your territory").
  expect(container.querySelector('.tree-eras .current')!.getAttribute('aria-label')).toMatch(/, current era$/);
  for (const part of ['.modal-head', '.tree-toolbar', '.tree-inspector', '.modal-foot']) expect(container.querySelector(part)!.textContent).not.toMatch(/\byour?\b/i);
  // With every technology known, neither do the choices for half the Science.
  const all = structuredClone(none);
  all.research.known = all.research.catalog.map((o) => o.tech);
  act(() => useGame.setState({ views: [all] }));
  expect(container.querySelector('.science-conversion')!.outerHTML).not.toMatch(/\byour?\b/i);
});
