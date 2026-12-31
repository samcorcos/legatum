import { requestReady } from '../turnReady';
import { useGame, type State } from '../store';
import type { Destination } from './commandDestinations';

/** What the menu can do now. The menu and the command bar both show these. */
export interface MenuAction { id: 'save' | 'load' | 'pause' | 'feedback' | 'sendFeedback' | 'end' | 'exit'; label: string; aliases: string; run(): void }

/**
 * The orders a player gives by name, by the first words of their buttons, with other words for them. Only these run on Enter
 * (`mustPick`); every other button on a card is found, but picked.
 */
const WORDS: [start: string, words: string][] = [
  ['Fortify', 'defend guard hold stay'], ['Sleep', 'wait stay'], ['Heal', 'rest recover'], ['Skip this turn', 'wait pass nothing'],
  ['Auto-explore', 'explore scout automatic'], ['Found city', 'settle colony'], ['Ranged Attack', 'shoot fire bombard'], ['Upgrade', 'improve modernise'],
  ['Auto-fire', 'shoot automatic'], ['Pillage', 'raid burn'], ['Disband', 'delete remove dismiss'], ['Move', 'go walk attack charge'], ['Equip Siege', 'walls'], ['Remove Siege', 'free iron unequip'],
  ['Cancel order', 'undo'], ['Strike', 'attack bomb'], ['Rebase', 'move base'], ['Build', 'produce train make'], ['Buy a tile', 'purchase land border'], ['Buy', 'purchase'], ['Cancel buying', 'undo refund'],
  ['Automate', 'automatic governor'], ['Raze city', 'destroy burn'],
];
/** The rest are a unit's: "Move Archer up" in a city's queue is no attack. */
const CITY = new Set(['Build', 'Buy a tile', 'Buy', 'Cancel buying', 'Automate', 'Raze city']);
const starts = (label: string, start: string) => label.toLowerCase().startsWith(start.toLowerCase());
const text = (el: Element | null | undefined) => (el?.textContent ?? '').replace(/\s+/g, ' ').trim();

/** Choices on a card name only the thing chosen: a target, a city, a promotion. Here each says what choosing it does. */
const CHOICES: [selector: string, does: string][] = [['.air-rebase-targets .air-target', 'Rebase to'], ['.air-target', 'Strike'], ['.promote-choice', 'Promote to']];

function nameOf(button: HTMLButtonElement): string {
  if (button.dataset.command) return button.dataset.command;
  const choice = CHOICES.find(([selector]) => button.matches(selector));
  if (choice) return choice[1] + ' ' + text(button.firstElementChild);
  const group = button.closest('[role="radiogroup"]')?.getAttribute('aria-label');
  const copy = button.cloneNode(true) as Element;
  for (const key of copy.querySelectorAll('kbd, svg, [aria-hidden="true"]')) key.remove();
  return (group ? group + ': ' : '') + (button.getAttribute('aria-label') || text(copy));
}

const SELECTED_CITY = 'Selected city';
const isOn = (button: HTMLButtonElement) => button.getAttribute('aria-pressed') === 'true' || button.getAttribute('aria-checked') === 'true';
const isOff = (button: HTMLButtonElement) => button.disabled || button.getAttribute('aria-disabled') === 'true';
const pressable = (button: HTMLButtonElement) => button.isConnected && button.checkVisibility?.() !== false;

/**
 * The buttons on the selected unit's or city's card and the faction goal, as they stand. Choosing one presses that very
 * button, so an order given here has the same check and the same confirmation, and a new button is listed by itself.
 * A confirmation's own buttons are left out: it is answered where its warning shows. So is turning off what is already on.
 */
function cardActions(current: () => boolean): (Destination & { command?: string })[] {
  return [...document.querySelectorAll<HTMLButtonElement>('.unit-panel button, .city-panel button, .goal-action button')].flatMap((button) => {
    const label = nameOf(button);
    if (button.matches('.ask-link') || button.closest('[role="alertdialog"]') || !/\p{L}{2}/u.test(label) || !pressable(button)) return [];
    const on = isOn(button);
    const off = on || isOff(button);
    const why = on ? 'Already chosen. To change it, use the button on the card.' : off ? button.getAttribute('aria-description') || text(document.getElementById(button.getAttribute('aria-describedby')?.split(' ')[0] ?? '')) || "You can't do this now." : '';
    const detail = button.closest('.goal-action') ? 'Mission' : button.closest('.city-panel') ? SELECTED_CITY : 'Selected unit';
    const choice = CHOICES.some(([selector]) => button.matches(selector));
    // A mission's line only opens its page, whatever its name: "Buy back the oil" is no purchase.
    const command = choice || detail === 'Mission' || button.matches('.cp-mission') ? undefined : WORDS.find(([start]) => starts(label, start) && CITY.has(start) === (detail === SELECTED_CITY));
    // What a target, a promotion or an improvement would do and cost, beside its name.
    const does = (choice ? [...button.children].slice(1).map(text)
      : button.dataset.command ? [text(button.querySelector('small')), button.closest('.improve-row')?.querySelector('.improve-cost')?.getAttribute('aria-label') ?? ''] : []).filter(Boolean).join(' · ');
    return [{
      label, detail, command: command?.[0], aliases: command?.[1] ?? '', text: why || does ? [why || does] : undefined, stays: off, order: !off,
      pick: !command,
      // The card may have moved on since the bar read it: press only the button the player chose.
      go: () => { if (!off && current() && pressable(button) && !isOff(button) && !isOn(button) && nameOf(button) === label) button.click(); },
    }];
  });
}

/** Everything the player can do now, then what they can't do yet, with what it needs. */
export function actions(s: State, menu: readonly MenuAction[]): Destination[] {
  const view = s.views?.[s.seat];
  if (!view) return [];
  const rows: Destination[] = menu.map(({ id, label, aliases, run }) => ({ label, detail: 'Menu', aliases, order: true, pick: id === 'exit' || id === 'feedback', go: run }));
  const ready = !!s.ready[s.seat];
  const chosen = (now: State) => now.selection && 'id' in now.selection ? now.selection.kind + now.selection.id : '';
  const current = () => {
    const now = useGame.getState();
    return now.seat === s.seat && now.views?.[now.seat] === view && !!now.ready[now.seat] === ready && chosen(now) === chosen(s);
  };
  const online = s.client?.kind === 'remote';
  rows.unshift({ label: ready ? 'Keep planning' : !online && s.humans.length === 1 ? 'End turn' : 'Ready', detail: 'This Turn',
    // Ready ends your turn, so "end turn" is its name too; taking Ready back is the opposite.
    ...(ready ? { aliases: 'unready undo change orders' } : { name: 'End turn', aliases: 'next finish done submit ready' }), order: true, go: () => { if (current()) requestReady(s.seat); } });
  if (s.canPing()) rows.push({ label: 'Ping a tile', detail: 'For your teammate', aliases: 'mark point show', order: true, go: () => s.setPingMode(true) });
  if (s.canPin()) rows.push({ label: 'Pin cities', detail: 'On the map', aliases: 'pins map tacks', order: true, go: () => s.setPinMode(true) });
  const card = cardActions(current).flatMap((a, _, all) => {
    const same = all.filter((b) => b.label === a.label), nth = same.indexOf(a);
    if (same.length === 1) return [a];
    // A queued purchase can be cancelled in two places. Any others are different things, as two Archers in a queue are.
    return a.label.startsWith('Cancel buying') ? nth ? [] : [a] : [{ ...a, detail: `${a.detail} · ${nth + 1} of ${same.length}` }];
  });
  rows.push(...card);
  const later = (label: string, detail: string, aliases: string, needs: string) =>
    rows.push({ label, detail, aliases, topic: true, text: [needs], stays: true, go: () => {} });
  if (ready) later('End turn', 'This Turn', 'next finish done submit ready', 'You are Ready. The turn ends when every player is.');
  if (!menu.some((a) => a.id === 'pause')) later('Pause the game', 'Online games', 'pause resume stop break',
    online ? 'The game can’t be paused right now.' : 'There is no need to pause here: the next turn waits until you end this one.');
  if (!menu.some((a) => a.id === 'save')) later('Save to file', 'Menu', 'download export', 'Only the host can save an online game.');
  for (const [start, words] of WORDS) {
    const city = CITY.has(start);
    if (card.some((a) => a.command === start)) continue;
    const selected = city ? s.selection?.kind === 'city' : s.selection?.kind === 'unit' || s.selection?.kind === 'air';
    later(start, city ? 'City order' : 'Unit order', words,
      selected ? `The selected ${city ? 'city' : 'unit'} can’t do this now.` : `Select ${city ? 'a city' : 'a unit'} first.`);
  }
  return rows;
}
