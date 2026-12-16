// Campaigns on screen: the offer when units are sent at one enemy city, the army card on a member's
// unit card, the This Turn row, and the dispatch when a campaign ends or stalls.
import { useLayoutEffect, useRef } from 'react';
import { create } from 'zustand';
import { isReadOnlyObserver, useGame } from '../store';
import type { CityId, CityView, Event, Order, PlayerView, UnitId, UnitView } from '../types';
import {
  CAMPAIGN_GATHER_RADIUS, CAMPAIGN_OFFER_AT, CAMPAIGN_STALL_TURNS, PHASES, PREPARED_PERCENT, PREPARED_TURNS, campaignChoiceFor, campaignOf, campaignOffer, campaignPhase,
  campaignsOf, canTakeCity, hostileOwner, nearestReinforcement, phaseLabel, setCampaign, useCampaignOffers, type Campaign,
} from '../campaigns';
import { atWar } from '../diplomacy';
import { distance } from '../hex';
import { itemName, pluralUnit, unitIconName } from '../data';
import { healthColor } from '../theme';
import { Bar, Icon } from './bits';
import { feel, useCombatFx } from '../feel';
import { OnOffRow } from './OnOffRow';
import { usePhoneLayout } from './usePhoneLayout';
import { centerOnWorld, mapViewport } from '../map/camera';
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

function NeedsMelee({ view, city, reinforcement, close }: { view: PlayerView; city: string; reinforcement?: UnitView; close?: () => void }) {
  return <div className="campaign-line campaign-warning" role="status">
    <b>This army can’t take {city}.</b> Send a melee or mounted unit to enter the city, even at zero city health.
    {reinforcement && <button className="btn" onClick={() => {
      close?.();
      st().select({ kind: 'unit', id: reinforcement.id }, true);
    }}>Select idle {unitName(view, reinforcement)}</button>}
  </div>;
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
    {canTakeCity(c.members)
      ? <><Track c={c} /><p className="campaign-line">{stageLine(c)}</p></>
      : <NeedsMelee view={view} city={c.target.name} reinforcement={nearestReinforcement(view, orders, c.target.pos)} />}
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
    <p className="campaign-note">To add a unit, send it at {c.target.name}.</p>
  </section>;
}

/** The unit card's Campaign action for a unit not yet in one. */
export function campaignAction(view: PlayerView, orders: Parameters<typeof campaignOf>[1], unit: UnitView): { label: string; city: string; tip: string; run: () => void } | null {
  if (campaignOf(unit, orders) !== null) return null;
  const city = campaignChoiceFor(view, orders, unit);
  if (!city) return null;
  const open = campaignsOf(view, orders).some((c) => c.city === city.id);
  return {
    label: open ? `Join campaign of ${city.name}` : `Campaign on ${city.name}`,
    city: city.name,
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

/** The nearest known city within `range` tiles, if any. */
function nearestCity(view: PlayerView, at: { q: number; r: number }, range: number): CityView | null {
  return view.cities.filter((c) => distance(c.pos, at) <= range).sort((a, b) => distance(a.pos, at) - distance(b.pos, at) || a.id - b.id)[0] ?? null;
}

/** Rows the offer lists at most; a larger army shows the rest as a count. */
const UNIT_ROWS = 3;

/** "In Agra", "Near Agra" (within 3 tiles) or "4 tiles away" (from the target). */
function whereIs(view: PlayerView, at: { q: number; r: number }, city: CityView): string {
  const home = view.cities.find((c) => distance(c.pos, at) === 0);
  if (home) return `In ${home.name}`;
  const near = nearestCity(view, at, 3);
  if (near) return `Near ${near.name}`;
  const n = distance(at, city.pos);
  return `${n} ${n === 1 ? 'tile' : 'tiles'} away`;
}

/**
 * The offer names the units it would send by kind and where they stand ("3 Horsemen · Near Agra", "Rifleman · In
 * Therapne"), so a unit sent there by mistake shows as itself, not hidden in a count.
 */
function ArmyRows({ view, units, city }: { view: PlayerView; units: UnitView[]; city: CityView }) {
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const groups = new Map<string, { name: string; where: string; us: UnitView[] }>();
  for (const u of units) {
    const name = unitName(view, u), where = whereIs(view, u.pos, city), key = `${name}|${where}`;
    groups.set(key, { name, where, us: [...(groups.get(key)?.us ?? []), u] });
  }
  const all = [...groups.values()];
  const shown = all.length > UNIT_ROWS ? all.slice(0, UNIT_ROWS - 1) : all;
  const rest = all.slice(shown.length).flatMap((g) => g.us);
  const hurt = (us: UnitView[]) => us.filter((u) => u.hp < 100);
  return <>{shown.map(({ name, where, us }) => {
    const h = hurt(us);
    const health = h.length === 0 ? '' : us.length === 1 ? ` · ${us[0]!.hp} health` : ` · ${h.length} hurt`;
    return <div key={`${name}|${where}`} className="campaign-pair" data-testid="campaign-offer-unit"><span className="campaign-kind"><Icon name={unitIconName(us[0]!.kind, faction)} size={16} />{us.length > 1 ? `${us.length} ${pluralUnit(name)}` : name}</span>
      <span className={h.length ? 'bad' : undefined}>{where}{health}</span></div>;
  })}
  {rest.length > 0 && <div className="campaign-pair"><span>And {armyWords(view, rest)}</span>{hurt(rest).length > 0 && <span className="bad">{hurt(rest).length} hurt</span>}</div>}
  </>;
}

/**
 * The offer and the dispatch never cover their city: when the city (and its banner above it) would sit under the card, the map
 * glides once, each time the card appears, to bring the city out beside it (or below it) where no panel covers it; with no such
 * place it stays put. The free map between the side panels is
 * rarely much wider than the card, so moving the card instead would not clear the city.
 */
function useClearOf(card: React.RefObject<HTMLElement | null>, target: { q: number; r: number } | null) {
  const panned = useRef<string | null>(null);
  const q = target?.q, r = target?.r;
  useLayoutEffect(() => {
    if (q === undefined || r === undefined) { panned.current = null; return; }
    const key = `${q},${r}`;
    if (panned.current === key) return;
    const el = card.current, at = tileOnScreen({ q, r }), view = mapViewport();
    if (!el || !at || !view) return;
    panned.current = key;
    const box = el.getBoundingClientRect();
    // The city's name banner rides above its tile and is wider than it.
    const reachX = at.radius * 3, reachY = at.radius * 2;
    if (at.y < box.top - reachY || at.y > box.bottom + reachY || at.x + reachX <= box.left || at.x - reachX >= box.right) return;
    const panels = [...document.querySelectorAll('.game .unit-panel, .game .city-panel, .game .leader-ribbon, .game .lr-popover, .game .sidebar-goal, .game .turn-action-dock, .game .turn-details, .minimap')]
      .map((e) => e.getBoundingClientRect()).filter((p) => p.width > 0);
    const free = ({ x, y }: { x: number; y: number }) => x - reachX >= 0 && x + reachX <= innerWidth && y - reachY >= 0 && y + reachY <= innerHeight
      && !panels.some((p) => p.left < x + reachX && p.right > x - reachX && p.top < y + reachY && p.bottom > y - reachY);
    // Beside the card first, then under it; with no free place, leave the map alone rather than park the city under a panel.
    const spots = [{ x: box.right + reachX + 8, y: at.y }, { x: box.left - reachX - 8, y: at.y }]
      .sort((a, b) => Math.abs(a.x - at.x) - Math.abs(b.x - at.x));
    const to = [...spots, { x: at.x, y: box.bottom + reachY + 8 }].find(free);
    if (!to) return;
    centerOnWorld(view.x - (to.x - at.x) / view.zoom, view.y - (to.y - at.y) / view.zoom, true);
  }, [card, q, r]);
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
  useClearOf(card, offer?.city.pos ?? null);
  if (!view || !offer) return null;
  const { city, units, joining } = offer;
  const foes = inTheWay(view, orders, city);
  const d = defence(city);
  const decline = () => st().set({ campaignDeclined: [...declined, { city: city.id, units: units.map((u) => u.id) }] });
  const stop = () => { useCampaignOffers.getState().setEnabled(false); feel.select(); };
  const walls = city.walls && !city.walls_breached ? `Walls level ${city.walls_level ?? 1}` : 'No Walls';
  return <div ref={card} className="campaign-launch" role="dialog" aria-labelledby="campaign-launch-title" data-testid="campaign-launch">
    <div className="campaign-body">
      <div className="campaign-head">
        <Icon name="mark-campaign" size={26} className="campaign-seal" />
        <div>
          <div className="campaign-kicker">{joining ? `Campaign of ${city.name}` : 'Campaign'}</div>
          <h3 id="campaign-launch-title" className="campaign-launch-title">{joining ? 'Join the campaign?' : `Take ${city.name}?`}</h3>
        </div>
      </div>
      {!canTakeCity(units) && !canTakeCity(joining?.members ?? [])
        ? <NeedsMelee view={view} city={city.name} />
        : <p className="campaign-line">{joining
        ? `They join the army and attack ${city.name} with it.`
        : `As a campaign, these units march on ${city.name} and attack together until it falls.`}</p>}
      <section className="campaign-group" aria-label="Your units">
        <ArmyRows view={view} units={units} city={city} />
      </section>
      <section className="campaign-group" aria-label={`Seen at ${city.name}`}>
        <div className="campaign-sub">Seen at {city.name}</div>
        <div className="campaign-pair"><span>City health</span><span>{d.now} of {d.max} · {walls}</span></div>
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

/** After the turn: a city fallen (with the army's next target) or a campaign stalled. Like the offer, it never covers its city. */
export function CampaignDispatch() {
  const view = useGame((s) => s.views?.[s.seat]);
  const open = useOpenDispatch();
  const animate = useCombatFx((s) => s.enabled);
  const card = useRef<HTMLDivElement>(null);
  useClearOf(card, (open && view?.cities.find((c) => c.id === open.e.city)?.pos) ?? null);
  if (!view || !open) return null;
  const { e, close } = open;
  if (e.type === 'CampaignStalled') {
    const c = campaignsOf(view, st().orders[st().seat] ?? []).find((x) => x.city === e.city);
    return <div ref={card} className="campaign-dispatch panel" role="dialog" aria-labelledby="campaign-dispatch-title" data-testid="campaign-stalled">
      <Icon name="mark-campaign" size={30} className="campaign-seal" />
      <div className="campaign-kicker">Campaign stalled</div>
      <h3 id="campaign-dispatch-title" className="campaign-title big">{e.city_name} holds out</h3>
      {c?.target && !canTakeCity(c.members)
        ? <NeedsMelee view={view} city={e.city_name} reinforcement={nearestReinforcement(view, st().orders[st().seat] ?? [], c.target.pos)} close={close} />
        : <p className="campaign-line">{CAMPAIGN_STALL_TURNS} turns without harming the city. Send more units, bring Siege, or give orders yourself.</p>}
      <div className="campaign-actions">
        <button className="campaign-go" autoFocus onClick={close}>Keep attacking</button>
        <button className="campaign-not-now" onClick={() => { if (c) { edit(c.members.map((u) => u.id), null); st().select({ kind: 'unit', id: c.members[0]!.id }, true); } close(); }}>Give orders myself</button>
      </div>
    </div>;
  }
  const army = (e.army ?? []).flatMap((id) => view.units.filter((u) => u.id === id));
  const next = army.length ? nextTarget(view, army) : null;
  return <div ref={card} className="campaign-dispatch panel" role="dialog" aria-labelledby="campaign-dispatch-title" data-testid="campaign-fallen">
    <Icon key={e.city} name="mark-campaign" size={30} className={animate ? "campaign-seal campaign-stamp" : "campaign-seal"} />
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
  const phone = usePhoneLayout();
  return <div className="hint-settings" onKeyDown={(e) => e.stopPropagation()}>
    {phone ? <OnOffRow label="Offer campaigns" on={enabled} set={setEnabled} />
      : <label><input type="checkbox" checked={enabled} onChange={(e) => setEnabled(e.target.checked)} />Offer campaigns</label>}
    <p className="campaign-note">Asks when {CAMPAIGN_OFFER_AT} of your units head for one enemy city.</p>
  </div>;
}
