// Industry (Beta) Provinces & Outposts UI inside CityPanel (#3333):
// - Conquest Disposition card for freshly conquered Pending cities (Annex / Occupy / Raze)
// - Occupied Outpost status & Annex / Raze actions
// - Option B2 abstracted Province member view with explicit opt-in manual build override
// - Provincial Seat standing programme selector, Pattern summary/ETA, and member cities
import { useEffect, useState } from 'react';
import { setCityAutomation, storedCityAutomationFocus } from '../automation';
import { itemName } from '../data';
import { feel } from '../feel';
import {
  PROVINCE_PROGRAMMES,
  canEstablishProvinceSeat,
  effectiveProvinceOverride,
  effectiveProvinceProgramme,
  effectiveProvinceSeat,
  outpostGarrisoned,
  pendingDispositionOrder,
  programmeSummary,
  provinceForSeat,
  provinceWillScheduleBuild,
  withCityDisposition,
  withProvinceOverride,
  withProvinceProgramme,
  withProvinceSeat,
  withoutCityDisposition,
} from '../provinces';
import { occupiedLine } from '../limitedWars';
import { useGame } from '../store';
import type { CityDispositionChoice, CityView, Faction, Order, PlayerView, ProductionItem } from '../types';
import { Amounts } from './Amounts';
import { RazeConfirm, RazeForecast } from './RazeConfirm';
import { useFocusBack } from '../useFocusBack';
import './CityProvinces.css';

interface Props {
  view: PlayerView;
  city: CityView;
  orders: readonly Order[];
  faction?: Faction;
  noGold: boolean;
  producing: ProductionItem | null;
  razeTurns: number;
  observerActive: boolean;
}

const CHOICE_LABEL: Record<CityDispositionChoice, string> = {
  Annex: 'Annex',
  Occupy: 'Occupy',
  Raze: 'Raze',
};

/** Conquest disposition prompt for Pending cities, or status & actions for Occupied outposts. */
export function CityDispositionSection({ view, city, orders, noGold, razeTurns, observerActive }: Props) {
  const editOrders = useGame((s) => s.editOrders);
  const [razeConfirmCity, setRazeConfirmCity] = useState<number | null>(null);
  useEffect(() => {
    setRazeConfirmCity((prev) => (prev === city.id ? prev : null));
  }, [city.id]);
  const razeButton = useFocusBack();
  const keep = () => { razeButton.back(); setRazeConfirmCity(null); };
  const d = city.detail;
  const occupied = occupiedLine(view, city);
  if (occupied) {
    const enemy = view.players.find((p) => p.id === city.occupied_from)?.team;
    return <section className="cp-block cp-disposition" data-testid="occupied-city-card" aria-label={`${city.name} is occupied`}>
      <div className="cp-prov-kicker">Occupied city</div>
      <p className="cp-prov-note">{occupied}</p>
      {!observerActive && enemy !== undefined && <div className="cp-prov-actions">
        <button type="button" className="btn primary" data-testid="occupied-peace" disabled={view.finished}
          onClick={() => useGame.getState().set({ diplomacyTakeover: { mode: 'deal', team: enemy, kind: 'Peace' } })}>Offer Peace</button>
      </div>}
    </section>;
  }
  if (!view.rule_experiments?.provinces || city.owner !== view.me || !d) return null;

  const disposition = d.disposition ?? 'Annexed';
  if (disposition === 'Annexed') return null;

  const pending = pendingDispositionOrder(orders, city.id);
  const razeConfirm = razeConfirmCity === city.id && pending?.disposition !== 'Raze';
  const garrisoned = outpostGarrisoned(view, city);
  const razeBlocked = Boolean(d.raze_blocker || city.original_capital);
  const choose = (choice: CityDispositionChoice) => {
    setRazeConfirmCity(null);
    editOrders((list) => withCityDisposition(list, city.id, choice), 'commit');
    feel.select();
  };
  const undo = () => {
    setRazeConfirmCity(null);
    editOrders((list) => withoutCityDisposition(list, city.id));
    feel.select();
  };

  if (disposition === 'Pending') {
    const canOccupy = !city.original_capital && !city.is_capital && city.founder !== view.me;
    return (
      <section className="cp-block cp-disposition" data-testid="conquest-disposition-card" aria-label={`Conquest disposition for ${city.name}`}>
        <div className="cp-prov-kicker">Conquered city · choose disposition</div>
        <h4 className="cp-prov-title">Decide the fate of {city.name}</h4>
        {pending && (
          <div className="cp-prov-queued" role="status" data-testid="disposition-queued">
            <span>Queued: <b>{CHOICE_LABEL[pending.disposition]}</b> at turn end</span>
            {!observerActive && (
              <button type="button" className="btn quiet" disabled={view.finished} onClick={undo}>
                Undo
              </button>
            )}
          </div>
        )}
        {razeConfirm ? (
          <RazeConfirm
            view={view}
            city={city}
            orders={orders}
            noGold={noGold}
            disabled={observerActive || view.finished}
            onCancel={keep}
            onConfirm={() => choose('Raze')}
          />
        ) : (
          <div className="cp-disp-options" data-advisor="conquestDisposition">
            <button
              type="button"
              className={`cp-disp-btn${pending?.disposition === 'Annex' ? ' on' : ''}`}
              data-testid="disposition-annex"
              disabled={observerActive || view.finished}
              aria-pressed={pending?.disposition === 'Annex'}
              onClick={() => choose('Annex')}
            >
              <span className="cp-disp-name">Annex</span>
              <span className="cp-disp-desc">
                Becomes a full city after resistance ends.
                {d.annex_remaining_production != null && d.annex_remaining_production > 0 && (
                  <> <Amounts text={`Needs ${d.annex_remaining_production} Production to match Pattern.`} /></>
                )}
              </span>
            </button>
            {canOccupy && (
              <button
                type="button"
                className={`cp-disp-btn${pending?.disposition === 'Occupy' ? ' on' : ''}`}
                data-testid="disposition-occupy"
                disabled={observerActive || view.finished}
                aria-pressed={pending?.disposition === 'Occupy'}
                onClick={() => choose('Occupy')}
              >
                <span className="cp-disp-name">Occupy</span>
                <span className="cp-disp-desc">No upkeep. Your military unit keeps roads and deposits active here.</span>
              </button>
            )}
            <button
              ref={razeButton.ref}
              type="button"
              className={`cp-disp-btn danger${pending?.disposition === 'Raze' ? ' on' : ''}`}
              data-testid="disposition-raze"
              disabled={observerActive || view.finished || razeBlocked}
              aria-pressed={pending?.disposition === 'Raze'}
              onClick={() => {
                if (pending?.disposition === 'Raze') return;
                setRazeConfirmCity(city.id);
                feel.select();
              }}
            >
              <span className="cp-disp-name">Raze</span>
              <span className="cp-disp-desc">
                {razeBlocked
                  ? (d.raze_blocker ?? 'Cannot raze an original capital.')
                  : <RazeForecast turns={razeTurns} noGold={noGold} />}
              </span>
            </button>
          </div>
        )}
        <p className="cp-prov-note">If left undecided when you end the turn, {city.name} becomes an Occupied outpost.</p>
      </section>
    );
  }

  return (
    <section className="cp-block cp-outpost" data-testid="occupied-outpost-card" aria-label={`Occupied outpost ${city.name}`}>
      <div className="cp-prov-head">
        <span className="cp-prov-badge" data-testid="outpost-badge">Occupied Outpost</span>
        <span className={`cp-outpost-guard ${garrisoned ? 'good' : 'warn'}`} data-testid="outpost-garrison-status">
          {garrisoned ? 'Garrisoned · deposits and roads active' : 'Ungarrisoned · station your military unit here'}
        </span>
      </div>
      <p className="cp-prov-note">Zero city upkeep, zero yields, dormant buildings. Cannot train or build until Annexed.</p>
      {d.annex_remaining_production != null && d.annex_remaining_production > 0 && (
        <p className="cp-prov-note">
          <Amounts text={`If Annexed, needs ${d.annex_remaining_production} Production to match nearby Seat Pattern.`} />
        </p>
      )}
      {pending ? (
        <div className="cp-prov-queued" role="status" data-testid="disposition-queued">
          <span>Queued: <b>{CHOICE_LABEL[pending.disposition]}</b> at turn end</span>
          {!observerActive && (
            <button type="button" className="btn quiet" disabled={view.finished} onClick={undo}>
              Undo
            </button>
          )}
        </div>
      ) : razeConfirm ? (
        <RazeConfirm
          view={view}
          city={city}
          orders={orders}
          noGold={noGold}
          disabled={observerActive || view.finished}
          onCancel={keep}
          onConfirm={() => choose('Raze')}
        />
      ) : !observerActive && (
        <div className="cp-prov-actions">
          <button
            type="button"
            className="btn primary"
            data-testid="outpost-annex"
            disabled={view.finished}
            onClick={() => choose('Annex')}
          >
            Annex city
          </button>
          <button
            ref={razeButton.ref}
            type="button"
            className="btn danger"
            data-testid="outpost-raze"
            disabled={view.finished || razeBlocked}
            title={d.raze_blocker ?? undefined}
            onClick={() => {
              setRazeConfirmCity(city.id);
              feel.select();
            }}
          >
            Raze outpost
          </button>
        </div>
      )}
    </section>
  );
}

/** Provincial Seat controls, Option B2 member card with manual override, or Seat establishment button. */
export function CityProvinceSection({ view, city, orders, faction, producing, observerActive }: Props) {
  const editOrders = useGame((s) => s.editOrders);
  const select = useGame((s) => s.select);
  const d = city.detail;
  if (!view.rule_experiments?.provinces || city.owner !== view.me || !d) return null;
  if ((d.disposition ?? 'Annexed') !== 'Annexed') return null;

  const isSeat = effectiveProvinceSeat(city, orders);
  const standingSeat = Boolean(d.province_seat);

  if (isSeat) {
    const province = provinceForSeat(view, city.id);
    const currentProgramme = province?.programme ?? 'Develop';
    const programme = effectiveProvinceProgramme(city.id, view, orders);
    const members = (province?.members ?? [])
      .map((id) => view.cities.find((c) => c.id === id))
      .filter((c): c is CityView => Boolean(c));
    const patternNames = (province?.pattern ?? []).map((b) => itemName({ kind: 'Building', building: b }, faction));
    const remaining = province?.remaining_pattern_production ?? 0;
    const eta = province?.estimated_turns;

    return (
      <section className="cp-block cp-province cp-province-seat" data-testid="province-seat-card" aria-label={`Provincial Seat ${city.name}`}>
        <div className="cp-prov-head">
          <div>
            <div className="cp-prov-kicker">Provincial Seat</div>
            <h4 className="cp-prov-title">{city.name} Province</h4>
          </div>
          {!observerActive && (
            <button
              type="button"
              className="btn cp-prov-retire"
              data-testid="province-retire-seat"
              disabled={view.finished}
              onClick={() => {
                editOrders((list) => withProvinceSeat(list, city.id, false, standingSeat), 'commit');
                feel.select();
              }}
            >
              {standingSeat ? 'Retire Seat' : 'Undo Seat'}
            </button>
          )}
        </div>

        {!standingSeat && (
          <p className="cp-prov-note" role="status">Provincial Seat starts when you end the turn.</p>
        )}

        <div className="cp-prov-programmes" role="radiogroup" aria-label="Standing programme" data-testid="province-programme-picker" data-advisor="provinceProgramme">
          {PROVINCE_PROGRAMMES.map((p) => (
            <button
              key={p}
              type="button"
              role="radio"
              aria-checked={programme === p}
              className={`cp-prog-btn${programme === p ? ' on' : ''}`}
              data-testid={`province-programme-${p.toLowerCase()}`}
              disabled={observerActive || view.finished || !standingSeat}
              onClick={() => {
                editOrders((list) => withProvinceProgramme(list, city.id, p, currentProgramme), 'commit');
                feel.select();
              }}
            >
              {p}
            </button>
          ))}
        </div>
        <p className="cp-prov-note" data-testid="province-programme-summary">{programmeSummary(programme, faction)}</p>

        {province && (
          <div className="cp-prov-meta">
            <div className="cp-prov-pair">
              <span>Pattern</span>
              <span data-testid="province-pattern">
                {patternNames.length ? patternNames.join(', ') : 'No buildings yet'}
              </span>
            </div>
            <div className="cp-prov-pair">
              <span>Catch-up</span>
              <span data-testid="province-eta">
                {remaining <= 0
                  ? 'Pattern complete'
                  : <><Amounts text={`${remaining} Production`} />{eta != null ? ` · ~${eta} turn${eta === 1 ? '' : 's'}` : ''}</>}
              </span>
            </div>
          </div>
        )}

        <div className="cp-prov-members">
          <div className="cp-prov-kicker">Member cities ({members.length})</div>
          {members.length === 0 ? (
            <p className="cp-prov-note">Annexed cities within Seat range join automatically.</p>
          ) : (
            <div className="cp-prov-chips">
              {members.map((m) => {
                const manual = effectiveProvinceOverride(m, orders);
                return (
                  <button
                    key={m.id}
                    type="button"
                    className={`cp-prov-chip${manual ? ' manual' : ''}`}
                    data-testid={`province-member-${m.id}`}
                    onClick={() => select({ kind: 'city', id: m.id }, true)}
                  >
                    {m.name}{manual ? ' · Manual' : ''}
                  </button>
                );
              })}
            </div>
          )}
        </div>
      </section>
    );
  }

  const seatId = d.province_of ?? null;
  if (seatId !== null) {
    const seatCity = view.cities.find((c) => c.id === seatId);
    const province = provinceForSeat(view, seatId);
    const programme = effectiveProvinceProgramme(seatId, view, orders);
    const standingManual = Boolean(d.province_manual_override);
    const manual = effectiveProvinceOverride(city, orders);
    const willSchedule = provinceWillScheduleBuild(view, city, orders);
    const remaining = d.annex_remaining_production ?? 0;
    const seatName = seatCity?.name ?? province?.name ?? 'Provincial Seat';

    return (
      <section className={`cp-block cp-province${manual ? ' manual' : ''}`} data-testid="city-province-card" aria-label={`Province of ${seatName}`}>
        <div className="cp-prov-head">
          <div>
            <div className="cp-prov-kicker">{manual ? 'Province · manual override' : 'Managed by Province'}</div>
            <div className="cp-prov-seat-line">
              {seatCity ? (
                <button type="button" className="link cp-prov-seat-link" data-testid="province-jump-seat" onClick={() => select({ kind: 'city', id: seatCity.id }, true)}>
                  {seatName}
                </button>
              ) : (
                <b>{seatName}</b>
              )}
              <span className="cp-prov-prog-tag" data-testid="province-member-programme">{programme}</span>
            </div>
          </div>
          {!observerActive && (
            <button
              type="button"
              className="btn"
              data-testid="province-override-toggle"
              data-advisor="provinceOverride"
              disabled={view.finished}
              onClick={() => {
                editOrders((list) => {
                  const nextManual = !manual;
                  let next = withProvinceOverride(list, city.id, nextManual, standingManual);
                  // Returning a city to provincial management clears any stored or pending Economy focus
                  // so hidden city automation never lingers on the city.
                  if (!nextManual && storedCityAutomationFocus(city.id, view, next)) {
                    next = d.build_automation
                      ? setCityAutomation(next, city.id, null)
                      : next.filter((o) => !(o.type === 'SetCityAutomation' && o.city === city.id));
                  }
                  return next;
                }, 'commit');
                feel.select();
              }}
            >
              {manual ? 'Return to province' : 'Manage city manually'}
            </button>
          )}
        </div>

        <div className="cp-prov-meta">
          <div className="cp-prov-pair">
            <span>Current build</span>
            <span data-testid="province-member-build">
              {producing
                ? itemName(producing, faction)
                : manual
                  ? 'Choose below'
                  : willSchedule
                    ? `Picks at turn end (${programme})`
                    : 'Idle'}
            </span>
          </div>
          <div className="cp-prov-pair">
            <span>Seat Pattern</span>
            <span data-testid="province-member-pattern">
              {remaining <= 0
                ? 'Matches Pattern'
                : <Amounts text={`${remaining} Production left`} />}
            </span>
          </div>
        </div>
        {!manual && (
          <p className="cp-prov-note">
            {seatName} schedules local builds automatically. Choose <b>Manage city manually</b> to open the full build list.
          </p>
        )}
        {!observerActive && canEstablishProvinceSeat(view, city, orders) && (
          <div className="cp-prov-actions">
            <button
              type="button"
              className="btn"
              data-testid="province-establish-seat"
              disabled={view.finished}
              onClick={() => {
                editOrders((list) => withProvinceSeat(list, city.id, true, standingSeat), 'commit');
                feel.select();
              }}
            >
              Make Seat
            </button>
          </div>
        )}
      </section>
    );
  }

  if (canEstablishProvinceSeat(view, city, orders)) {
    return (
      <section className="cp-block cp-province cp-province-establish" data-testid="province-establish-card">
        <div className="cp-prov-head">
          <div>
            <div className="cp-prov-kicker">Province</div>
            <p className="cp-prov-note">Coordinate nearby Annexed cities from {city.name}.</p>
          </div>
          {!observerActive && (
            <button
              type="button"
              className="btn"
              data-testid="province-establish-seat"
              disabled={view.finished}
              onClick={() => {
                editOrders((list) => withProvinceSeat(list, city.id, true, standingSeat), 'commit');
                feel.select();
              }}
            >
              Make Seat
            </button>
          )}
        </div>
      </section>
    );
  }

  return null;
}
