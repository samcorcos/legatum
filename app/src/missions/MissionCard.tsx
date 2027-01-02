// One mission in full: the painting, its history, where it can be done, the deeds with live numbers, what holds its VP,
// and one filled button. `MissionCardBody` scrolls; `MissionActions` is the foot under it.
import { MissionGift } from './MissionGift';
import { feel } from '../feel';
import { useGame } from '../store';
import type { Faction, Order, PlayerView } from '../types';
import { ageName, itemName, sameItem } from '../data';
import { acceptedOrders, effectiveProduction, isProductionOrder, productionQueue, refusalLine, refusalOf, setProductionQueue, shortRefusal } from '../orders';
import { infiniteProjectHoldsMission, queueAfterStoppingProject } from '../orderConflicts';
import { playerQueue } from '../provinces';
import { upperFirst } from '../plural';
import { cancelMission, stopMission } from './actions';
import type { MissionTreeText, PrizeText } from './catalog';
import { allDone, cannotBegin, chosenMissionBuild, cityOf, deedToStart, hasRaidDeed, inTheWay, keepWords, LANDMARK_BUILD, projectHolds, raidHowTo, refusedLine, standWords, WONDER_LIST, wonderToChoose, worldAge, type MissionNode, type Slot } from './model';
import { useCoarsePointer } from '../ui/useCoarsePointer';
import { Deeds, MissionArt, PrizeArt, StateMark } from './parts';
import { MissionDemandRow, MissionTargets } from './MissionTargets';
import { pickCity } from './state';

/** Open a mission's city and point it out on the map: with only the camera moved, the panel of another city stayed open and took the builds (#4029). */
export function showMissionCity(view: PlayerView, node: MissionNode, at = node.view?.city): void {
  const city = view.cities.find((c) => c.id === at);
  if (!city) return;
  const s = useGame.getState();
  s.set({ vpExpanded: false, diplomacyTeam: null });
  s.select({ kind: 'city', id: city.id });
  s.jumpTo(city.pos, true, true);
  feel.select();
}

/** Open the mission's city at the world wonders it can build. */
export function chooseWonder(view: PlayerView, node: MissionNode): void {
  showMissionCity(view, node);
  setTimeout(() => WONDER_LIST.map((s) => document.querySelector(s)).find(Boolean)?.scrollIntoView({ block: 'center', inline: 'center' }), 60);
}

/** Open the city that can start the great deed's landmark, which may not be the mission's own, at that landmark. */
function chooseLandmark(view: PlayerView, node: MissionNode, city: number): void {
  showMissionCity(view, node, city);
  setTimeout(() => document.querySelector(LANDMARK_BUILD)?.scrollIntoView({ block: 'center', inline: 'center' }), 60);
}

/** What it gives beside its VP, large, whether or not it is yours to win yet, with one line under it. */
export function PrizeRow({ prize, faction, rule = prize.rule }: { prize: PrizeText; faction: Faction; rule?: string }) {
  return <div className="ms-prize" data-testid="mission-prize"><PrizeArt prize={prize} faction={faction} size={56} />
    <span><b>{prize.name}</b>{rule && <small>{rule}</small>}</span></div>;
}

/** A refused order still reserves the build in its city. Show that refusal only if no accepted or standing build remains. */
function useMissionBuild(view: PlayerView, node: MissionNode, orders: Order[]) {
  const errors = useGame((s) => s.errors[s.seat]);
  const live = errors?.length ? acceptedOrders(orders, errors) : orders;
  const chosen = chosenMissionBuild(view, node, live);
  if (chosen || !errors?.length) return { live, build: chosen };
  const held = chosenMissionBuild(view, node, orders);
  if (!held) return { live, build: null };
  // A mission may have saved an earlier production order underneath this one.
  const order = held.bought ? orders.find((o) => o.type === 'BuyItem' && o.city === held.city.id && sameItem(o.item, held.item))
    : orders.findLast((o) => isProductionOrder(o, held.city.id));
  return { live, build: held, refused: refusalOf(orders, errors, order) };
}

/** What its city makes for it now, or after the build you picked by hand. */
function cityWork(view: PlayerView, node: MissionNode, orders: Order[], { live, build, refused }: ReturnType<typeof useMissionBuild>): string | null {
  const city = view.cities.find((c) => c.id === node.view?.city), next = node.view?.next;
  if (node.state !== 'active' || !city?.detail || city.owner !== view.me) return null;
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  // A mission never scores on the turn it begins.
  if (allDone(node.view?.deeds)) return `Everything is done. It scores when ${node.order ? 'next' : 'this'} turn ends.`;
  // Automatic work has its own forecast. The accepted build still rules out asking the player to start it.
  if (build && (refused || !next)) {
    const { city: host, item, bought } = build, name = itemName(item, faction);
    if (refused) return `Can’t ${bought ? 'buy' : 'queue'} the ${name} in ${host.name}. ${refusalLine(shortRefusal(refused) ?? refused)}`;
    if (bought) return `You are buying the ${name} in ${host.name}.`;
    const d = host.detail!, first = productionQueue(live, host.id, d.producing, d.production_queue)[0];
    if (first && !sameItem(first, item)) {
      if (projectHolds(view, host.id, live, first)) return `${host.name} runs ${itemName(first, faction)} until you change it. This mission waits.`;
      return `${host.name} finishes ${itemName(first, faction)} first. Also in its queue: ${name}.`;
    }
    if (!sameItem(d.producing, item)) return `${host.name} starts the ${name} when the turn ends.`;
    const turns = d.turns_to_complete;
    return `${host.name} is building the ${name}${turns == null ? '' : `: ${turns} ${turns === 1 ? 'turn' : 'turns'} left`}.`;
  }
  const wonder = !build && wonderToChoose(view, node, orders);
  if (wonder === 'none') return `${city.name} can’t build its world wonder yet.`;
  if (wonder) return `Only you can start the wonder in ${city.name}.`;
  const deed = !build && deedToStart(view, node, orders);
  if (deed) return `Open ${deed.city.name} and choose the ${itemName(deed.item, faction)} to start building it.`;
  if (!next) return `Nothing for ${city.name} to build yet: the rest is up to you.`;
  const now = effectiveProduction(live, city.id, city.detail.producing);
  if (!now || sameItem(now, next)) return `${city.name} works on: ${itemName(next, faction)}.`;
  if (projectHolds(view, city.id, live, now)) return `${city.name} runs ${itemName(now, faction)} until you change it. This mission waits.`;
  return `${city.name} finishes ${itemName(now, faction)} first, then ${itemName(next, faction)} for this mission.`;
}

export function MissionCardBody({ view, node, tree, mine, orders = [] }: { view: PlayerView; node: MissionNode; tree: MissionTreeText; mine: boolean; orders?: Order[] }) {
  const touch = useCoarsePointer();
  const { text } = node, site = mine ? text.site : text.rival_site;
  const city = node.state === 'active' || node.state === 'scored' || node.state === 'lost' ? cityOf(view, node.view) : null;
  const forecast = useMissionBuild(view, node, orders);
  const refused = mine ? refusedLine(view, node) : null;
  const work = mine ? cityWork(view, node, orders, forecast) : null;
  const home = mine && node.state !== 'scored' ? view.cities.find((c) => c.id === node.view?.stand_in)?.name : undefined;
  const hostCity = mine && !view.finished && node.state === 'active'
    ? view.cities.find((c) => c.id === node.view?.city && c.owner === view.me && !!c.detail)
    : undefined;
  const hostNow = hostCity?.detail ? effectiveProduction(forecast.live, hostCity.id, hostCity.detail.producing) : null;
  const projectHolding = !!hostCity
    && infiniteProjectHoldsMission(view, hostCity, forecast.live, hostNow)
    && (!!node.view?.next || !!forecast.build || !!wonderToChoose(view, node, orders));
  const stopHostProject = () => {
    if (!hostCity) return;
    const stopped = queueAfterStoppingProject(hostCity, orders);
    if (!stopped) return;
    const before = productionQueue(orders, hostCity.id, hostCity.detail!.producing, hostCity.detail!.production_queue);
    useGame.getState().editOrders(
      (os) => setProductionQueue(os, hostCity.id, playerQueue(hostCity, before, stopped.queue), stopped.standing),
      'queue',
    );
    feel.select();
  };
  return <div className="ms-card-body">
    <MissionArt faction={tree.faction} text={text} eager seal={84} className="big" />
    <div className="ms-card-text">
      <h3>{text.name}</h3>
      <p className="ms-line"><b className="ms-gilt">{text.vp} VP</b><span className={`ms-state ${node.state}${refused && node.state !== 'active' ? ' refused' : ''}`}><StateMark state={node.state} />{standWords(view, node, mine, orders, forecast.live)}</span>{city && <span>{node.state === 'lost' ? 'Last in' : ''} {city}</span>}</p>
      {refused && <p className="order-error" role="alert" data-testid="mission-refused">{refused}</p>}
      <p className="ms-why-text">{text.why}</p>
      <p className="ms-history">{text.history}</p>
      <PrizeRow prize={text.prize} faction={tree.faction} rule={!node.view?.prize_given ? text.prize.rule : mine ? 'You already got this prize.' : 'They already got this prize.'} />
      {node.state !== 'active' && <><h4>Where to begin</h4>
        <ul className="ms-site">{(site.length ? site : [`any city of ${mine ? 'yours' : 'theirs'}`]).map((s) => <li key={s}>{upperFirst(s)}</li>)}</ul></>}
      <h4>What to do</h4>
      <Deeds words={mine ? node.words.mine : node.words.rival} deeds={node.view?.deeds} scored={node.state === 'scored'} saving={text.treasury} treasury={mine ? node.treasury : undefined} grow={text.grow} hold={text.terms?.kind === 'hold' ? text.take : undefined} steps={text.terms && text.terms.kind !== 'taken' && text.terms.kind !== 'hold' ? text.take : text.concession} />
      {(node.state === 'active' || (mine && (node.state === 'available' || node.state === 'lost'))) && <><MissionTargets view={view} node={node} /><MissionDemandRow view={view} node={node} /></>}
      {mine && hasRaidDeed(node, true) && <p className="ms-keep" data-testid="mission-raid-howto">{raidHowTo(touch)}</p>}
      {mine && text.raze && node.state !== 'scored' && <>
        <p className="ms-keep">Keep a garrison until the city is gone. Peace or losing the city first costs you its progress. The usual conquest points apply.</p>
        {node.state === 'active' && view.cities.filter((c) => c.raze_progress && (c.razing || c.raze_progress[0] > 0)).map((c) =>
          <p key={c.id} className="ms-keep">{c.raze_progress![1]} more population when {c.name} is gone{c.razing ? '' : ' (paused)'}.</p>)}
      </>}
      {mine && !view.finished && text.gift !== undefined && <MissionGift view={view} node={node} orders={orders} />}
      {home && <p className="ms-keep" data-testid="mission-home">{home} counts as your capital.</p>}
      {work && (projectHolding && !forecast.refused
        ? <div className="ms-project-hold" role="status" data-testid="mission-work">
            <span>{work}</span>
            <button type="button" className="btn" data-testid="mission-stop-project" onClick={stopHostProject}>Stop project</button>
          </div>
        : <p className={forecast.refused ? 'order-error' : 'ms-keep'} role={forecast.refused ? 'alert' : undefined} data-testid="mission-work">{work}</p>)}
      <p className="ms-keep">{keepWords(text, city, mine)}</p>
    </div>
  </div>;
}

export function MissionActions({ view, node, orders, onOpen }: { view: PlayerView; node: MissionNode; orders: Order[]; onOpen(slot: Slot): void }) {
  const city = cityOf(view, node.view);
  const { build, refused } = useMissionBuild(view, node, orders);
  const held = node.order ?? node.refused?.order;
  if (view.finished) return node.view?.city !== undefined && city ? <button type="button" className="btn primary" onClick={() => showMissionCity(view, node)}>Show {city} on the map</button> : null;
  const slot = { chapter: node.chapter, route: node.route };
  if (node.order?.city === null) return <>
    <p className="ms-why" role="status">Stopped. You keep your Gold and what you built, but the mission’s count starts over.</p>
    <button type="button" className="btn primary" onClick={() => cancelMission(node)} data-testid="mission-cancel">Keep going</button>
  </>;
  const deed = build ? (!node.view?.next && build.city.id !== node.view?.city ? build : null) : deedToStart(view, node, orders);
  if (node.state === 'active') return <div className="ms-acts">
    {held ? <button type="button" className="btn" onClick={() => cancelMission(node)} data-testid="mission-cancel">{held.city === null ? 'Cancel order' : node.was === 'active' ? 'Cancel move' : 'Cancel mission'}</button>
      : <button type="button" className="btn" onClick={() => stopMission(node)} data-testid="mission-stop">Stop mission</button>}
    <button type="button" className="btn" onClick={(e) => pickCity(slot, e.detail === 0)} data-testid="mission-move">Move</button>
    {build && refused ? <button type="button" className="btn primary" onClick={() => showMissionCity(view, node, build.city.id)}>Open {build.city.name}</button>
    : !build && wonderToChoose(view, node, orders) === 'now' ? <button type="button" className="btn primary" onClick={() => chooseWonder(view, node)} data-testid="mission-wonder">Start the wonder</button>
    : deed ? <button type="button" className="btn primary" onClick={() => chooseLandmark(view, node, deed.city.id)} data-testid="mission-landmark">Open {deed.city.name}</button>
    : <button type="button" className="btn primary" onClick={() => showMissionCity(view, node)} aria-label={`Show ${city ?? 'its city'} on the map`} data-testid="mission-show">Show city</button>}
  </div>;
  if (node.refused) {
    // Another city may still take it. Without one, Cancel is all there is to do.
    const other = (node.state === 'available' || node.state === 'lost') && !cannotBegin(view, node, orders);
    return <div className="ms-acts">
      <button type="button" className={other ? 'btn' : 'btn primary'} onClick={() => cancelMission(node)} data-testid="mission-cancel">{node.refused.order.city === null ? 'Cancel order' : 'Cancel mission'}</button>
      {other && <button type="button" className="btn primary" onClick={(e) => { feel.select(); pickCity(slot, e.detail === 0); }} data-testid="mission-choose">Choose another city</button>}
    </div>;
  }
  if (node.state === 'scored') return <button type="button" className="btn" onClick={() => showMissionCity(view, node)}>Show {city ?? 'city'} on the map</button>;
  if (node.state === 'available' || node.state === 'lost') {
    const why = cannotBegin(view, node, orders), busy = inTheWay(view, node, orders);
    // No city can help while two are under way: the way on is one of those.
    if (busy.length) return <div className="ms-busy"><p className="ms-why">{why}.</p>
      {busy.map((n) => <button key={`${n.chapter}-${n.route}`} type="button" className="btn" data-testid={`mission-busy-${n.chapter}-${n.route}`} onClick={() => onOpen({ chapter: n.chapter, route: n.route })}>Open “{n.text.name}”</button>)}</div>;
    return <>{why && <p className="ms-why">{why}.</p>}
      <button type="button" className={why ? 'btn' : 'btn primary'} onClick={(e) => { feel.select(); pickCity(slot, e.detail === 0); }} data-testid="mission-choose">{why ? 'See your cities' : node.text.choose_target ? 'Choose a Forge city' : 'Choose a city'}</button></>;
  }
  // Locked by the Age, or by the pair above it: then the way in is a click away.
  const before = worldAge(view) >= node.text.age ? node.chapter - 1 : 0;
  return <div className="ms-locked">
    <p className="ms-why">{node.view?.blocker ?? `Opens when the ${ageName(node.text.age_name)} begins`}</p>
    {before > 0 && <button type="button" className="btn" onClick={() => onOpen({ chapter: before, route: 1 })}>See those missions</button>}
  </div>;
}
