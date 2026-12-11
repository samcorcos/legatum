// Campaigns on screen: the offer when units are sent at one enemy city, the army card on a member's
// unit card, the This Turn row, and the dispatch when a campaign ends or stalls.
import { useLayoutEffect, useRef, useState } from 'react';
import { create } from 'zustand';
import { isReadOnlyObserver, useGame } from '../store';
import type { CityId, CityView, Event, Order, PlayerView, UnitId, UnitView } from '../types';
import {
  CAMPAIGN_GATHER_RADIUS, CAMPAIGN_OFFER_AT, CAMPAIGN_STALL_TURNS, PHASES, PREPARED_PERCENT, PREPARED_TURNS, campaignChoiceFor, campaignOf, campaignOffer, campaignPhase,
  campaignsOf, hostileOwner, phaseLabel, setCampaign, useCampaignOffers, type Campaign,
} from '../campaigns';
import { atWar } from '../diplomacy';
import { distance } from '../hex';
import { itemName, pluralUnit, unitIconName } from '../data';
import { healthColor } from '../theme';
import { Bar, Icon } from './bits';
import { feel } from '../feel';
import { centerOnWorld, mapViewport, onMapCamera } from '../map/camera';
import { tileOnScreen } from '../map/screenPos';
import './Campaigns.css';

const st = () => useGame.getState();

function edit(units: UnitId[], city: CityId | null) {
  st().editOrders((orders, view) => setCampaign(orders, view, units, city));
  feel.select();
}

function unitName(view: PlayerView, u: UnitView): string {
  return itemName({ kind: 'Unit', unit: u.kind }, view.players.find((p) => p.id === u.owner)?.faction);
}

/** "3 Horse Archers, 1 Horseman", most numerous first. */
export function armyWords(view: PlayerView, units: UnitView[]): string {
  const counts = new Map<string, number>();
  for (const u of units) counts.set(unitName(view, u), (counts.get(unitName(view, u)) ?? 0) + 1);
  return [...counts.entries()].sort((a, b) => b[1] - a[1]).map(([n, k]) => `${k} ${k > 1 ? pluralUnit(n) : n}`).join(', ');
}

const defence = (c: CityView) => ({ now: c.hp + (c.walls_hp ?? 0), max: c.max_hp + (c.walls_max_hp ?? 0) });

/** Enemy military the army can see within 2 tiles of the city (War declared this turn counts). */
export function inTheWay(view: PlayerView, orders: readonly Order[], city: CityView): UnitView[] {
  return view.units.filter((u) => u.military && u.owner !== view.me && hostileOwner(view, orders, u.owner) && distance(u.pos, city.pos) <= 2);
}

function Track({ c }: { c: Campaign }) {
  const { phase } = campaignPhase(c);
  const at = PHASES.findIndex((p) => p.phase === phase);
  return <ol className="campaign-track" aria-label={`Campaign: ${phaseLabel(c)}`}>
    {PHASES.map((p, i) => <li key={p.phase} className={i < at ? 'done' : i === at ? 'now' : ''} aria-current={i === at ? 'step' : undefined}>{p.label}</li>)}
  </ol>;
}

function stageLine(c: Campaign): string {
  const { phase, inPlace } = campaignPhase(c);
  const name = c.target?.name ?? 'the city';
  const prepared = c.record?.prepared_left ?? 0;
  if (phase === 'March') return `Marching on ${name}.`;
  if (phase === 'Gather') return `${inPlace} of ${c.members.length} within ${CAMPAIGN_GATHER_RADIUS} tiles of ${name}. With all of them there, attacks get +${PREPARED_PERCENT}%.`;
  return prepared > 0 ? `Prepared assault: +${PREPARED_PERCENT}% on attacks for ${prepared} more turn${prepared === 1 ? '' : 's'} of fighting.` : `Attacking ${name}.`;
}

/** The army card, on the unit card of any member. */
export function CampaignCard({ view, unit }: { view: PlayerView; unit: UnitView }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const city = campaignOf(unit, orders);
  const c = campaignsOf(view, orders).find((x) => x.city === city);
  if (!c || !c.target) return null;
  const d = defence(c.target);
  const foes = inTheWay(view, orders, c.target);
  return <section className="campaign-card" data-testid="campaign-card" aria-label={`Campaign of ${c.target.name}`}>
    <div className="campaign-kicker">Campaign{c.record ? ` · turn ${view.turn - c.record.started + 1}` : ' · starts this turn'}</div>
    <h4 className="campaign-title">Campaign of {c.target.name}</h4>
    <Track c={c} />
    <p className="campaign-line">{stageLine(c)}</p>
    <div className="campaign-group">
      <div className="campaign-lbl">Army · {c.members.length}{c.record?.lost ? ` · ${c.record.lost} lost` : ''}</div>
      {c.members.map((u) => <button key={u.id} className={`campaign-row${u.id === unit.id ? ' me' : ''}`} onClick={() => st().select({ kind: 'unit', id: u.id }, true)}>
        <span>{unitName(view, u)}</span><Bar value={u.hp} max={100} color={healthColor(u.hp / 100)} /><b>{u.hp}</b>
      </button>)}
    </div>
    <div className="campaign-group">
      <div className="campaign-lbl">{c.target.name}</div>
      <div className="campaign-row static"><span>City health</span><Bar value={d.now} max={d.max} color="var(--bad)" /><b>{d.now}</b></div>
      <div className="campaign-pair"><span>In the way</span><span>{foes.length ? armyWords(view, foes) : 'None seen'}</span></div>
    </div>
    <div className="campaign-actions">
      <button className="btn" onClick={() => edit([unit.id], null)}>Leave campaign</button>
      <button className="btn danger" onClick={() => edit(c.members.map((u) => u.id), null)}>Call off</button>
    </div>
    <p className="campaign-note">To add a unit, select it and choose Join campaign.</p>
  </section>;
}

/** The unit card's Campaign action for a unit not yet in one. */
export function campaignAction(view: PlayerView, orders: Parameters<typeof campaignOf>[1], unit: UnitView): { label: string; tip: string; run: () => void } | null {
  if (campaignOf(unit, orders) !== null) return null;
  const city = campaignChoiceFor(view, orders, unit);
  if (!city) return null;
  const open = campaignsOf(view, orders).some((c) => c.city === city.id);
  return {
    label: open ? `Join campaign of ${city.name}` : `Campaign on ${city.name}`,
    tip: `This unit marches on ${city.name} with the campaign and attacks until the city falls, without your orders.`,
    run: () => edit([unit.id], city.id),
  };
}

/** This Turn: one row per campaign. */
export function CampaignRows({ view }: { view: PlayerView }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const list = campaignsOf(view, orders).filter((c) => c.target);
  if (!list.length) return null;
  return <div className="campaign-rows" data-testid="campaign-rows">
    {list.map((c) => <button key={c.city} className="campaign-this-turn" onClick={() => st().select({ kind: 'unit', id: c.members[0]!.id }, true)}>
      <span className="campaign-lbl">Campaign of {c.target!.name}</span>
      <span>{phaseLabel(c)} · {c.members.length} unit{c.members.length === 1 ? '' : 's'}</span>
    </button>)}
  </div>;
}

/** One line per kind of unit, with its icon: "2 Horsemen", and how many are hurt. */
function ArmyRows({ view, units }: { view: PlayerView; units: UnitView[] }) {
  const kinds = new Map<string, UnitView[]>();
  for (const u of units) kinds.set(unitName(view, u), [...(kinds.get(unitName(view, u)) ?? []), u]);
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  return <>{[...kinds.entries()].sort((a, b) => b[1].length - a[1].length).map(([name, us]) => {
    const hurt = us.filter((u) => u.hp < 100).length;
    return <div key={name} className="campaign-pair"><span className="campaign-kind"><Icon name={unitIconName(us[0]!.kind, faction)} size={16} />{us.length} {us.length > 1 ? pluralUnit(name) : name}</span>
      <span className={hurt ? 'bad' : undefined}>{hurt ? `${hurt} hurt` : 'Full health'}</span></div>;
  })}</>;
}

type Side = 'center' | 'left' | 'right';

/**
 * Where the offer stands so it never covers its own target: centred over the map, or at the map's left or right
 * edge when the city (and its banner above it) would sit under the centred card. Where neither edge clears it (a
 * narrow window with a unit card open), the map glides once to bring the city out beside the card. Follows pans
 * and zooms.
 */
function useClearOf(card: React.RefObject<HTMLElement | null>, target: { q: number; r: number } | null): Side {
  const [side, setSide] = useState<Side>('center');
  const panned = useRef<string | null>(null);
  const q = target?.q, r = target?.r;
  useLayoutEffect(() => {
    if (q === undefined || r === undefined) { setSide('center'); return; }
    const place = () => {
      const el = card.current, game = el?.offsetParent as HTMLElement | null | undefined;
      const at = tileOnScreen({ q, r });
      if (!el || !game || !at) return;
      const box = el.getBoundingClientRect();
      // The free map between the side panels, as Campaigns.css places the card (the story insets may be calc()s).
      const probe = document.createElement('div');
      probe.style.cssText = 'position:absolute;top:0;height:0;visibility:hidden;left:var(--story-left,16px);right:var(--story-right,16px)';
      game.appendChild(probe);
      const story = probe.getBoundingClientRect();
      probe.remove();
      // The city's name banner rides above its tile and is wider than it.
      const reachX = at.radius * 3, reachY = at.radius * 2;
      if (at.y < box.top - reachY || at.y > box.bottom + reachY) { setSide('center'); return; }
      // The card's left edge at each place, measured from the same insets, so the choice never flickers between places.
      const mid = story.left + story.width / 2;
      const lefts: Record<Side, number> = { center: mid - box.width / 2, left: story.left + 16, right: story.right - 16 - box.width };
      const clear = (s: Side) => at.x + reachX <= lefts[s] || at.x - reachX >= lefts[s] + box.width;
      const away: Side = at.x < mid ? 'right' : 'left';
      const pick = (['center', away, away === 'left' ? 'right' : 'left'] as const).find(clear);
      if (pick) { setSide(pick); return; }
      // No place clears it (a narrow window with a unit card open): glide the map once so the city stands beside
      // the centred card, on a side no panel covers.
      setSide('center');
      const key = `${q},${r}`, view = mapViewport();
      if (panned.current === key || !view) return;
      panned.current = key;
      const panels = [...document.querySelectorAll('.game .unit-panel, .game .city-panel, .game .leader-ribbon, .game .lr-popover, .game .sidebar-goal, .game .turn-action-dock, .game .turn-details, .minimap')]
        .map((e) => e.getBoundingClientRect()).filter((p) => p.width > 0 && p.top < at.y + reachY && p.bottom > at.y - reachY);
      const spots = [lefts.center + box.width + reachX + 8, lefts.center - reachX - 8].sort((x, y) => Math.abs(x - at.x) - Math.abs(y - at.x));
      const to = spots.find((x) => x - reachX >= 0 && x + reachX <= innerWidth && !panels.some((p) => p.left < x + reachX && p.right > x - reachX)) ?? spots[0]!;
      centerOnWorld(view.x - (to - at.x) / view.zoom, view.y, true);
    };
    place();
    return onMapCamera(place);
  }, [card, q, r]);
  return side;
}

/**
 * The offer, when 3 units are headed for one enemy city (or any unit for a city a campaign already attacks). Nothing
 * here has focus, so Return keeps its turn meaning: only a click on Launch starts a campaign. Not now holds the offer
 * back until another unit is sent there; Stop offering turns offers off (Settings turns them back on).
 */
export function CampaignLaunch() {
  const view = useGame((s) => s.views?.[s.seat]);
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const declined = useGame((s) => s.campaignDeclined);
  const enabled = useCampaignOffers((s) => s.enabled);
  const offer = view ? campaignOffer(view, orders, declined, enabled) : null;
  const card = useRef<HTMLDivElement>(null);
  const side = useClearOf(card, offer?.city.pos ?? null);
  if (!view || !offer) return null;
  const { city, units, joining } = offer;
  const foes = inTheWay(view, orders, city);
  const d = defence(city);
  const decline = () => st().set({ campaignDeclined: [...declined, { city: city.id, units: units.map((u) => u.id) }] });
  const stop = () => { useCampaignOffers.getState().setEnabled(false); feel.select(); };
  const walls = city.walls && !city.walls_breached ? `Level ${city.walls_level ?? 1}` : 'None';
  return <div ref={card} className={`campaign-launch${side === 'center' ? '' : ` at-${side}`}`} role="dialog" aria-labelledby="campaign-launch-title" data-testid="campaign-launch" data-side={side}>
    <div className="campaign-body">
      <div className="campaign-head">
        <Icon name="mark-campaign" size={26} className="campaign-seal" />
        <div>
          <div className="campaign-kicker">{joining ? `Campaign of ${city.name}` : 'Campaign'}</div>
          <h3 id="campaign-launch-title" className="campaign-launch-title">{joining ? 'Join the campaign?' : `Take ${city.name}?`}</h3>
        </div>
      </div>
      <p className="campaign-line">{joining
        ? `They join the army and attack ${city.name} with it.`
        : `As a campaign, these units march on ${city.name} and attack together until it falls.`}</p>
      <section className="campaign-group" aria-label="Your units">
        <ArmyRows view={view} units={units} />
      </section>
      <section className="campaign-group" aria-label={`Seen at ${city.name}`}>
        <div className="campaign-sub">Seen at {city.name}</div>
        <div className="campaign-pair"><span>City health</span><span>{d.now} of {d.max}</span></div>
        <div className="campaign-pair"><span>Walls</span><span>{walls}</span></div>
        <div className="campaign-pair"><span>In the way</span><span>{foes.length ? armyWords(view, foes) : 'None seen'}</span></div>
      </section>
      {!joining && <p className="campaign-note">Gathered within {CAMPAIGN_GATHER_RADIUS} tiles first: +{PREPARED_PERCENT}% attack strength for {PREPARED_TURNS} turns.</p>}
    </div>
    <div className="campaign-launch-actions">
      <button className="campaign-go" onClick={() => edit(units.map((u) => u.id), city.id)}>{joining ? 'Add them to the campaign' : 'Launch campaign'}</button>
      <button className="campaign-not-now" onClick={decline}>Not now</button>
      <button className="campaign-stop" onClick={stop}>Stop offering campaigns</button>
    </div>
  </div>;
}

type Dispatch = Extract<Event, { type: 'CampaignEnded' | 'CampaignStalled' }>;

/** How many of this turn report's dispatches the player has closed. */
const useDispatchSeen = create<{ report: unknown; n: number }>(() => ({ report: null, n: 0 }));

/** The dispatch on screen now, if any: they wait for the turn report to close, then show one at a time. */
function useOpenDispatch(): { e: Dispatch; close: () => void } | null {
  const me = useGame((s) => s.views?.[s.seat]?.me);
  const report = useGame((s) => s.report);
  const events = useGame((s) => s.report?.events[s.seat]);
  const reportOpen = useGame((s) => s.reportOpen);
  const seen = useDispatchSeen();
  if (me === undefined || !report || !events || reportOpen) return null;
  const all = events.filter((e): e is Dispatch => ((e.type === 'CampaignEnded' && e.reason === 'Taken') || e.type === 'CampaignStalled') && e.owner === me);
  const done = seen.report === report ? seen.n : 0;
  const e = all[done];
  return e ? { e, close: () => useDispatchSeen.setState({ report, n: done + 1 }) } : null;
}

/** A campaign dispatch is open: its focused button owns Return, so the turn's call to action steps back (SeatBar). */
export function useCampaignDispatchUp(): boolean {
  const observer = useGame(isReadOnlyObserver);
  return useOpenDispatch() !== null && !observer;
}

/** After the turn: a city fallen (with the army's next target) or a campaign stalled. */
export function CampaignDispatch() {
  const view = useGame((s) => s.views?.[s.seat]);
  const open = useOpenDispatch();
  if (!view || !open) return null;
  const { e, close } = open;
  if (e.type === 'CampaignStalled') {
    const c = campaignsOf(view, st().orders[st().seat] ?? []).find((x) => x.city === e.city);
    return <div className="campaign-dispatch panel" role="dialog" aria-labelledby="campaign-dispatch-title" data-testid="campaign-stalled">
      <Icon name="mark-campaign" size={30} className="campaign-seal" />
      <div className="campaign-kicker">Campaign stalled</div>
      <h3 id="campaign-dispatch-title" className="campaign-title big">{e.city_name} holds out</h3>
      <p className="campaign-line">{CAMPAIGN_STALL_TURNS} turns without harming the city. Send more units, bring Siege, or give orders yourself.</p>
      <div className="campaign-actions">
        <button className="campaign-go" autoFocus onClick={close}>Keep attacking</button>
        <button className="campaign-not-now" onClick={() => { if (c) { edit(c.members.map((u) => u.id), null); st().select({ kind: 'unit', id: c.members[0]!.id }, true); } close(); }}>Give orders myself</button>
      </div>
    </div>;
  }
  const army = (e.army ?? []).flatMap((id) => view.units.filter((u) => u.id === id));
  const next = army.length ? nextTarget(view, army) : null;
  return <div className="campaign-dispatch panel" role="dialog" aria-labelledby="campaign-dispatch-title" data-testid="campaign-fallen">
    <Icon name="mark-campaign" size={30} className="campaign-seal" />
    <div className="campaign-kicker">Campaign · {e.turns} turn{e.turns === 1 ? '' : 's'}</div>
    <h3 id="campaign-dispatch-title" className="campaign-title big">{e.city_name} has fallen</h3>
    <div className="campaign-group">
      <div className="campaign-pair"><span>Army</span><span>{army.length ? armyWords(view, army) : 'None left'}</span></div>
      <div className="campaign-pair"><span>Units lost</span><span className={e.lost ? 'bad' : undefined}>{e.lost ? `−${e.lost}` : 'None'}</span></div>
    </div>
    <div className="campaign-actions">
      {next && <button className="campaign-go" onClick={() => { edit(army.map((u) => u.id), next.id); close(); }}>Next target: {next.name}</button>}
      <button className={next ? 'campaign-not-now' : 'campaign-go'} autoFocus onClick={() => { if (army[0]) st().select({ kind: 'unit', id: army[0].id }, true); close(); }}>Give orders myself</button>
    </div>
  </div>;
}

/** The nearest enemy city at War to the army (by its first unit's distance), if any is known. */
function nextTarget(view: PlayerView, army: UnitView[]): CityView | null {
  const from = army[0]!.pos;
  return view.cities.filter((c) => c.owner !== view.me && atWar(view, c.owner))
    .sort((a, b) => distance(a.pos, from) - distance(b.pos, from) || a.id - b.id)[0] ?? null;
}

/** Settings: offer campaigns when units are sent at one enemy city. The unit card's Campaign button works either way. */
export function CampaignSettings() {
  const { enabled, setEnabled } = useCampaignOffers();
  return <div className="hint-settings" onKeyDown={(e) => e.stopPropagation()}>
    <label><input type="checkbox" checked={enabled} onChange={(e) => setEnabled(e.target.checked)} />Offer campaigns</label>
    <p className="campaign-note">Asks when {CAMPAIGN_OFFER_AT} of your units head for one enemy city.</p>
  </div>;
}
