// The three things you can do to a mission: begin or move it, stop it, and take back this turn's order. All are free and
// count from the click; each gives its orders together (plan.ts) with one line and Undo over the map.
import { itemName } from '../data';
import { answerDecision } from '../notice';
import { feel } from '../feel';
import { useGame } from '../store';
import type { Faction } from '../types';
import { allDone, refusedNotice, type CityChoice, type MissionNode, type Slot } from './model';
import { beginIn, stopIn, withoutMission } from './plan';

/** The notice follows its mission: online the game can refuse the order after the click. */
function told({ chapter, route }: Slot): void {
  const slot = { chapter, route };
  useGame.setState((s) => ({ notice: s.notice && { ...s.notice, mission: slot } }));
  const s = useGame.getState(), view = s.views?.[s.seat];
  if (view && refusedNotice(view, s.orders[s.seat] ?? [], slot)) feel.invalid(); else feel.queue();
}

export function beginMission(node: MissionNode, city: CityChoice, faction: Faction | undefined, target?: number): boolean {
  const first = city.next ? `, starting with ${itemName(city.next, faction)}` : '';
  const said = allDone(city.deeds) ? `“${node.text.name}” is all done in ${city.name}. It scores next turn.` : node.text.wonder !== undefined && !city.deeds?.[node.text.wonder]?.done ? `${city.name} takes on “${node.text.name}”${first}.${city.wonders?.length ? ' Choose a wonder now.' : ''}`
    : `${city.name} works on “${node.text.name}”${first}.`;
  const done = answerDecision(said, (orders, view, stops) => beginIn(orders, view, node, city.city, stops, target));
  if (done) told(node);
  return done;
}
export function stopMission(node: MissionNode): void {
  if (answerDecision(`“${node.text.name}” stopped.`, (orders, view, stops) => stopIn(orders, view, node, stops))) told(node);
}
export function cancelMission(node: MissionNode): void {
  useGame.getState().editOrders((orders, view, stops) => withoutMission(orders, view, node, stops));
  feel.select();
}
