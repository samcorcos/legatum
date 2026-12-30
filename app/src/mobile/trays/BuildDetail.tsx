// A build's detail (docs/design/phone-native/02-spec.md, section 8, Build detail): tapping a card swaps the city tray's
// content for the item. Its painting, name and class in words, its stats as icon-and-number tiles, one line of effect.
// While the city is idle, Build is the one filled button; while it is making something, + Queue is, and Build now
// (which sets the work in progress aside) is quiet: the filled button never throws work away. Buy stays quiet; an item
// not available yet shows only why (and + Queue when it can wait behind what it needs). Replacing a build or buying names what happened with Undo (G17).
import { useMemo } from 'react';
import { tileWhere } from '../../cityTileBuy';
import { isNoGoldPlayer, sameItem } from '../../data';
import { feel } from '../../feel';
import { tombOnAfterOrders } from '../../goalCities';
import { useGame } from '../../store';
import type { CityView, PlayerView } from '../../types';
import { savingWarning } from '../../missions/model';
import { Icon, Tip, YieldIcon } from '../../ui/index';
import { purchasePreviews } from '../../ui/productionPurchases';
import { LineIcon } from '../kit/lineIcons';
import { showsWhereToBuild, whereToBuild } from '../../whereToBuild';
import { detailFacts, greatWork, shortBuyWhy, type BuildCard } from './cityCards';
import { ItemPicture } from './CityTray';
import { QUEUE_MAX, type CityOrders } from './useCityOrders';

export function BuildDetail({ card, city, view, act, onBack, onWhere }: { card: BuildCard; city: CityView; view: PlayerView; act: CityOrders; onBack: () => void; onWhere?: () => void }) {
  const client = useGame((s) => s.client);
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const errors = useGame((s) => s.errors[s.seat]) ?? [];
  const faction = view.players.find((p) => p.id === city.owner)?.faction;
  const purchases = useMemo(() => purchasePreviews(client, city, view, orders, errors), [client, city, view, orders, errors]);
  const facts = detailFacts(card, view, city, orders);
  const noGold = isNoGoldPlayer(view);
  const done = view.finished;
  const active = card.state === 'active';
  const headOnly = act.queue.length === 0;
  const replacing = !!act.producing && !sameItem(act.producing, card.item);
  const site = card.item.kind === 'Wonder' ? card.item.building : null;
  // A terrain improvement with several free tiles: Build, + Queue and Buy first ask for its tile on the map.
  const aim = card.item.kind === 'Improvement' && card.tiles > 1 ? card.item.improvement : null;
  // A costly building is worth comparing across your cities (the old panel's Where to build).
  const where = useMemo(() => (card.item.kind === 'Building' && onWhere ? whereToBuild(view, card.item, orders) : null), [card.item, view, orders, onWhere]);
  const compare = !!where && showsWhereToBuild(where);

  // Build: an item not ready says why in its place; a tile-placed build asks for its tile first.
  // Walls work under attack starts and collects Production; it only can't finish yet.
  const startable = card.state === 'ready' || !!card.underAttack;
  const canBuild = !done && !active && startable;
  const build = () => {
    if (!canBuild) return;
    if (site && card.unplaced) { act.place(site, 'build'); return; }
    if (aim) { act.placeImprovement(aim, 'build'); return; }
    act.build(card.item);
    feel.commit();
    onBack();
  };
  // + Queue: a build short of materials can wait behind other work, never at the head of an empty queue.
  const canQueue = !done && (card.state !== 'notyet' || card.queueable) && !card.duplicate && !act.full && !(card.state === 'blocked' && !startable && headOnly)
    && act.queue.length + card.chain.length <= QUEUE_MAX;
  // The city is making something else: queueing behind it is the safe default.
  // While the Royal Tomb stops the city nothing is built now, so queueing is the one offer (legatum-ui). A build whose
  // progress already covers its cost still finishes, so it has turns and keeps its buttons.
  const tomb = city.owner === view.me && tombOnAfterOrders(view, orders) && !((card.option?.turns ?? -1) > 0);
  const busy = tomb || (!!act.producing && !active);
  const buildFilled = canBuild && !busy;
  const queueFilled = canQueue && (busy || card.state === 'notyet');
  const notYet = card.state === 'notyet';
  // An upgrade whose building is missing here queues behind it, with it when it is not queued yet ("+ Queue after Granary").
  const queue = () => {
    if (!canQueue) return;
    if (site && card.unplaced) act.place(site, 'queue');
    else if (aim) act.placeImprovement(aim, 'queue');
    else act.append(card.chain.length ? card.chain : [card.item], card.key);
  };
  const queueWord = card.chain.length > 1 && card.after ? `+ Queue after ${card.after}` : '+ Queue';
  const flash = act.flash?.key === card.key ? act.flash.label : null;
  const allFlash = act.flash?.key === `all:${card.key}` ? act.flash.label : null;

  const purchase = card.option ? purchases.options.get(card.key) : undefined;
  const buyable = !noGold && card.state !== 'notyet' && !greatWork(card.item) && !!purchase;
  const price = purchase?.cost ?? null;
  const buyWhy = purchase && !purchase.selected && purchase.reason ? shortBuyWhy(purchase.reason, price, purchase.gold) : null;
  const buy = () => {
    if (!purchase || done) return;
    if (purchase.selected) { act.cancelBuy(card.item); return; }
    if (buyWhy) return;
    if (site && card.unplaced) { act.place(site, 'buy'); return; }
    if (aim) { act.placeImprovement(aim, 'buy'); return; }
    act.buy(card.item, price);
    onBack();
  };

  // The one line under the buttons: why it cannot start, else what buying leaves in the treasury.
  const why = card.underAttack && !tomb ? "Can't finish under attack"
    : card.state === 'notyet' || card.state === 'blocked' ? card.why
    : active ? tomb ? 'Waits for the Royal Tomb' : `${city.name} is building it`
    : buyable && buyWhy ? buyWhy.replace(/^Need (\d+) more Gold$/, 'You need $1 more Gold to buy it.')
    : aim ? `${card.tiles} tiles to choose from on the map`
    : null;
  // Progress an earlier switch kept for this build (the old panel's "45/320 banked"); a wonder's stays with its tile.
  const kept = card.kept <= 0 || card.cost === null ? null
    : card.item.kind === 'Wonder' && card.unplaced ? `${card.kept} of ${card.cost} kept on ${tileWhere(view, city, card.item.tile)}`
    : `${card.kept} of ${card.cost} kept from before`;
  const after = buyable && !buyWhy && price !== null && !purchase!.selected ? `${purchase!.gold.toLocaleString('en-US')} → ${(purchase!.gold - price).toLocaleString('en-US')} Gold if you buy` : null;

  const saving = buyable && !buyWhy ? savingWarning(view, orders) : null;

  return (
    <section className="m-fl m-tray m-build" data-testid="build-detail" data-advisor-detail="" data-item={card.key} aria-label={card.name}>
      <div className="m-th">
        <button type="button" className="m-x m-back" aria-label={`Back to ${city.name}`} data-testid="build-detail-back" onClick={onBack}><LineIcon name="back" size={20} /></button>
        <h2>{card.name}</h2>
        <span className="m-grow" />
        <button type="button" className="m-x" aria-label={`Close ${city.name}`} onClick={() => useGame.getState().select(null)}><Icon name="ui-cross" size={16} /></button>
      </div>
      <div className="m-build-body">
        <ItemPicture item={card.item} faction={faction} size={84} className="m-build-pic" />
        <div className="m-build-facts">
          <span className="m-mut m-build-class">{facts.classLine}{card.where && card.item.kind !== 'Improvement' ? ` · ${card.where}` : ''}</span>
          <div className="m-tiles m-build-tiles">
            {facts.tiles.map((t) => (
              <Tip key={t.key} className="m-tile" content={t.tip} summary={t.tip}>
                <span className="m-tile-num">{t.yieldIcon ? <YieldIcon k={t.yieldIcon} size={15} /> : t.icon === 'turns' || t.icon === 'grow' ? <LineIcon name={t.icon} size={16} /> : <Icon name={t.icon} size={15} />}<b className={t.bad ? 'm-neg' : undefined}>{t.value}</b></span>
                {t.word && <span className="m-sr">{t.word}</span>}
              </Tip>
            ))}
          </div>
          <p className="m-build-effect" data-testid="build-effect">{facts.effect}</p>
        </div>
      </div>
      <div className="m-build-acts" data-advisor-actions="">
        {!notYet && !tomb && <button type="button" className={`m-btn${buildFilled ? ' pri' : ''} grow`} data-primary-action={buildFilled || undefined} data-advisor-action="build" data-testid="build-now"
          aria-label={`${replacing ? 'Build now' : 'Build'} ${card.name}`} disabled={!canBuild} onClick={build}>{active ? 'Building' : replacing && startable ? 'Build now' : 'Build'}</button>}
        {(!notYet || card.queueable) && <button type="button" className={`m-btn${queueFilled ? ' pri' : ''} grow`} data-primary-action={queueFilled || undefined} data-advisor-action="queueBuild" data-testid="build-queue" aria-label={card.chain.length > 1 && card.after ? `Queue ${card.name} after ${card.after}` : `Queue ${card.name}`} disabled={!canQueue} onClick={queue}>
          {flash ?? (card.duplicate ? 'Queued' : act.full ? 'Queue full' : queueWord)}
        </button>}
        {buyable && <button type="button" className={`m-btn grow${purchase!.selected ? ' on' : ''}`} data-advisor-action="buyItem" data-testid="build-buy" aria-pressed={purchase!.selected}
          aria-label={purchase!.selected ? `Cancel buying ${card.name}` : `Buy ${card.name}${price === null ? '' : ` for ${price} Gold`}`} disabled={done || (!purchase!.selected && !!buyWhy)} onClick={buy}>
          {purchase!.selected ? <><Icon name="ui-check" size={13} /> Buying</> : <>Buy{price !== null && <> <YieldIcon k="gold" size={13} />{price.toLocaleString('en-US')}</>}</>}
        </button>}
      </div>
      {saving && <p className="m-build-why" data-testid="saving-warning">{saving}</p>}
      <p className={`m-build-why${(card.state === 'notyet' && !card.queueable) || card.state === 'blocked' || (card.underAttack && !tomb) ? ' bad' : ''}`} data-testid="build-why">
        {kept && <span data-testid="build-kept">{kept}{why ?? after ? ' · ' : ''}</span>}{why ?? after ?? (kept ? '' : ' ')}
        {card.all.length > 1 && !done && <button type="button" className="m-link m-all" data-testid="queue-all" disabled={act.full}
          onClick={() => act.append(card.all, `all:${card.key}`)}>{allFlash ?? card.allLabel ?? `Queue all ${card.all.length}`}</button>}
        {compare && <button type="button" className="m-link m-all" data-testid="build-where" aria-label={`Where to build ${card.name}: compare your cities`}
          onClick={() => { onWhere!(); feel.select(); }}>Compare<span aria-hidden="true"> ›</span></button>}
      </p>
    </section>
  );
}
