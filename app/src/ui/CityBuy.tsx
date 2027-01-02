// Byzantium's Buy a city on a city's panel (core `buy_city`, rules 85). One block per city panel:
// - Byzantium, on a rival's city: the price (every line is on its hover, pillar 5), one primary
//   "Buy <City> (N Gold)" button that queues `Order::BuyCity` (Undo before the turn ends), and one
//   plain rule sentence; or the price, the reason it can't, and the disabled button in place;
// - the owner of a city a Byzantium could buy now: its price, so the defender/Walls counter is visible.
import { useLayoutEffect, useRef } from 'react';
import { possessiveName } from '../plural';
import { useGame } from '../store';
import { refusalLine } from '../orders';
import { thousands } from '../score';
import type { CityView, Order, PlayerView } from '../types';
import { empireOfPlayer } from '../empires';
import { revealBelowStickyHead } from './cityPanelScroll';
import { BreakdownTable, Icon } from './bits';
import { Amount, Amounts } from './Amounts';
import { Tip } from './Tip';
import { useConnectionOver } from './turnLead';
import {
  PRIOR_PURCHASE_PERCENT, buyChoice, buyIsPrimary, myCityBuy, priceLines, publicCityBuy,
  renameSeats, withBuy, withoutBuy,
} from '../buyCity';
import { buyCityMissionConflict } from '../orderConflicts';
import './CityBuy.css';

const NO_ORDERS: Order[] = [];

/** The buy button's choice lives with the rule's other words (buyCity.ts); re-exported for the panels and tests. */
export { buyChoice, buyIsPrimary };

export function CityBuy({ view, city }: { view: PlayerView; city: CityView }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? NO_ORDERS, errors = useGame((s) => s.errors[s.seat]);
  // Once an online connection is over, the banner's Rejoin is the primary.
  const quiet = useConnectionOver();
  const button = useRef<HTMLDivElement>(null);
  const buyable = !!myCityBuy(view, city) && !city.is_capital && !city.original_capital;
  // Opening a rival's buyable city: the buy button is the panel's primary, so bring it whole into view, below the sticky head.
  useLayoutEffect(() => {
    const el = button.current, scroller = el?.closest<HTMLElement>('.city-panel');
    if (!el || !scroller || !buyable) return;
    const over = el.getBoundingClientRect().bottom - scroller.getBoundingClientRect().bottom;
    if (over > 0) scroller.scrollTop += over + 8;
    revealBelowStickyHead(scroller, el);
  }, [city.id, buyable]);
  const buy = myCityBuy(view, city);
  const choice = buyChoice(view, city, orders, errors);
  if (choice && buy) {
    if (choice.never) return <section className="city-buy" data-testid="city-buy"><p className="muted city-buy-never">Not for sale: {renameSeats(view, buy.blocker ?? `${city.name} is a capital`)}.</p></section>;
    const edit = useGame.getState().editOrders;
    const buyNow = () => edit((os) => withBuy(os, city.id));
    const undo = () => edit((os) => withoutBuy(os));
    const owner = empireOfPlayer(view, city.owner);
    const label = `Buy ${city.name} (${thousands(choice.price)} Gold)`;
    const missionConflict = buyCityMissionConflict(view, city.id, orders, errors);
    return <section className="city-buy" data-testid="city-buy">
      <Tip as="div" content={<BreakdownTable b={{ total: buy.price, parts: priceLines(buy.breakdown) }} title={`Price of ${city.name}`} unit="Gold" />}>
        <div className="city-buy-title"><Icon name="yield-gold" size={16} /> Buy for <Amount n={choice.price} unit="Gold" /></div>
      </Tip>
      {choice.reason && !choice.queued && <p className="city-buy-why" role="note" data-testid="buy-city-why">{choice.reason}.</p>}
      {missionConflict && <p className="city-buy-refused city-buy-mission-warning" role="alert" data-testid="buy-city-mission-warning"><Icon name="ui-alert" size={13} className="ui-mark" /> {missionConflict.text}</p>}
      <div ref={button} className="foreign-city-buttons">
        <button className={`btn${choice.reason || choice.queued || quiet ? '' : ' primary'}`} data-testid="buy-city-offer"
          aria-pressed={choice.queued && !choice.refused} disabled={!!choice.refused || (!!choice.reason && !choice.queued)} onClick={choice.queued ? undo : buyNow}>
          {choice.queued && !choice.refused ? <><Icon name="ui-check" size={13} className="ui-mark" label="Queued" /> {label}</> : label}
        </button>
      </div>
      {choice.refused && <p className="city-buy-refused" role="alert" data-testid="buy-city-refused"><Icon name="ui-alert" size={13} className="ui-mark" /> Can’t buy {city.name}. <Amounts text={refusalLine(choice.refused)} /> <button className="link" onClick={undo}>Undo</button></p>}
      {choice.queued && !choice.refused && <p className="city-buy-queued" data-testid="buy-city-queued">Queued: {city.name} becomes yours when the turn ends. <button className="link" onClick={undo}>Undo</button></p>}
      {!choice.reason && !choice.refused && <p className="city-buy-rule">The Gold goes to {owner}. Each city you buy raises future prices by {PRIOR_PURCHASE_PERCENT}%.</p>}
    </section>;
  }
  // The owner's own city that a Byzantium could buy now: its price, and how to raise it.
  const pub = city.owner === view.me ? publicCityBuy(view, city.id) : undefined;
  if (pub) {
    const buyer = empireOfPlayer(view, pub.buyer);
    return <section className="city-buy owner" data-testid="city-buy-owner">
      <Tip as="div" content={<BreakdownTable b={{ total: pub.price, parts: priceLines(pub.breakdown) }} title={`${possessiveName(buyer)} price for ${city.name}`} unit="Gold" />}>
        <p className="city-buy-detail"><Icon name="yield-gold" size={14} /> <Amounts text={`${buyer} can buy this city for ${thousands(pub.price)} Gold.`} /></p>
      </Tip>
      <p className="city-buy-options">Military units in or next to it and Walls raise the price.</p>
    </section>;
  }
  return null;
}
