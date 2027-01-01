// @vitest-environment happy-dom
import { act, createElement } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { LensSwitcher } from './LensSwitcher';
import type { MapLens } from './lenses';
import type { SettlementScore } from '../types';
import { DEFAULT_OVERLAYS, getOverlays, reloadOverlays, setOverlay } from './overlays';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

// Overlays are the viewer's own and live in the page, so each test starts from the first-run state.
beforeEach(() => { vi.stubGlobal('localStorage', { getItem: () => null, setItem: () => {} }); reloadOverlays(); });
afterEach(() => { vi.unstubAllGlobals(); reloadOverlays(); });

it('collapses to the compact toggle on desktop while a city is selected, and restores the dock after', () => {
  const media = Object.assign(new EventTarget(), { matches: false }) as MediaQueryList;
  const matchMedia = vi.spyOn(window, 'matchMedia').mockReturnValue(media);
  const host = document.body.appendChild(document.createElement('div'));
  const root = createRoot(host);
  let lens: MapLens = 'default';
  const render = (collapsed: boolean) => act(() => root.render(createElement(LensSwitcher, {
    lens, onChange: (next: MapLens) => { lens = next; }, sites: [], onInspect: () => {}, settlerId: null, players: [], collapsed,
  })));
  try {
    render(false);
    expect(host.querySelector('.lens-toggle')).toBeNull();
    expect(host.querySelector<HTMLDivElement>('.lens-content')!.hidden).toBe(false);
    render(true);
    const toggle = host.querySelector<HTMLButtonElement>('.lens-toggle')!;
    // The Default lens beside a panel is a small chip that still names the lens to assistive tech.
    expect(toggle.textContent).toBe('Lens');
    expect(toggle.getAttribute('aria-label')).toBe('Lens: Default');
    expect(host.querySelector('.map-lenses')!.getAttribute('data-chip')).toBe('true');
    expect(host.querySelector('.map-lenses')!.getAttribute('data-compact')).toBe('true');
    expect(host.querySelector<HTMLDivElement>('.lens-content')!.hidden).toBe(true);
    act(() => toggle.click());
    expect(host.querySelector<HTMLDivElement>('.lens-content')!.hidden).toBe(false);
    const settle = [...host.querySelectorAll<HTMLButtonElement>('[role="radio"]')].find((b) => b.textContent === 'Settle')!;
    act(() => settle.click());
    expect(lens).toBe('settle');
    expect(host.querySelector<HTMLDivElement>('.lens-content')!.hidden).toBe(true);
    render(false);
    expect(host.querySelector('.lens-toggle')).toBeNull();
    expect(host.querySelector<HTMLDivElement>('.lens-content')!.hidden).toBe(false);
  } finally {
    act(() => root.unmount()); host.remove(); matchMedia.mockRestore();
  }
});

it.each([false, true])('keeps the settle legend visible and recommendations score-free (touch: %s)', (touch) => {
  const matchMedia = vi.spyOn(window, 'matchMedia').mockImplementation((query) => Object.assign(new EventTarget(), {
    matches: touch && query.includes('coarse'),
  }) as MediaQueryList);
  const host = document.body.appendChild(document.createElement('div'));
  const root = createRoot(host), inspect = vi.fn();
  const sites: SettlementScore[] = [1, 2, 3].map((rank) => ({ pos: { q: rank, r: 0 }, rank, score: 160 - rank, quality: 160 - rank, band: 'Good' as const, border_risk: false, travel_turns: rank }));
  try {
    act(() => root.render(createElement(LensSwitcher, { lens: 'settle', onChange: () => {}, sites, onInspect: inspect, settlerId: 7, players: [] })));
    const legend = host.querySelector('.settle-legend')!;
    expect(legend.textContent).toContain(`Better places to found a city are darker green. ${touch ? 'Tap' : 'Hover'} a tile for why. No tint: not a site.`);
    expect(legend.querySelector('.settle-pips, [data-testid="settle-floor"]')).toBeNull();
    expect(legend.closest('[hidden]')).toBeNull();
    expect([...legend.querySelectorAll('.settle-scale [data-settle-band]')].map((el) => el.getAttribute('data-settle-band'))).toEqual(['Poor', 'Fair', 'Good', 'Great', 'Exceptional']);
    expect(legend.querySelector('.settle-risk-key')).toBeNull();
    expect(host.textContent).not.toMatch(/scores in points|0–59|159|158|157/);
    const recommendations = [...host.querySelectorAll<HTMLButtonElement>('[data-settle-rank]')];
    expect(recommendations.map((el) => el.textContent)).toEqual(['Best spot', '#2', '#3']);
    act(() => recommendations[0].click());
    expect(inspect).toHaveBeenCalledWith(sites[0].pos);
    expect(legend.closest('[hidden]')).toBeNull();
  } finally {
    act(() => root.unmount()); host.remove(); matchMedia.mockRestore();
  }
});

const mount = (props: Partial<Parameters<typeof LensSwitcher>[0]> = {}) => {
  const host = document.body.appendChild(document.createElement('div'));
  const root = createRoot(host);
  let lens: MapLens = props.lens ?? 'default';
  const render = () => act(() => root.render(createElement(LensSwitcher, { lens, onChange: (next: MapLens) => { lens = next; render(); }, sites: [], onInspect: () => {}, settlerId: null, players: [], ...props })));
  render();
  return { host, render, get lens() { return lens; }, set lens(next: MapLens) { lens = next; render(); }, done: () => { act(() => root.unmount()); host.remove(); } };
};
const checkbox = (host: HTMLElement, name: string) => [...host.querySelectorAll<HTMLButtonElement>('[role="checkbox"]')].find((b) => b.textContent?.startsWith(name))!;
const radio = (host: HTMLElement, name: string) => [...host.querySelectorAll<HTMLButtonElement>('[role="radio"]')].find((b) => b.textContent === name)!;

it('over the Empire map the Settle legend is only the lenses, the scale and the sites', () => {
  const sites: SettlementScore[] = [1, 2].map((rank) => ({ pos: { q: rank, r: 0 }, rank, score: 160 - rank, quality: 160 - rank, band: 'Good' as const, border_risk: false, travel_turns: rank }));
  for (const [found, words] of [[sites, 'DefaultSettlePoorFairGoodGreatExceptionalBest spot#2'], [[], 'DefaultSettlePoorFairGoodGreatExceptional']] as const) {
    const m = mount({ lens: 'settle', flat: true, sites: [...found] });
    try { expect(m.host.textContent).toBe(words); } finally { m.done(); }
  }
  const m = mount({ lens: 'settle', flat: true, coloniaFounder: true });
  try { expect(m.host.textContent).toContain('No site you know founds your Colonia Victrix.'); } finally { m.done(); }
});

it('shows one row with Default, Settle and Yields, and no group labels', () => {
  const m = mount();
  try {
    expect([...m.host.querySelectorAll('.lens-bar button')].map((b) => b.textContent)).toEqual(['Default', 'Settle', 'YieldsY']);
    expect(m.host.querySelector('.lens-group-label')).toBeNull();
    expect([...m.host.querySelectorAll('[role="radio"]')].map((b) => b.textContent)).toEqual(['Default', 'Settle']);
    expect([...m.host.querySelectorAll('[role="checkbox"]')].map((b) => b.getAttribute('aria-keyshortcuts'))).toEqual(['Y']);
  } finally { m.done(); }
});

it('Yields stacks over either lens and shows its one-line key', () => {
  const m = mount();
  try {
    act(() => checkbox(m.host, 'Yields').click());
    expect(getOverlays().yields).toBe(true);
    expect(m.host.querySelector('.lens-yield-line')?.textContent).toContain('One icon per point');
    act(() => radio(m.host, 'Settle').click());
    expect(m.lens).toBe('settle');
    expect(getOverlays().yields).toBe(true);
    act(() => checkbox(m.host, 'Yields').click());
    expect(getOverlays()).toEqual(DEFAULT_OVERLAYS);
  } finally { m.done(); }
});

it('arrow keys wrap between the two lenses and leave Yields on', () => {
  setOverlay('yields', true);
  const m = mount();
  try {
    const group = m.host.querySelector('[role="radiogroup"]')!;
    const press = (key: string) => act(() => group.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true })));
    press('ArrowRight'); expect(m.lens).toBe('settle');
    press('ArrowRight'); expect(m.lens).toBe('default');
    press('ArrowLeft'); expect(m.lens).toBe('settle');
    press('Home'); expect(m.lens).toBe('default');
    press('End'); expect(m.lens).toBe('settle');
    expect(getOverlays().yields).toBe(true);
  } finally { m.done(); }
});

it('compact toggle names Yields when it is on', () => {
  const media = Object.assign(new EventTarget(), { matches: false }) as MediaQueryList;
  const matchMedia = vi.spyOn(window, 'matchMedia').mockReturnValue(media);
  const m = mount({ collapsed: true });
  try {
    expect(m.host.querySelector('.lens-toggle')!.textContent).toBe('Lens');
    act(() => setOverlay('yields', true));
    expect(m.host.querySelector('.lens-toggle')!.textContent).toBe('Lens: Default · Yields');
  } finally { m.done(); matchMedia.mockRestore(); }
});

it('the Settle legend names the selected unit, and a Colonia founder is shown its Colonia sites', () => {
  const host = document.body.appendChild(document.createElement('div'));
  const root = createRoot(host);
  const site = (rank: number, colonia: boolean): SettlementScore => ({ pos: { q: rank, r: 0 }, score: 50, quality: 50, band: 'Good', border_risk: false, rank, travel_turns: 2, ...(colonia ? { colonia } : {}) });
  const render = (sites: SettlementScore[], coloniaFounder: boolean, founderName?: string, founderInHand?: boolean) => act(() => root.render(createElement(LensSwitcher, {
    lens: 'settle', onChange: () => {}, sites, onInspect: () => {}, settlerId: 7, players: [], coloniaFounder, founderName, founderInHand,
  })));
  try {
    render([site(1, true), site(2, true)], true, 'Spearman');
    expect(host.querySelector('[data-testid="settle-top-key"]')?.textContent).toBe('Top three Colonia sites for this veteran, marked on the map:');
    expect(host.querySelector('.btn.colonia[data-settle-rank="1"]')?.textContent).toBe('Best Colonia site');
    render([site(1, false), site(2, false)], true, 'Spearman');
    expect(host.querySelector('[data-testid="settle-top-key"]')?.textContent).toBe('Top three for this Spearman, marked on the map:');
    expect(host.querySelector('[data-testid="settle-colonia-none"]')?.textContent).toMatch(/^No site you know founds your Colonia Victrix\. A site counts if/);
    render([site(1, false)], false);
    expect(host.querySelector('[data-testid="settle-top-key"]')?.textContent).toBe('Top three for this Settler, marked on the map:');
    // Known Colonia sites, none of them safe and near: the line is about those, not about every spot.
    const unranked = (colonia: boolean) => ({ ...site(1, colonia), rank: null });
    render([unranked(true), unranked(false)], true, 'Spearman');
    expect(host.querySelector('.lens-legend')?.textContent).toContain('No safe Colonia site within reach. Move closer to a gilt ring, or clear nearby threats.');
    render([unranked(false)], true, 'Spearman');
    expect(host.querySelector('.lens-legend')?.textContent).toContain('No safe spot within reach. Explore more or clear nearby threats.');
    // No founder selected: the sites are for the first one on the map.
    render([site(1, false)], false, undefined, false);
    expect(host.querySelector('[data-testid="settle-top-key"]')?.textContent).toBe('Top three for your Settler, marked on the map:');
    // Each button follows its own site, as the map badges do (the core ranks no mixed list today).
    render([site(1, true), site(2, false)], true, 'Spearman');
    expect(host.querySelector('.btn.colonia[data-settle-rank="1"]')?.textContent).toBe('Best Colonia site');
    expect(host.querySelector('.btn.colonia[data-settle-rank="2"]')).toBeNull();
  } finally { act(() => root.unmount()); host.remove(); }
});

it('marks the docked bar while a selected unit can found a city, whatever the lens', () => {
  const marked = (props: Parameters<typeof mount>[0]) => {
    const m = mount({ docked: true, collapsed: true, ...props });
    try { return m.host.querySelector('.map-lenses')!.hasAttribute('data-founder'); } finally { m.done(); }
  };
  expect(marked({ founderInHand: true, settlerId: 7 })).toBe(true);
  expect(marked({ founderInHand: true, settlerId: 7, lens: 'settle' })).toBe(true);
  expect(marked({ founderInHand: false, settlerId: 7, lens: 'settle' })).toBe(false);
  expect(marked({ settlerId: null })).toBe(false);
});

it('docked mode keeps the compact single-row strip open with no popover, puts the Yields legend in tooltip, and shows Settle legend', () => {
  const media = Object.assign(new EventTarget(), { matches: false }) as MediaQueryList;
  const matchMedia = vi.spyOn(window, 'matchMedia').mockReturnValue(media);
  const m = mount({ docked: true, collapsed: true });
  try {
    expect(m.host.querySelector('.lens-toggle')).toBeNull();
    expect(m.host.querySelector('.lens-sheet-head')).toBeNull();
    expect(m.host.querySelector('.map-lenses')!.getAttribute('data-docked')).toBe('true');
    expect([...m.host.querySelectorAll('.lens-bar button')].map((b) => b.textContent)).toEqual(['Default', 'Settle', 'YieldsY']);
    const yieldsBtn = checkbox(m.host, 'Yields');
    expect(yieldsBtn.getAttribute('title')).toContain('One icon per point');
    act(() => yieldsBtn.click());
    expect(getOverlays().yields).toBe(true);
    expect(m.host.querySelector('.lens-yield-line')).toBeNull();
    act(() => radio(m.host, 'Settle').click());
    expect(m.lens).toBe('settle');
    expect(m.host.querySelector('.settle-legend')).not.toBeNull();
  } finally { m.done(); matchMedia.mockRestore(); }
});

it('the open sheet closes on Esc from the map too, and that Esc does nothing else (#2428)', () => {
  const m = mount({ collapsed: true });
  const map = document.body.appendChild(document.createElement('div')), dialog = document.createElement('dialog');
  const game = vi.fn();
  window.addEventListener('keydown', game);
  const open = () => !m.host.querySelector<HTMLDivElement>('.lens-content')!.hidden;
  const esc = () => act(() => { map.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })); });
  map.tabIndex = 0;
  try {
    act(() => m.host.querySelector<HTMLButtonElement>('.lens-toggle')!.click());
    act(() => checkbox(m.host, 'Yields').click());
    act(() => map.focus());
    // A dialog over the sheet keeps its Esc.
    dialog.setAttribute('open', '');
    document.body.append(dialog);
    esc();
    expect([open(), game.mock.calls.length], 'under a dialog').toEqual([true, 1]);
    dialog.remove();
    esc();
    expect([open(), game.mock.calls.length, document.activeElement === map], 'from the map').toEqual([false, 1, true]);
    // Closed, it leaves Esc to the game.
    esc();
    expect(game).toHaveBeenCalledTimes(2);
  } finally { window.removeEventListener('keydown', game); dialog.remove(); map.remove(); m.done(); }
});

it('closing the sheet gives the Lens button focus (#2428)', () => {
  const m = mount({ collapsed: true });
  const toggle = m.host.querySelector<HTMLButtonElement>('.lens-toggle')!;
  try {
    act(() => toggle.click());
    act(() => { radio(m.host, 'Default').dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })); });
    expect(document.activeElement).toBe(toggle);
    act(() => toggle.click());
    act(() => m.host.querySelector<HTMLButtonElement>('[aria-label="Close map options"]')!.click());
    expect(document.activeElement).toBe(toggle);
  } finally { m.done(); }
});
