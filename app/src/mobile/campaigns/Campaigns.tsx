// Campaigns on the phone (docs/design/phone-native/02-spec.md, section 7 "Campaign"; issue 2142): This turn's row per
// campaign, the campaign section of a member's unit page (its track, army, the city and Call off), and the plate that
// offers a campaign when units are sent at one enemy city, or reports one that took its city or stalled. The words are
// campaignView.ts and the rules campaigns.ts, both shared with the desktop cards (ui/Campaigns.tsx).
import { useEffect, useRef, useState } from 'react';
import {
  CAMPAIGN_GATHER_RADIUS, CAMPAIGN_STALL_TURNS, PHASES, PREPARED_PERCENT, PREPARED_TURNS, campaignOf, campaignOffer, campaignPhase, campaignsOf,
  canTakeCity, effectiveCampaignMaintain, nearestReinforcement, phaseLabel, setCampaign, setCampaignMaintain, toggleCampaignMaintain, useCampaignOffers, type Campaign,
} from '../../campaigns';
import { armyWords, campaignUnitName, cityDefence, inTheWay, nextTarget, offerGroups, stageLine, useOpenDispatch, wallsWords } from '../../campaignView';
import { itemName, unitIconName } from '../../data';
import { feel } from '../../feel';
import { isReadOnlyObserver, useGame } from '../../store';
import type { CityId, Faction, PlayerView, UnitId, UnitKind, UnitView } from '../../types';
import { unitThumbUrl, unitCardUrl } from '../../unitArt';
import { Icon } from '../../ui/index';
import './campaign.css';

const st = () => useGame.getState();

function edit(units: UnitId[], city: CityId | null) {
  st().editOrders((orders, view) => setCampaign(orders, view, units, city));
  feel.select();
}

const selectUnit = (id: number) => { st().select({ kind: 'unit', id }, true); feel.select(); };

function compositionWords(list: readonly [UnitKind, number][], faction?: Faction): string {
  return list
    .map(([kind, count]) => `${count} ${itemName({ kind: 'Unit', unit: kind }, faction)}`)
    .join(', ');
}

function MobileCampaignMaintain({ view, c }: { view: PlayerView; c: Campaign }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const observer = useGame(isReadOnlyObserver);
  const [suppliersOpen, setSuppliersOpen] = useState(false);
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
  const done = observer || view.finished;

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
    <div data-testid="campaign-maintain">
      <h3 className="m-sec">Mobilization</h3>
      <ul className="m-rows">
        <li>
          <button
            type="button"
            className="m-row m-switch-row"
            role="switch"
            data-testid="campaign-maintain-toggle"
            aria-checked={m.maintain}
            disabled={done || (!m.maintain && !m.canMaintain)}
            onClick={() => toggleMaintain(!m.maintain)}
          >
            <span className="m-row-art m-emblem"><Icon name="mark-campaign" size={18} /></span>
            <span className="m-row-text">
              <span className="m-row-line"><b>Maintain this force</b></span>
              <small data-testid={!m.maintain && m.blocker ? 'campaign-maintain-blocker' : 'campaign-maintain-target'}>
                {!m.maintain && m.blocker
                  ? `${m.blocker}.`
                  : m.maintain
                    ? targetComp.length > 0
                      ? `Target: ${compositionWords(targetComp, faction)}`
                      : 'Locks current army at turn end'
                    : 'Auto-queue replacement units from chosen cities'}
              </small>
            </span>
            <span className={`m-switch${m.maintain ? ' on' : ''}`} aria-hidden="true" />
          </button>
        </li>
        {m.maintain && targetComp.length > 0 && (
          <li data-testid="campaign-maintain-missing">
            <div className="m-row">
              <span className="m-row-text">
                <span className="m-row-line"><b>Still to queue</b></span>
                <small className={missing.length > 0 ? 'm-neg' : undefined}>
                  {missing.length > 0 ? compositionWords(missing, faction) : 'None'}
                </small>
              </span>
            </div>
          </li>
        )}
        {m.maintain && m.suppliersPaused && (
          <li data-testid="campaign-suppliers-paused">
            <button type="button" className="m-row alarm" disabled={done} onClick={() => update(true, [])}>
              <span className="m-row-art m-emblem alarm"><Icon name="ui-alert" size={18} /></span>
              <span className="m-row-text">
                <span className="m-row-line"><b>Replacement supply paused</b></span>
                <small>Chosen supplier cities were lost · tap to use nearest cities</small>
              </span>
            </button>
          </li>
        )}
        {m.maintain && !observer && eligibleSuppliers.length > 0 && (
          <li data-testid="campaign-suppliers">
            <button
              type="button"
              className="m-row"
              aria-expanded={suppliersOpen}
              data-testid="campaign-suppliers-toggle"
              onClick={() => { setSuppliersOpen((open) => !open); feel.select(); }}
            >
              <span className="m-row-text">
                <span className="m-row-line"><b>Suppliers</b></span>
                <small>{m.suppliersPaused ? 'Paused' : selectedNames.length > 0 ? selectedNames.join(', ') : 'Automatic (near front)'}</small>
              </span>
              <Icon name={suppliersOpen ? 'ui-chevron-up' : 'ui-chevron-down'} size={14} />
            </button>
          </li>
        )}
        {m.maintain && suppliersOpen && !observer && eligibleSuppliers.length > 0 && (
          <>
            <li>
              <button
                type="button"
                className="m-row m-switch-row"
                role="switch"
                data-testid="campaign-suppliers-auto"
                aria-checked={m.suppliers.length === 0 && !m.suppliersPaused}
                disabled={view.finished}
                onClick={() => update(true, [])}
              >
                <span className="m-row-text">
                  <span className="m-row-line"><b>Automatic</b></span>
                  <small>Nearest idle cities</small>
                </span>
                <span className={`m-switch${m.suppliers.length === 0 && !m.suppliersPaused ? ' on' : ''}`} aria-hidden="true" />
              </button>
            </li>
            {eligibleSuppliers.map((sup) => {
              const checked = m.suppliers.includes(sup.id);
              return (
                <li key={sup.id}>
                  <button
                    type="button"
                    className="m-row m-switch-row"
                    role="switch"
                    data-testid={`campaign-supplier-${sup.id}`}
                    aria-checked={checked}
                    disabled={view.finished}
                    onClick={() => toggleSupplier(sup.id)}
                  >
                    <span className="m-row-text">
                      <span className="m-row-line"><b>{sup.name}</b></span>
                    </span>
                    <span className={`m-switch${checked ? ' on' : ''}`} aria-hidden="true" />
                  </button>
                </li>
              );
            })}
          </>
        )}
      </ul>
    </div>
  );
}

/** March, Gather, Assault, Taken: the campaign's place as a row of steps. */
function Track({ c }: { c: Campaign }) {
  const { phase } = campaignPhase(c);
  const at = PHASES.findIndex((p) => p.phase === phase);
  return <ol className="m-camp-track" aria-label={`Campaign: ${phaseLabel(c)}`}>
    {PHASES.map((p, i) => <li key={p.phase} className={i < at ? 'done' : i === at ? 'now' : ''} aria-current={i === at ? 'step' : undefined}>{p.label}</li>)}
  </ol>;
}

/** An army with no melee or mounted unit cannot take the city: say so, and offer the nearest idle one that can. */
function NeedsMelee({ view, city, reinforcement, onPick }: { view: PlayerView; city: string; reinforcement?: UnitView; onPick?: () => void }) {
  return <div className="m-camp-warn" role="status" data-testid="campaign-needs-melee">
    <p className="m-line warn">This army can’t take {city}. Send a melee or mounted unit to enter it.</p>
    {reinforcement && <button type="button" className="m-btn" onClick={() => { onPick?.(); selectUnit(reinforcement.id); }}>Select {campaignUnitName(view, reinforcement)}</button>}
  </div>;
}

const art = (view: PlayerView, kind: string) => {
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  return unitThumbUrl(kind as UnitKind, faction) ?? unitCardUrl(kind as UnitKind, faction);
};

/** This turn: one row per campaign, its stage and size; a row selects its first unit. */
export function CampaignRows({ view, onGo }: { view: PlayerView; onGo: () => void }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const list = campaignsOf(view, orders).filter((c) => c.target);
  if (!list.length) return null;
  return <>
    <h3 className="m-sec">Campaigns</h3>
    <ul className="m-rows" data-testid="campaign-rows">
      {list.map((c) => <li key={c.city}><button type="button" className="m-row" data-testid="campaign-row" onClick={() => { onGo(); selectUnit(c.members[0]!.id); }}>
        <span className="m-row-art m-emblem"><Icon name="mark-campaign" size={20} /></span>
        <span className="m-row-text"><span className="m-row-line">Campaign against <b>{c.target!.name}</b></span>
          <small className={canTakeCity(c.members) ? undefined : 'm-neg'}>{phaseLabel(c)} · {c.members.length} unit{c.members.length === 1 ? '' : 's'}</small></span>
        <Icon name="ui-chevron-down" size={14} className="m-chev" />
      </button></li>)}
    </ul>
  </>;
}

/** The unit page's campaign section, for a member: its track, its army, the city it besieges, and Call off. */
export function CampaignSection({ view, unit, onClose }: { view: PlayerView; unit: UnitView; onClose: () => void }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const [armed, setArmed] = useState(false);
  const disarm = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(disarm.current), []);
  const city = campaignOf(unit, orders);
  const c = campaignsOf(view, orders).find((x) => x.city === city);
  if (!c || !c.target) return null;
  const d = cityDefence(c.target);
  const foes = inTheWay(view, orders, c.target);
  const callOff = () => {
    if (!armed) { setArmed(true); feel.select(); window.clearTimeout(disarm.current); disarm.current = window.setTimeout(() => setArmed(false), 4000); return; }
    edit(c.members.map((u) => u.id), null);
    onClose();
  };
  // The track already names the stage; the stage line adds only what March does not (who has gathered, the bonus).
  const marching = campaignPhase(c).phase === 'March';
  return <section className="m-camp" data-testid="campaign-section" aria-label={`Campaign against ${c.target.name}`}>
    <h3 className="m-sec m-camp-head"><Icon name="mark-campaign" size={16} /><span className="m-camp-title">Campaign against {c.target.name}</span>
      <span className="m-mut">{c.record ? `Turn ${view.turn - c.record.started + 1}` : 'Begins at turn end'}</span></h3>
    {canTakeCity(c.members)
      ? <><Track c={c} />{!marching && <p className="m-line" data-testid="campaign-stage">{stageLine(c)}</p>}</>
      : <NeedsMelee view={view} city={c.target.name} reinforcement={nearestReinforcement(view, orders, c.target.pos)} onPick={onClose} />}
    <ul className="m-rows" aria-label={`Army, ${c.members.length}`} data-testid="campaign-army">
      {c.members.map((u) => {
        const pic = art(view, u.kind);
        return <li key={u.id} className={u.id === unit.id ? 'on' : undefined}><button type="button" className="m-row" aria-current={u.id === unit.id || undefined}
          onClick={() => { if (u.id !== unit.id) { onClose(); selectUnit(u.id); } }}>
          {pic ? <img className="m-row-art" src={pic} alt="" width={40} height={40} draggable={false} /> : <span className="m-row-art" />}
          <span className="m-row-text"><span className="m-row-line"><b>{campaignUnitName(view, u)}</b>{u.id === unit.id ? <span className="m-mut"> · this unit</span> : null}</span></span>
          <span className="m-row-val"><span className={`m-meter${u.hp < 35 ? ' low' : u.hp < 70 ? ' mid' : ''}`} role="img" aria-label={`Health ${u.hp}`}><i style={{ width: `${u.hp}%` }} /></span><b>{u.hp}</b></span>
        </button></li>;
      })}
      <li><div className="m-row" data-testid="campaign-city">
        <span className="m-row-art m-emblem bad"><Icon name="city" size={18} /></span>
        <span className="m-row-text"><span className="m-row-line"><b>{c.target.name}</b></span>
          <small>In the way: {foes.length ? armyWords(view, foes) : 'none seen'}{c.record?.lost ? ` · ${c.record.lost} of yours lost` : ''}</small></span>
        <span className="m-row-val"><Icon name="ui-siege" size={14} /><b>{d.now}</b><span className="m-mut">/{d.max}</span></span>
      </div></li>
    </ul>
    <MobileCampaignMaintain view={view} c={c} />
    <div className="m-unit-foot">
      <button type="button" className={`m-link m-danger${armed ? ' armed' : ''}`} data-testid="campaign-call-off" onClick={callOff}>{armed ? 'Tap again to call off' : 'Call off'}</button>
      <span className="m-mut">{armed ? 'Every unit waits for your orders' : `To add a unit, send it to attack ${c.target.name}.`}</span>
    </div>
  </section>;
}

/** The plate's frame: a kit sheet over the dimmed map, the campaign seal and the question, the dock's two answers. */
function Plate({ testid, kicker, title, onDim, children, dock }: { testid: string; kicker: string; title: string; onDim: () => void; children: React.ReactNode; dock: React.ReactNode }) {
  useEffect(() => { feel.sheet(); }, [testid, title]);
  // Keyed by plate: a new plate gets fresh buttons, not the tapped one still pressed from the plate before.
  return <>
    <div className="m-dim" aria-hidden="true" onClick={onDim} />
    <section key={testid} className="m-fl m-sheet m-camp-plate" role="dialog" aria-labelledby={`${testid}-title`} data-testid={testid} data-game-overlay="">
      <header className="m-sh m-camp-plate-head">
        <span className="m-row-art m-emblem"><Icon name="mark-campaign" size={22} /></span>
        <span className="m-camp-plate-title"><small className="m-mut">{kicker}</small><h2 id={`${testid}-title`}>{title}</h2></span>
      </header>
      <div className="m-sheet-body">{children}</div>
      <footer className="m-sheet-foot">{dock}</footer>
    </section>
  </>;
}

/** The offer: units sent at one enemy city (three, or any for a city a campaign already attacks). Not now (or the dim)
 * holds it back until another unit is sent there; Stop offering turns offers off (Settings turns them back on). */
function LaunchPlate({ view }: { view: PlayerView }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const declined = useGame((s) => s.campaignDeclined);
  const enabled = useCampaignOffers((s) => s.enabled);
  const offer = campaignOffer(view, orders, declined, enabled);
  if (!offer) return null;
  const { city, units, joining } = offer;
  const foes = inTheWay(view, orders, city);
  const d = cityDefence(city);
  const groups = offerGroups(view, units, city);
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const decline = () => { st().set({ campaignDeclined: [...declined, { city: city.id, units: units.map((u) => u.id) }] }); feel.select(); };
  const stop = () => { useCampaignOffers.getState().setEnabled(false); feel.select(); };
  const launch = () => { edit(units.map((u) => u.id), city.id); feel.commit(); };
  const takes = canTakeCity(units) || canTakeCity(joining?.members ?? []);
  return <Plate testid="campaign-launch" kicker={joining ? `Campaign against ${city.name}` : 'Campaign'} title={joining ? 'Join the campaign?' : `Take ${city.name}?`} onDim={decline}
    dock={<>
      <button type="button" className="m-btn grow" data-testid="campaign-not-now" onClick={decline}>Not now</button>
      <button type="button" className="m-btn pri grow" data-primary-action data-testid="campaign-go" onClick={launch}>{joining ? 'Add them to the campaign' : 'Launch campaign'}</button>
    </>}>
    {takes ? <p className="m-line">{joining ? `They join the army and attack ${city.name} with it.` : `These units march on ${city.name} and attack together until it falls, without your orders.`}</p>
      : <NeedsMelee view={view} city={city.name} />}
    <ul className="m-rows" aria-label="Your units">
      {groups.rows.map((g) => <li key={g.key}><div className="m-row" data-testid="campaign-offer-unit">
        <span className="m-row-art m-emblem"><Icon name={unitIconName(g.kind as UnitKind, faction)} size={20} /></span>
        <span className="m-row-text"><span className="m-row-line"><b>{g.label}</b></span><small className={g.hurt ? 'm-neg' : undefined}>{g.where}{g.health ? ` · ${g.health}` : ''}</small></span>
      </div></li>)}
      {groups.rest && <li><div className="m-row"><span className="m-row-art m-emblem"><Icon name="mark-campaign" size={18} /></span>
        <span className="m-row-text"><span className="m-row-line">{groups.rest.label}</span>{groups.rest.hurt > 0 && <small className="m-neg">{groups.rest.hurt} hurt</small>}</span></div></li>}
      <li><div className="m-row" data-testid="campaign-offer-city">
        <span className="m-row-art m-emblem bad"><Icon name="city" size={18} /></span>
        <span className="m-row-text"><span className="m-row-line"><b>{city.name}</b> · {wallsWords(city)}</span><small>In the way: {foes.length ? armyWords(view, foes) : 'none seen'}</small></span>
        <span className="m-row-val"><Icon name="ui-siege" size={14} /><b>{d.now}</b><span className="m-mut">/{d.max}</span></span>
      </div></li>
    </ul>
    {!joining && <p className="m-line">They gather within {CAMPAIGN_GATHER_RADIUS} tiles first, then attack with +{PREPARED_PERCENT}% strength for {PREPARED_TURNS} turns.</p>}
    <button type="button" className="m-link m-camp-stop" data-testid="campaign-stop" onClick={stop}>Stop offering campaigns</button>
  </Plate>;
}

/** After the turn: a city fallen (with the army's next target) or a campaign stalled, one at a time, once the report is closed. */
function DispatchPlate({ view }: { view: PlayerView }) {
  const open = useOpenDispatch();
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  if (!open) return null;
  const { e, close } = open;
  if (e.type === 'CampaignStalled') {
    const c = campaignsOf(view, orders).find((x) => x.city === e.city);
    const mine = () => { if (c) { edit(c.members.map((u) => u.id), null); selectUnit(c.members[0]!.id); } close(); };
    return <Plate testid="campaign-stalled" kicker="Campaign stalled" title={`${e.city_name} holds out`} onDim={close}
      dock={<>
        <button type="button" className="m-btn grow" data-testid="campaign-orders-myself" onClick={mine}>Give orders myself</button>
        <button type="button" className="m-btn pri grow" data-primary-action data-testid="campaign-keep" onClick={() => { close(); feel.select(); }}>Keep attacking</button>
      </>}>
      {c?.target && !canTakeCity(c.members)
        ? <NeedsMelee view={view} city={e.city_name} reinforcement={nearestReinforcement(view, orders, c.target.pos)} onPick={close} />
        : <p className="m-line">No damage to the city for {CAMPAIGN_STALL_TURNS} turns. Send more units, bring Siege, or give orders yourself.</p>}
    </Plate>;
  }
  const army = (e.army ?? []).flatMap((id) => view.units.filter((u) => u.id === id));
  const next = army.length ? nextTarget(view, army) : null;
  return <Plate testid="campaign-fallen" kicker={`Campaign · ${e.turns} turn${e.turns === 1 ? '' : 's'}`} title={`${e.city_name} has fallen`} onDim={close}
    dock={<>
      <button type="button" className={`m-btn grow${next ? '' : ' pri'}`} data-primary-action={next ? undefined : true} data-testid="campaign-orders-myself"
        onClick={() => { if (army[0]) selectUnit(army[0].id); close(); }}>Give orders myself</button>
      {next && <button type="button" className="m-btn pri grow" data-primary-action data-testid="campaign-next" onClick={() => { edit(army.map((u) => u.id), next.id); feel.commit(); close(); }}>Next: {next.name}</button>}
    </>}>
    <ul className="m-rows">
      <li><div className="m-row"><span className="m-row-art m-emblem"><Icon name="mark-campaign" size={18} /></span>
        <span className="m-row-text"><span className="m-row-line"><b>Army</b></span><small>{army.length ? armyWords(view, army) : 'None left'}</small></span></div></li>
      <li><div className="m-row"><span className={`m-row-art m-emblem${e.lost ? ' bad' : ''}`}><Icon name="ui-tally-kill" size={18} /></span>
        <span className="m-row-text"><span className="m-row-line"><b>Units lost</b></span></span>
        <span className="m-row-val"><b className={e.lost ? 'm-neg' : undefined}>{e.lost ? `−${e.lost}` : 'None'}</b></span></div></li>
    </ul>
  </Plate>;
}

/** The campaign plates the shell shows over the map: a dispatch after the turn first, else the offer. */
export function CampaignPlates({ view }: { view: PlayerView }) {
  const dispatch = useOpenDispatch();
  return dispatch ? <DispatchPlate view={view} /> : <LaunchPlate view={view} />;
}
