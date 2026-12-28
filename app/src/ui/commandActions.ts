import { requestReady } from '../turnReady';
import { useGame, type State } from '../store';
import type { Destination } from './commandDestinations';

/** What the menu can do now. The menu and the command bar both show these. */
export interface MenuAction { id: 'save' | 'load' | 'pause' | 'feedback' | 'exit'; label: string; aliases: string; run(): void }

/** Other words a player may type for an order, by the first words of its button. */
const WORDS: [start: string, words: string][] = [
  ['Fortify', 'defend guard hold stay'], ['Sleep', 'wait stay'], ['Heal', 'rest recover'], ['Skip this turn', 'wait pass nothing'],
  ['Auto-explore', 'explore scout automatic'], ['Found city', 'settle colony'], ['Ranged Attack', 'shoot fire bombard'], ['Upgrade', 'improve modernise'],
  ['Auto-fire', 'shoot automatic'], ['Pillage', 'raid burn'], ['Disband', 'delete remove dismiss'], ['Move', 'go walk attack charge'], ['Equip Siege', 'walls'],
  ['Cancel order', 'undo'], ['Strike', 'attack bomb'], ['Rebase', 'move base'], ['Build', 'produce train make'], ['Buy a tile', 'purchase land border'], ['Buy', 'purchase'],
  ['Automate', 'automatic governor'], ['Raze city', 'destroy burn'],
];
const CITY = new Set(['Build', 'Buy a tile', 'Buy', 'Automate', 'Raze city']);
const starts = (label: string, start: string) => label.toLowerCase().startsWith(start.toLowerCase());
const text = (el: Element | null | undefined) => (el?.textContent ?? '').replace(/\s+/g, ' ').trim();

function nameOf(button: HTMLButtonElement): string {
  const label = button.getAttribute('aria-label');
  if (label) return label;
  const copy = button.cloneNode(true) as Element;
  for (const key of copy.querySelectorAll('kbd, svg')) key.remove();
  return text(copy);
}

const isOff = (button: HTMLButtonElement) => button.disabled || button.getAttribute('aria-disabled') === 'true';
const pressable = (button: HTMLButtonElement) => button.isConnected && button.checkVisibility?.() !== false;

/**
 * The buttons on the selected unit's or city's card and the faction goal, as they stand. Choosing one presses that very
 * button, so an order given here has the same check and the same confirmation, and a new button is listed by itself.
 * A confirmation's own buttons are left out: it is answered where its warning shows. So is turning off what is already on.
 */
function cardActions(current: () => boolean): Destination[] {
  return [...document.querySelectorAll<HTMLButtonElement>('.unit-panel button, .city-panel button, .goal-action button')].flatMap((button) => {
    const label = nameOf(button);
    if (button.matches('.ask-city') || button.closest('[role="alertdialog"]') || !/\p{L}{2}/u.test(label) || !pressable(button)) return [];
    const on = button.getAttribute('aria-pressed') === 'true';
    const off = on || isOff(button);
    const why = on ? 'Already chosen. To change it, use the button on the card.' : off ? button.getAttribute('aria-description') || text(document.getElementById(button.getAttribute('aria-describedby') ?? '')) || "You can't do this now." : '';
    return [{
      label, detail: button.closest('.goal-action') ? 'Faction goal' : button.closest('.city-panel') ? 'Selected city' : 'Selected unit',
      aliases: WORDS.find(([start]) => starts(label, start))?.[1] ?? '', text: why ? [why] : undefined, stays: off, order: !off,
      // The card may have moved on since the bar read it: press only the button the player chose.
      go: () => { if (!off && current() && pressable(button) && !isOff(button) && button.getAttribute('aria-pressed') !== 'true' && nameOf(button) === label) button.click(); },
    }];
  });
}

/** Everything the player can do now, then what they can't do yet, with what it needs. */
export function actions(s: State, menu: readonly MenuAction[]): Destination[] {
  const view = s.views?.[s.seat];
  if (!view) return [];
  const rows: Destination[] = menu.map(({ label, aliases, run }) => ({ label, detail: 'Menu', aliases, order: true, go: run }));
  const ready = !!s.ready[s.seat];
  const chosen = (now: State) => now.selection && 'id' in now.selection ? now.selection.kind + now.selection.id : '';
  const current = () => {
    const now = useGame.getState();
    return now.seat === s.seat && now.views?.[now.seat] === view && !!now.ready[now.seat] === ready && chosen(now) === chosen(s);
  };
  const online = s.client?.kind === 'remote';
  rows.unshift({ label: ready ? 'Keep planning' : !online && s.humans.length === 1 ? 'End turn' : 'Ready', detail: 'This Turn',
    aliases: 'end turn next finish done submit', order: true, go: () => { if (current()) requestReady(s.seat); } });
  if (s.canPing()) rows.push({ label: 'Ping a tile', detail: 'For your teammate', aliases: 'mark point show', order: true, go: () => s.setPingMode(true) });
  // Two buttons of one name do one thing: a queued purchase can be cancelled in two places.
  const card = cardActions(current).filter((a, i, all) => all.findIndex((b) => b.label === a.label) === i);
  rows.push(...card);
  const later = (label: string, detail: string, aliases: string, needs: string) =>
    rows.push({ label, detail, aliases, topic: true, text: [needs], stays: true, go: () => {} });
  if (!menu.some((a) => a.id === 'pause')) later('Pause the game', 'Online games', 'resume stop break',
    online ? 'The game can’t be paused right now.' : 'There is no need to pause here: the next turn waits until you end this one.');
  if (!menu.some((a) => a.id === 'save')) later('Save to file', 'Menu', 'download export', 'Only the host can save an online game.');
  for (const [start, words] of WORDS) {
    if (card.some((a) => starts(a.label, start))) continue;
    const city = CITY.has(start), selected = city ? s.selection?.kind === 'city' : s.selection?.kind === 'unit' || s.selection?.kind === 'air';
    later(start, city ? 'City order' : 'Unit order', words,
      selected ? `The selected ${city ? 'city' : 'unit'} can’t do this now.` : `Select ${city ? 'a city' : 'a unit'} first.`);
  }
  return rows;
}
