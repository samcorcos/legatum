// The production orders the phone's city tray, build detail and city page give, worded and guarded as the old city
// panel gives them (ui/CityPanel.tsx): replacing a build and buying name what happened with Undo (G17), a full queue
// refuses, a tile-placed build asks for its tile on the map first.
import { useEffect, useRef, useState } from 'react';
import { setCityAutomation } from '../../automation';
import { itemKey, sameItem } from '../../data';
import { feel } from '../../feel';
import { hexEq } from '../../hex';
import { answerDecision } from '../../notice';
import { cityAfterMission, handPickNote } from '../../missions/model';
import { effectiveProduction, productionQueue, queueAfterBuild, setProductionQueue, toggleBuy } from '../../orders';
import { useGame } from '../../store';
import { playerQueue } from '../../provinces';
import { pendingDecisions } from '../../turnFlow';
import type { BuildingKind, CityView, ImprovementKind, PlayerView, ProductionItem } from '../../types';
import { itemLabel, queueAfterStop } from './cityCards';

/** The queue holds at most this many items (core `cities::MAX_QUEUE`). */
export const QUEUE_MAX = 50;

export function useCityOrders(city: CityView, view: PlayerView) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const editOrders = useGame((s) => s.editOrders);
  const d = cityAfterMission(view, city, orders).detail!;
  const queue = productionQueue(orders, city.id, d.producing, d.production_queue);
  const producing = effectiveProduction(orders, city.id, d.producing);
  const name = (item: ProductionItem) => itemLabel(view, city, item);
  /** "Queued #2" on the button just pressed, for a moment. */
  const [flash, setFlash] = useState<{ key: string; label: string } | null>(null);
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  const say = (key: string, label: string) => { setFlash({ key, label }); window.clearTimeout(timer.current); timer.current = window.setTimeout(() => setFlash(null), 1500); };
  const standingQueue = [...(d.producing ? [d.producing] : []), ...(d.production_queue ?? [])];
  const changeQueue = (items: ProductionItem[]) => editOrders((o) => setProductionQueue(o, city.id, playerQueue(city, queue, items), standingQueue), 'queue');

  /** Build completes the city's decision: the turn moves on to the next one, as the old panel's Build did. */
  const advance = () => {
    const s = useGame.getState();
    const pending = pendingDecisions(view, s.orders[s.seat] ?? [], s.errors[s.seat] ?? [], s);
    if (pending.some((decision) => decision.kind === 'city' && decision.id === city.id)) return;
    s.nextDecision();
    if (!pending.length) s.select(null);
  };
  /** True when it replaced the current build: that shows the notice with Undo, so the turn does not move on past it. */
  const build = (item: ProductionItem): boolean => {
    const next = queueAfterBuild(queue, producing, item);
    if (producing && !sameItem(producing, item)) {
      answerDecision(`${city.name} now builds ${name(item)} instead of ${name(producing)}.${handPickNote(view, city.id, orders, item)}`, (o) => setProductionQueue(o, city.id, next, standingQueue), undefined, 'queue');
      return true;
    }
    changeQueue(next);
    return false;
  };
  const append = (items: ProductionItem[], key: string) => {
    const room = Math.max(0, QUEUE_MAX - queue.length);
    const added = items.slice(0, room);
    if (!added.length) { say(key, 'Queue full'); feel.invalid(); return; }
    const next = [...queue, ...added];
    changeQueue(next);
    const count = next.filter((q) => sameItem(q, added[0])).length;
    say(key, added.length > 1 ? `Queued ${added.length}` : count > 1 ? `Queued ×${count}` : `Queued #${next.length}`);
  };
  const buy = (item: ProductionItem, price: number | null) => answerDecision(
    `Buying ${name(item)} in ${city.name}${price === null ? '' : ` for ${price} Gold`}.`, (o) => toggleBuy(o, city.id, item), undefined, 'purchase');
  const cancelBuy = (item: ProductionItem) => editOrders((o) => toggleBuy(o, city.id, item));

  /** A tile-placed build (a world wonder, the Yam Relay Station) lights its tiles on the map; a tap there previews a tile
   * (`preview`, priced in the aim tray), and a second tap or the tray's button gives the order (map/tilePickers.ts). */
  const place = (building: BuildingKind, intent: 'build' | 'queue' | 'buy') => {
    if (intent === 'queue' && queue.length >= QUEUE_MAX) { say(`w:${building}`, 'Queue full'); return; }
    const s = useGame.getState();
    s.set({ place: { city: city.id, building, intent, pick: null, preview: null } });
    s.jumpTo(city.pos);
    feel.select();
  };
  /** A terrain improvement with several free tiles: they light on the map, and the tile tapped (then tapped again, or
   * the aim tray's button) takes the order (trays/TileAim.tsx). */
  const placeImprovement = (improvement: ImprovementKind, intent: 'build' | 'queue' | 'buy') => {
    if (intent === 'queue' && queue.length >= QUEUE_MAX) { say(`i:${improvement}`, 'Queue full'); return; }
    const s = useGame.getState();
    s.set({ place: { city: city.id, building: null, improvement, intent, pick: null, preview: null } });
    s.jumpTo(city.pos);
    feel.select();
  };
  const buyTile = () => {
    const s = useGame.getState();
    s.set({ place: { city: city.id, building: null, intent: 'tile', pick: null, preview: null } });
    s.jumpTo(city.pos);
    feel.select();
  };

  // The tile picked on the map becomes the order the placement was opened for.
  const pick = useGame((s) => (s.place?.city === city.id ? s.place.pick : null));
  const latest = useRef({ build, append, buy });
  latest.current = { build, append, buy };
  useEffect(() => {
    const s = useGame.getState(), placing = s.place;
    if (!pick || !placing || placing.city !== city.id) return;
    const o = placing.improvement ? d.options.find((x) => x.item.kind === 'Improvement' && x.item.improvement === placing.improvement && hexEq(x.item.tile, pick))
      : placing.building ? d.options.find((x) => x.item.kind === 'Wonder' && x.item.building === placing.building && hexEq(x.item.tile, pick)) : undefined;
    s.set({ place: null });
    if (!o) return;
    if (placing.intent === 'queue') latest.current.append([o.item], itemKey(o.item));
    else if (placing.intent === 'buy') latest.current.buy(o.item, null);
    else latest.current.build(o.item);
  }, [pick]); // eslint-disable-line react-hooks/exhaustive-deps

  const stop = () => changeQueue(queueAfterStop(city, queue));
  const remove = (index: number) => changeQueue(queue.filter((_, j) => j !== index));
  const moveUp = (index: number) => {
    const next = [...queue], prev = next[index - 1], cur = next[index];
    if (!prev || !cur) return;
    next[index - 1] = cur; next[index] = prev;
    changeQueue(next);
  };
  const resume = () => changeQueue(queue);
  const automate = (on: boolean) => editOrders((list) => setCityAutomation(list, city.id, on ? 'Economy' : null));

  return {
    queue, producing, flash, full: queue.length >= QUEUE_MAX,
    /** Build: replacing the current build shows the notice with Undo; otherwise the turn moves on (a wonder waits for its tile). */
    build: (item: ProductionItem) => { if (!build(item) && item.kind !== 'Wonder') advance(); },
    append, buy, cancelBuy, place, placeImprovement, buyTile, stop, remove, moveUp, resume, automate,
  };
}

export type CityOrders = ReturnType<typeof useCityOrders>;
