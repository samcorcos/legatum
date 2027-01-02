// @vitest-environment happy-dom
import { renderHook } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { bubbleSpots, readScreen, stageLayout, useStage, type Stage } from './advisorStage';

const laptop = { width: 1000, height: 600, dock: new DOMRect(704, 434, 280, 166), foot: 600, above: [new DOMRect(672, 132, 312, 74)], open: 0, map: 299 };
const desktop = { width: 1440, height: 900, dock: new DOMRect(1144, 720, 280, 180), foot: 900, above: [new DOMRect(1112, 146, 312, 74)], open: 0, map: 299 };

it('stands on This Turn, under the panels above it: small at rest, large to speak', () => {
  for (const screen of [laptop, desktop]) {
    const rest = stageLayout('rest', screen).figure!, speak = stageLayout('speak', screen).figure!;
    for (const at of [rest, speak]) {
      expect(at.top + at.height).toBe(screen.dock.top);
      expect(at.top).toBeGreaterThan(screen.above[0].bottom);
      expect(at.left + at.width).toBeLessThanOrEqual(screen.width - 10);
    }
    expect(speak.width).toBeGreaterThan(rest.width * 1.5);
  }
});
it('waits at a smaller size, in the same place, when only important tips are wanted', () => {
  for (const screen of [laptop, desktop]) {
    const rest = stageLayout('rest', screen).figure!, tucked = stageLayout('rest', screen, true).figure!;
    expect(tucked.width).toBeLessThan(rest.width * 0.7);
    expect([tucked.left + tucked.width, tucked.top + tucked.height]).toEqual([rest.left + rest.width, rest.top + rest.height]);
  }
});
it('gives way when a panel reaches down to This Turn', () => {
  expect(stageLayout('rest', { ...laptop, above: [new DOMRect(672, 60, 312, 372)] }).figure).toBeNull();
});
it('waiting and speaking figures yield to a pinned map card without moving the bubble or conversation', () => {
  const game = document.body.appendChild(document.createElement('div'));
  game.className = 'game';
  const dock = game.appendChild(document.createElement('div')), card = document.createElement('div');
  dock.className = 'hud-bottom-right';
  card.className = 'map-touch-card';
  dock.getBoundingClientRect = () => new DOMRect(704, 470, 280, 130);
  card.getBoundingClientRect = () => new DOMRect(640, 218, 319, 239);
  const layout = (stage: Stage) => {
    const { result, unmount } = renderHook(() => useStage(stage));
    unmount();
    return result.current;
  };
  try {
    vi.stubGlobal('innerWidth', 1000);
    vi.stubGlobal('innerHeight', 600);
    const conversation = () => [layout('talk'), layout('audience')];
    const before = conversation();
    game.appendChild(card);
    expect(layout('rest')?.figure).toBeNull();
    expect(layout('speak')?.figure).toBeNull();
    expect(conversation()).toEqual(before);
    card.getBoundingClientRect = () => new DOMRect(640, 218, 319, 100);
    expect(layout('rest')?.figure?.height).toBe(116);
    vi.stubGlobal('innerWidth', 1440);
    vi.stubGlobal('innerHeight', 900);
    dock.getBoundingClientRect = () => new DOMRect(1144, 761, 280, 139);
    card.remove();
    const large = layout('speak')!;
    expect(large.figure?.width).toBe(300);
    game.appendChild(card);
    for (const rect of [new DOMRect(859, 262, 320, 324), new DOMRect(859, 232, 320, 477)]) {
      card.getBoundingClientRect = () => rect;
      expect(layout('speak')).toEqual({ ...large, figure: { left: 1284, top: 621, width: 140, height: 140 } });
    }
    card.getBoundingClientRect = () => new DOMRect(1000, 232, 320, 477);
    expect(layout('speak')).toEqual({ ...large, figure: null });
    card.getBoundingClientRect = () => new DOMRect(639, 64, 320, 820);
    expect(layout('rest')?.figure?.height).toBe(140);
    expect(layout('speak')).toEqual(large);
  } finally {
    game.remove();
    vi.unstubAllGlobals();
  }
});
it('keeps a conversation beside an open unit or city panel where there is room', () => {
  expect(stageLayout('talk', { ...laptop, open: 336 }).panel.left).toBeGreaterThanOrEqual(336);
  const wide = stageLayout('talk', laptop);
  expect(wide.panel.left + wide.panel.width).toBeLessThanOrEqual(wide.figure!.left);
});
it('keeps the conversation off the panels down the right side, and leaves room for its tail', () => {
  const missions = new DOMRect(640, 132, 344, 74), open = stageLayout('talk', { ...laptop, above: [missions], open: 336 }).panel;
  expect(open.left + open.width).toBeLessThanOrEqual(missions.left - 8);
  // With no room beside them it stays below.
  const tight = stageLayout('talk', { ...laptop, above: [missions], open: 380 }).panel;
  expect(tight.bottom - tight.maxHeight).toBeGreaterThanOrEqual(missions.bottom + 8);
  // A tall window has the height below a strip along the top: he keeps his listener close.
  const strip = new DOMRect(910, 72, 514, 68), near = stageLayout('talk', { ...desktop, above: [strip], open: 368 });
  expect(near.panel.left + near.panel.width).toBe(near.figure!.left - 18);
  for (const screen of [laptop, desktop]) { const { figure, panel } = stageLayout('talk', screen); expect(figure!.left - panel.left - panel.width).toBeGreaterThanOrEqual(18); }
});
it('steps forward beside the minimap where there is room, else over it', () => {
  expect(stageLayout('audience', desktop).panel.left).toBeGreaterThan(299);
  const { figure, panel } = stageLayout('audience', laptop);
  expect(panel.left).toBe(16);
  expect(figure!.top + figure!.height).toBe(panel.bottom);
});
it('steps forward short of a panel down the right side that reaches as low as his words', () => {
  const missions = (bottom: number) => stageLayout('audience', { ...laptop, above: [new DOMRect(672, 132, 312, bottom - 132)] }).panel, top = stageLayout('audience', laptop).panel.bottom - stageLayout('audience', laptop).panel.maxHeight;
  expect(missions(top + 40).left + missions(top + 40).width).toBeLessThanOrEqual(672 - 14);
  expect(missions(top + 40).width).toBeGreaterThanOrEqual(520);
  expect(missions(top - 1)).toEqual(stageLayout('audience', laptop).panel);
});
it('offers a bubble only to his left and never over This Turn', () => {
  const man = stageLayout('speak', laptop).figure!, spots = [...bubbleSpots(man, laptop.dock, 600, 386, 160)];
  expect(spots.length).toBeGreaterThan(0);
  for (const at of spots) {
    expect(at.right).toBeLessThan(man.left);
    expect(at.bottom > laptop.dock.top - 8 && at.right > laptop.dock.left).toBe(false);
  }
});
it('stays off the Empire view’s side panel, and above the two map buttons beside it', () => {
  const put = (className: string, at: DOMRect) => { const el = document.createElement('div'); el.className = className; el.getBoundingClientRect = () => at; game.append(el); return el; };
  const game = document.body.appendChild(Object.assign(document.createElement('div'), { className: 'game' }));
  for (const [width, height] of [[1000, 600], [1440, 900]] as const) {
    vi.stubGlobal('innerWidth', width); vi.stubGlobal('innerHeight', height);
    game.replaceChildren();
    put('hud-bottom-right', new DOMRect(width - 264, height - 116, 248, 104));
    put('empire-switch', new DOMRect(width - 554, height - 54, 186, 38));
    const panel = put('empire-panel', new DOMRect(width - 352, 0, 352, height));
    for (const stage of ['rest', 'speak', 'talk', 'audience'] as const) {
      const { figure, panel: words } = stageLayout(stage, readScreen()!);
      expect(figure!.left + figure!.width).toBeLessThanOrEqual(width - 352);
      if (stage !== 'audience') expect(figure!.top + figure!.height).toBeLessThanOrEqual(height - 54);
      expect(words.left).toBeGreaterThanOrEqual(0);
      expect(words.left + words.width).toBeLessThanOrEqual(width - 554);
    }
    // A pinned map card makes him smaller, or sends him away; what he says stays where it is.
    const now = (stage: Stage) => { const { result, unmount } = renderHook(() => useStage(stage)); unmount(); return result.current!; };
    const speaking = now('speak'), at = speaking.figure!, low = height - 54;
    expect(at.height).toBeGreaterThan(now('rest').figure!.height);
    const card = put('map-touch-card', new DOMRect(at.left - 100, 72, 320, low - 150 - 72));
    expect(now('speak')).toEqual({ ...speaking, figure: now('rest').figure });
    expect(now('rest').figure!.left + now('rest').figure!.width).toBeLessThanOrEqual(width - 352);
    card.getBoundingClientRect = () => new DOMRect(at.left - 100, low - 200, 320, 200);
    expect(now('speak')).toEqual({ ...speaking, figure: null });
    card.remove();
    // Full-screen workspace covers the map, so readScreen yields the standing figure (Advisor uses .in-dialog).
    panel.setAttribute('data-workspace', 'true');
    expect(readScreen()).toBeNull();
    panel.removeAttribute('data-workspace');
    // Put away, it takes no room.
    panel.setAttribute('aria-hidden', 'true');
    expect(stageLayout('rest', readScreen()!).figure).not.toBeNull();
    // On the close map his words stay off the two buttons.
    for (const stage of ['talk', 'audience'] as const) expect(stageLayout(stage, readScreen()!).panel.bottom).toBeLessThanOrEqual(height - 54);
  }
  game.remove();
  vi.unstubAllGlobals();
});
