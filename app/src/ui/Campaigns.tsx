// Campaigns on screen: the offer when units are sent at one enemy city, the army card on a member's
// unit card, the This Turn row, and the dispatch when a campaign ends or stalls.
import { useLayoutEffect, useRef } from 'react';
import { isReadOnlyObserver, useGame } from '../store';

// The words (army, stage, where each unit stands, the next target) live in campaignView.ts, shared with the phone.
export { armyWords, inTheWay } from '../campaignView';
import type { CityId, CityView, Faction, PlayerView, UnitId, UnitKind, UnitView } from '../types';
import {
  CAMPAIGN_GATHER_RADIUS, CAMPAIGN_OFFER_AT, CAMPAIGN_STALL_TURNS, PHASES, PREPARED_PERCENT, PREPARED_TURNS, campaignChoiceFor, campaignOf, campaignOffer, campaignPhase,
  campaignsOf, canTakeCity, effectiveCampaignMaintain, nearestReinforcement, phaseLabel, setCampaign, setCampaignMaintain, toggleCampaignMaintain, useCampaignOffers, type Campaign,
} from '../campaigns';
import { armyWords, campaignUnitName as unitName, cityDefence as defence, inTheWay, nextTarget, offerGroups, stageLine, useOpenDispatch, wallsWords } from '../campaignView';
import { itemName, unitIconName } from '../data';
import { healthColor } from '../theme';
import { Bar, Icon } from './bits';
import { feel, useCombatFx } from '../feel';
import { mapViewport, slideMap } from '../map/camera';
import { tileOnScreen } from '../map/screenPos';
import './Campaigns.css';

const st = () => useGame.getState();

function edit(units: UnitId[], city: CityId | null) {
  st().editOrders((orders, view) => setCampaign(orders, view, units, city));
  feel.select();
}

function Track({ c }: { c: Campaign }) {
  const { phase } = campaignPhase(c);
  const at = PHASES.findIndex((p) => p.phase === phase);
  return <ol className="campaign-track" aria-label={`Campaign: ${phaseLabel(c)}`}>
    {PHASES.map((p, i) => <li key={p.phase} className={i < at ? 'done' : i === at ? 'now' : ''} aria-current={i === at ? 'step' : undefined}>{p.label}</li>)}
  </ol>;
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

function compositionWords(list: readonly [UnitKind, number][], faction?: Faction): string {
  return list
    .map(([kind, count]) => `${count} ${itemName({ kind: 'Unit', unit: kind }, faction)}`)
    .join(', ');
}

function CampaignMaintainSection({ view, c }: { view: PlayerView; c: Campaign }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const observer = useGame(isReadOnlyObserver);
  if (!view.rule_experiments?.mobilization) return null;
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const m = effectiveCampaignMaintain(view, orders, c.city, c.members.length > 0);
  const targetComp = c.record?.target_composition ?? [];
  const missing = c.record?.missing_units ?? [];
  const eligibleSuppliers = view.cities
    .filter((city) => city.owner === view.me && !city.razing && (city.detail?.disposition ?? 'Annexed') === 'Annexed')
    .sort((a, b) => a.name.localeCompare(b.name));
  const selectedNames = m.suppliers
    .map((id) => view.cities.find((city) => city.id === id)?.name)
    .filter((name): name is string => Boolean(name));

  const update = (maintain: boolean, suppliers: CityId[] = m.suppliers) => {
    st().editOrders((list, v) => setCampaignMaintain(list, v, c.city, maintain, suppliers), 'commit');
    feel.select();
  };

  const toggleMaintain = (maintain: boolean) => {
    st().editOrders((list, v) => toggleCampaignMaintain(list, v, c.city, maintain), 'commit');
    feel.select();
  };

  const toggleSupplier = (cityId: CityId) => {
    const next = m.suppliers.includes(cityId)
      ? m.suppliers.filter((id) => id !== cityId)
      : [...m.suppliers, cityId];
    update(true, next);
  };

  return (
    <div className="campaign-group campaign-maintain" data-testid="campaign-maintain">
      <label className={`campaign-maintain-toggle${!m.maintain && !m.canMaintain ? ' disabled' : ''}`}>
        <input
          type="checkbox"
          data-testid="campaign-maintain-toggle"
          checked={m.maintain}
          disabled={observer || view.finished || (!m.maintain && !m.canMaintain)}
          onChange={(e) => toggleMaintain(e.target.checked)}
        />
        <span>Maintain this force</span>
      </label>
      {!m.maintain && m.blocker && (
        <p className="campaign-note" data-testid="campaign-maintain-blocker">{m.blocker}.</p>
      )}
      {m.maintain && (
        <>
          <div className="campaign-pair" data-testid="campaign-maintain-target">
            <span>Target force</span>
            <span>
              {targetComp.length > 0
                ? compositionWords(targetComp, faction)
                : 'Locks current army at turn end'}
            </span>
          </div>
          {targetComp.length > 0 && (
            <div className="campaign-pair" data-testid="campaign-maintain-missing">
              <span>Missing</span>
              <span className={missing.length > 0 ? 'bad' : undefined}>
                {missing.length > 0 ? compositionWords(missing, faction) : 'Full strength'}
              </span>
            </div>
          )}
          {m.suppliersPaused && (
            <div className="campaign-line campaign-warning" role="status" data-testid="campaign-suppliers-paused">
              <b>Replacement supply paused.</b> Chosen supplier cities were lost.
              {!observer && !view.finished && (
                <button type="button" className="btn" onClick={() => update(true, [])}>
                  Use nearest cities
                </button>
              )}
            </div>
          )}
          {!observer && eligibleSuppliers.length > 0 && (
            <details className="campaign-suppliers" data-testid="campaign-suppliers">
              <summary>
                Suppliers · {m.suppliersPaused ? 'Paused' : selectedNames.length > 0 ? selectedNames.join(', ') : 'Automatic (near front)'}
              </summary>
              <div className="campaign-supplier-list">
                <button
                  type="button"
                  className={`campaign-supplier-auto${m.suppliers.length === 0 && !m.suppliersPaused ? ' on' : ''}`}
                  data-testid="campaign-suppliers-auto"
                  disabled={view.finished}
                  onClick={() => update(true, [])}
                >
                  Automatic (nearest idle cities)
                </button>
                {eligibleSuppliers.map((sup) => (
                  <label key={sup.id} className="campaign-supplier-opt">
                    <input
                      type="checkbox"
                      data-testid={`campaign-supplier-${sup.id}`}
                      checked={m.suppliers.includes(sup.id)}
                      disabled={view.finished}
                      onChange={() => toggleSupplier(sup.id)}
                    />
                    <span>{sup.name}</span>
                  </label>
                ))}
              </div>
            </details>
          )}
        </>
      )}
    </div>
  );
}

/** The army card, on the unit card of any member. */
export function CampaignCard({ view, unit }: { view: PlayerView; unit: UnitView }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const city = campaignOf(unit, orders);
  const c = campaignsOf(view, orders).find((x) => x.city === city);
  if (!c || !c.target) return null;
  const d = defence(c.target);
  const foes = inTheWay(view, orders, c.target);
  return <section className="campaign-card" data-testid="campaign-card" aria-label={`Campaign against ${c.target.name}`}>
    <div className="campaign-kicker">Campaign{c.record ? ` · turn ${view.turn - c.record.started + 1}` : ' · begins at turn end'}</div>
    <h4 className="campaign-title">Campaign against {c.target.name}</h4>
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
    <CampaignMaintainSection view={view} c={c} />
    <div className="campaign-actions">
      <button className="btn" onClick={() => edit([unit.id], null)}>Leave campaign</button>
      <button className="btn danger" onClick={() => edit(c.members.map((u) => u.id), null)}>Call off</button>
    </div>
    <p className="campaign-note">To add a unit, send it to attack {c.target.name}.</p>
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
      <span className="campaign-lbl">Campaign against {c.target!.name}</span>
      <span>{phaseLabel(c)} · {c.members.length} unit{c.members.length === 1 ? '' : 's'}</span>
    </button>)}
  </div>;
}

/**
 * The offer names the units it would send by kind and where they stand ("3 Horsemen · Near Agra", "Rifleman · In
 * Therapne"), so a unit sent there by mistake shows as itself, not hidden in a count.
 */
function ArmyRows({ view, units, city }: { view: PlayerView; units: UnitView[]; city: CityView }) {
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const { rows, rest } = offerGroups(view, units, city);
  return <>{rows.map((g) => <div key={g.key} className="campaign-pair" data-testid="campaign-offer-unit"><span className="campaign-kind"><Icon name={unitIconName(g.kind, faction)} size={16} />{g.label}</span>
    <span className={g.hurt ? 'bad' : undefined}>{g.where}{g.health ? ` · ${g.health}` : ''}</span></div>)}
  {rest && <div className="campaign-pair"><span>{rest.label}</span>{rest.hurt > 0 && <span className="bad">{rest.hurt} hurt</span>}</div>}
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
    const el = card.current, at = tileOnScreen({ q, r });
    if (!el || !at || !mapViewport()) return;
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
    slideMap(at, to);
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
  const walls = wallsWords(city);
  return <div ref={card} className="campaign-launch" role="dialog" aria-labelledby="campaign-launch-title" data-testid="campaign-launch">
    <div className="campaign-body">
      <div className="campaign-head">
        <Icon name="mark-campaign" size={26} className="campaign-seal" />
        <div>
          <div className="campaign-kicker">{joining ? `Campaign against ${city.name}` : 'Campaign'}</div>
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
      {!joining && <p className="campaign-note">They gather within {CAMPAIGN_GATHER_RADIUS} tiles first, then attack with +{PREPARED_PERCENT}% strength for {PREPARED_TURNS} turns.</p>}
    </div>
    <div className="campaign-launch-actions">
      <button className="campaign-go" onClick={() => edit(units.map((u) => u.id), city.id)}>{joining ? 'Add them to the campaign' : 'Launch campaign'}</button>
      <button className="campaign-not-now" onClick={decline}>Not now</button>
      <button className="campaign-stop" onClick={stop}>Stop offering campaigns</button>
    </div>
  </div>;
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
        : <p className="campaign-line">No damage to the city for {CAMPAIGN_STALL_TURNS} turns. Send more units, bring Siege, or give orders yourself.</p>}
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

/** Settings: offer campaigns when units are sent at one enemy city. The unit card's Campaign button works either way. */
export function CampaignSettings() {
  const { enabled, setEnabled } = useCampaignOffers();
  return <div className="hint-settings" onKeyDown={(e) => e.stopPropagation()}>
    <label><input type="checkbox" checked={enabled} onChange={(e) => setEnabled(e.target.checked)} />Offer campaigns</label>
    <p className="campaign-note">Asks when {CAMPAIGN_OFFER_AT} of your units head for one enemy city.</p>
  </div>;
}
