// Byzantium's Buy a city on a city's panel (core `buy_city`, rules 85). One block per city panel:
// - Byzantium, on a rival's city: the price (every line is on its hover, pillar 5), one primary
//   "Buy <City> (N Gold)" button that queues `Order::BuyCity` (Undo before the turn ends), and one
//   plain rule sentence; or the price, the reason it can't, and the disabled button in place;
// - the owner of a city a Byzantium could buy now: its price, so the defender/Walls counter is visible.
import { useLayoutEffect, useRef } from 'react';
import { useGame } from '../store';
import type { CityView, Order, PlayerView } from '../types';
import { empireOfPlayer } from '../empires';
import { freeGold } from '../deals';
import { revealBelowStickyHead } from './cityPanelScroll';
import { BreakdownTable, Icon } from './bits';
import { Amount, Amounts } from './Amounts';
import { Tip } from './Tip';
import {
  PRIOR_PURCHASE_PERCENT, buyBlocker, myCityBuy, priceLines, publicCityBuy, queuedBuy,
  renameSeats, withBuy, withoutBuy,
} from '../buyCity';
import './CityBuy.css';

const NO_ORDERS: Order[] = [];

/**
 * What the buy button can do for the viewer now: buy `city` for its current price,
 * or the reason it can't (said once, in place). `free` is the Gold left after this turn's other orders.
 */
export function buyChoice(view: PlayerView, city: CityView, orders: readonly Order[]): { price: number; gold: number; free: number; reason: string | null; queued: boolean; never: boolean } | null {
  const buy = myCityBuy(view, city.id);
  if (!buy) return null;
  const mine = queuedBuy(orders);
  const queued = mine?.city === city.id;
  // A capital is never for sale: the panel says so in one quiet line, with no price or button.
  const never = city.is_capital || !!city.original_capital;
  const free = freeGold(view, withoutBuy(orders));
  let reason = buy.blocker ? buyBlocker(view, city, buy) : null;
  if (!reason && !queued) {
    if (mine) reason = `Already buying ${view.cities.find((c) => c.id === mine.city)?.name ?? 'another city'}: one purchase per turn`;
    else if (free < buy.price) reason = `Needs ${buy.price} Gold: you have ${Math.max(0, free)} after this turn's other orders`;
  }
  return { price: buy.price, gold: buy.price, free, reason, queued, never };
}

/** Whether the selected city's purchase is the screen's primary action (the turn's call to action steps back). */
export const buyIsPrimary = (view: PlayerView, city: CityView, orders: readonly Order[]): boolean => {
  const c = buyChoice(view, city, orders);
  return !!c && !c.never && !c.reason && !c.queued;
};

export function CityBuy({ view, city }: { view: PlayerView; city: CityView }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? NO_ORDERS;
  const button = useRef<HTMLDivElement>(null);
  const buyable = !!myCityBuy(view, city.id) && !city.is_capital && !city.original_capital;
  // Opening a rival's buyable city: the buy button is the panel's primary, so bring it whole into view, below the sticky head.
  useLayoutEffect(() => {
    const el = button.current, scroller = el?.closest<HTMLElement>('.city-panel');
    if (!el || !scroller || !buyable) return;
    const over = el.getBoundingClientRect().bottom - scroller.getBoundingClientRect().bottom;
    if (over > 0) scroller.scrollTop += over + 8;
    revealBelowStickyHead(scroller, el);
  }, [city.id, buyable]);
  const buy = myCityBuy(view, city.id);
  const choice = buyChoice(view, city, orders);
  if (choice && buy) {
    if (choice.never) return <section className="city-buy" data-testid="city-buy"><p className="muted city-buy-never">Not for sale: {renameSeats(view, buy.blocker ?? `${city.name} is a capital`)}.</p></section>;
    const edit = useGame.getState().editOrders;
    const buyNow = () => edit((os) => withBuy(os, city.id));
    const undo = () => edit((os) => withoutBuy(os));
    const owner = empireOfPlayer(view, city.owner);
    const label = `Buy ${city.name} (${choice.price} Gold)`;
    return <section className="city-buy" data-testid="city-buy">
      <Tip as="div" content={<BreakdownTable b={{ total: buy.price, parts: priceLines(buy.breakdown) }} title={`Price of ${city.name}`} unit="Gold" />}>
        <div className="city-buy-title"><Icon name="yield-gold" size={16} /> Buy for <Amount n={choice.price} unit="Gold" /></div>
      </Tip>
      {choice.reason && !choice.queued && <p className="city-buy-why" role="note" data-testid="buy-city-why">{choice.reason}.</p>}
      <div ref={button} className="foreign-city-buttons">
        <button className={`btn${choice.reason || choice.queued ? '' : ' primary'}`} data-testid="buy-city-offer"
          aria-pressed={choice.queued} disabled={!!choice.reason && !choice.queued} onClick={choice.queued ? undo : buyNow}>
          {choice.queued ? <><Icon name="ui-check" size={13} className="ui-mark" label="Queued" /> {label}</> : label}
        </button>
      </div>
      {choice.queued && <p className="city-buy-queued" data-testid="buy-city-queued">Queued: {city.name} becomes yours when the turn ends. <button className="link" onClick={undo}>Undo</button></p>}
      {!choice.reason && <p className="city-buy-rule">The Gold goes to {owner}. Each city you buy raises future prices by {PRIOR_PURCHASE_PERCENT}%.</p>}
    </section>;
  }
  // The owner's own city that a Byzantium could buy now: its price, and how to raise it.
  const pub = city.owner === view.me ? publicCityBuy(view, city.id) : undefined;
  if (pub) {
    const buyer = empireOfPlayer(view, pub.buyer);
    return <section className="city-buy owner" data-testid="city-buy-owner">
      <Tip as="div" content={<BreakdownTable b={{ total: pub.price, parts: priceLines(pub.breakdown) }} title={`${buyer}'s price for ${city.name}`} unit="Gold" />}>
        <p className="city-buy-detail"><Icon name="yield-gold" size={14} /> <Amounts text={`${buyer} can buy this city for ${pub.price} Gold.`} /></p>
      </Tip>
      <p className="city-buy-options">Military units in or next to it and Walls raise the price.</p>
    </section>;
  }
  return null;
}
