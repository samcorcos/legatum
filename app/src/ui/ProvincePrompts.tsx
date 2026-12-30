// Provinces (Beta): the two questions a governor's land asks, in one card over the map that never blocks the turn:
// whether to build a Forge (each asking city has its own Build and No), and which city takes an empty hand-run place.
// The card waits for a full-screen moment. Its × puts it away until next turn. On a phone it stands in the notices column.
import { useLayoutEffect, useMemo, useRef, useState } from 'react';
import { useCelebration } from '../celebrate/MomentLane';
import { heldMoment } from '../celebrate/moments';
import { cityRows, replacementRows } from '../citiesOverview';
import { itemName, sameItem } from '../data';
import { feel } from '../feel';
import { answerDecision } from '../notice';
import { counted } from '../plural';
import { FORGE, forgeAnswer, runByHandAnswer, withForge, withRunByHand } from '../provinces';
import { isReadOnlyObserver, useGame } from '../store';
import type { CityId, CityView, PlayerView } from '../types';
import { Icon } from './bits';
import { liveResourceBlocker, pendingSupply } from './productionPurchases';
import { ReplacementChoice } from './ProvinceControls';

export function ProvincePrompts({ phone = false }: { phone?: boolean }) {
  const view = useGame((s) => (s.views ? s.views[s.seat] ?? null : null));
  const readOnly = useGame(isReadOnlyObserver);
  if (!view?.provinces || view.finished || readOnly) return null;
  return <Prompts key={`${view.me}:${view.turn}`} view={view} phone={phone} />;
}

function Prompts({ view, phone }: { view: PlayerView; phone: boolean }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const errors = useGame((s) => s.errors[s.seat]) ?? [];
  const busy = useGame((s) => !!s.busy);
  const { active, holding } = useCelebration();
  const [closed, setClosed] = useState(false);
  const asking = useMemo(() => view.cities.filter((c) => c.owner === view.me && c.detail?.asks_forge), [view]);
  const forges = asking.some((c) => forgeAnswer(c, orders) === null);
  // One question at a time: the place on offer waits for the Forges.
  const offer = !forges && !!view.provinces?.offer && runByHandAnswer(orders) === undefined;
  const shown = !closed && !busy && !holding && !heldMoment(active) && (forges || offer);
  const card = useRef<HTMLElement>(null);
  // The card stays still while its buttons are in use: the line about the last answer goes under it (ProvinceControls.css).
  useLayoutEffect(() => {
    const el = card.current, game = el?.closest<HTMLElement>('.game');
    if (!el || !game || phone) return;
    const observer = new ResizeObserver(() => game.style.setProperty('--prompts-bottom', `${el.offsetTop + el.offsetHeight}px`));
    observer.observe(el);
    return () => observer.disconnect();
  }, [shown, phone]);
  if (!shown) return null;
  const button = phone ? 'm-btn' : 'btn';
  const answer = (city: CityView, text: string, build: boolean) => {
    answerDecision(text, (list) => (build ? withForge(list, city) : [...list, { type: 'DeclineForge', city: city.id }]), undefined, 'commit');
  };
  const supply = forges ? pendingSupply(view, orders, errors) : null;
  const forge = itemName(FORGE, view.players.find((p) => p.id === view.me)?.faction);
  const nameOf = (id: CityId) => view.provinces!.provinces.find((p) => p.cities.includes(id))?.name;
  return <section ref={card} className={phone ? 'm-fl pv-prompts' : 'pv-prompts paper-grain'} role="region" aria-label="Your provinces ask" data-testid="province-prompts" data-tip-avoid>
    <button type="button" className={phone ? 'm-x pv-prompts-x' : 'icon-btn pv-prompts-x'} aria-label="Close until next turn" onClick={() => { feel.select(); setClosed(true); }}><Icon name="ui-cross" size={12} /></button>
    {forges && <div data-testid="forge-asks">
      <h3>{asking.length === 1 ? `Build a ${forge}?` : `Build ${counted(asking.length, forge)}?`}</h3>
      <p className="pv-note">Each uses 1 Iron, so the governor asks you first.</p>
      {/* An answered city keeps its place, so no button moves under the pointer. */}
      <ul className="pv-asks">{asking.map((city) => {
        const given = forgeAnswer(city, orders);
        const option = city.detail!.options.find((o) => sameItem(o.item, FORGE));
        const blocked = given || !option ? null : liveResourceBlocker(view, city, option, supply!);
        return <li key={city.id} data-testid="forge-ask" data-city={city.id}>
          <span className="pv-ask-city"><b>{city.name}</b> <small>{nameOf(city.id)}{option ? ` · ${counted(option.turns, 'turn')}` : ''}</small>
            {blocked && <small className="pv-ask-why">{blocked}</small>}</span>
          {given ? <span className="pv-ask-given" role="status">{given === 'build' ? <><Icon name="ui-check" size={13} /> Building it</> : 'Not here'}</span> : <>
            <button type="button" className={button} disabled={!!blocked || !option} aria-label={`Build a ${forge} in ${city.name}`} onClick={() => answer(city, `${city.name} builds a ${forge}.`, true)}>Build</button>
            <button type="button" className={button} aria-label={`No ${forge} in ${city.name}`} onClick={() => answer(city, `No ${forge} in ${city.name}. You can still build one there yourself.`, false)}>No</button>
          </>}
        </li>;
      })}</ul>
    </div>}
    {offer && <div data-testid="run-by-hand-offer">
      <h3>Run another city yourself?</h3>
      <p className="pv-note">You lost a city you ran. Choose one to take its place.</p>
      <Replacements view={view} phone={phone} />
      <button type="button" className={button} onClick={() => answerDecision('Governors keep these cities. You can still choose one on the Cities screen.', (list) => withRunByHand(list, null), undefined, 'commit')}>No, leave them to governors</button>
    </div>}
  </section>;
}

function Replacements({ view, phone }: { view: PlayerView; phone: boolean }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const rows = useMemo(() => replacementRows(view, cityRows(view, orders)), [view, orders]);
  return <ReplacementChoice view={view} rows={rows} orders={orders} disabled={false} compact={phone} />;
}
