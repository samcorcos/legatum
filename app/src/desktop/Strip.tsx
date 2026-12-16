// The strip along the top: what you have (Gold, Science, strategic resources), what you are researching, and the
// victory race as the leaders' faces (docs/design/desktop-native/02-spec.md, section 4).
import { useMemo, type ReactNode } from 'react';
import { TECH_NAME } from '../data';
import { feel } from '../feel';
import { effectiveResearchQueue } from '../orders';
import { counted } from '../plural';
import { isReadOnlyObserver, useGame } from '../store';
import type { PlayerView } from '../types';
import { buildVpModel, type VpRow } from '../vpModel';
import { Amounts } from '../ui/Amounts';
import { signed } from '../ui/bits';
import { queueSchedule, researchProgress, unpaidTreatise, withOrderedTreatise } from '../ui/eraResearch';
import { bankruptcyWarning, FORECAST_ASSUMPTIONS } from '../ui/forecastWarnings';
import { BreakdownTable, Icon, Kbd, Tip, YieldIcon } from '../ui/index';
import { PortraitRoundel } from '../ui/premium';
import { pendingSpend } from '../ui/productionPurchases';
import { SupplyChips } from '../ui/SupplyChips';

function Treasury({ view }: { view: PlayerView }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const errors = useGame((s) => s.errors[s.seat]) ?? [];
  const readOnly = useGame(isReadOnlyObserver);
  const e = view.economy;
  const gold = pendingSpend(view, orders, errors).gold;
  const queued = e.gold - gold;
  const bankruptcy = readOnly ? null : bankruptcyWarning(view);
  const warn = !!bankruptcy && !!e.bankruptcy;
  // The Inca keep no treasury.
  if (view.players.find((p) => p.id === view.me)?.faction === 'Inca') return null;
  return (
    <Tip className={`d-stat${warn ? ' warn' : ''}`} summary={`Gold ${gold}, ${signed(e.gold_per_turn.total)} a turn`}
      content={<>
        {warn && <><div><Amounts text={bankruptcy!} /></div><BreakdownTable b={e.bankruptcy!.gold} title="Next turn Gold before bankruptcy" /><div className="bd-note">{FORECAST_ASSUMPTIONS}</div></>}
        <BreakdownTable b={e.gold_per_turn} title="Gold per turn" />
        {queued > 0 && <div className="bd-note" data-testid="queued-gold-note">Treasury {e.gold} · queued this turn −{queued} · left to spend {gold}</div>}
        <div className="bd-note" data-testid="desert-note">If your treasury cannot pay your upkeep, a unit deserts.</div>
      </>}>
      {warn && <Icon name="ui-alert" size={13} label="Treasury warning" />}
      <YieldIcon k="gold" size={15} />
      <b data-celebration-counter="gold">{gold.toLocaleString('en-US')}</b>
      <span className={e.gold_per_turn.total < 0 ? 'neg' : 'pos'}>{signed(e.gold_per_turn.total)}</span>
    </Tip>
  );
}

function Science({ view }: { view: PlayerView }) {
  const e = view.economy;
  return (
    <Tip className="d-stat" summary={`Science per turn: ${e.science_per_turn.total}`}
      content={<><BreakdownTable b={e.science_per_turn} title="Science per turn" /><div className="bd-note"><Amounts text={`${view.research.progress} Science stored toward research.`} /></div></>}>
      <YieldIcon k="science" size={15} />
      <b className="pos" data-celebration-counter="science">{signed(e.science_per_turn.total)}</b>
    </Tip>
  );
}

function Research({ view }: { view: PlayerView }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const errors = useGame((s) => s.errors[s.seat]) ?? [];
  const readOnly = useGame(isReadOnlyObserver);
  const queue = effectiveResearchQueue(orders, view.research);
  const tech = queue[0];
  const forecastView = withOrderedTreatise(view, orders, errors);
  const turns = tech ? queueSchedule(forecastView.research, queue, view.economy.science_per_turn.total, view.turn, unpaidTreatise(forecastView))[0]?.turns : undefined;
  const r = view.research;
  const done = tech && tech === r.current && r.cost ? Math.min(1, Math.max(0, researchProgress(forecastView) / r.cost)) : 0;
  const name = tech ? TECH_NAME[tech] : readOnly ? 'Idle' : 'Choose a technology';
  return (
    <button type="button" className={`d-research${tech ? '' : ' needs'}`} data-advisor-target="research" aria-haspopup="dialog"
      aria-label={tech ? `Research: ${name}${turns == null ? '' : `, ${counted(turns, 'turn')}`}` : `Research: ${name}`}
      onClick={() => { useGame.getState().set({ techOpen: true }); feel.select(); }}>
      <Icon name="milestone-six-techs" size={15} />
      <span className="d-research-name">{name}</span>
      {tech && <span className="d-meter" aria-hidden="true"><i style={{ width: `${done * 100}%` }} /></span>}
      {tech && turns != null && <span className="d-turns">{counted(turns, 'turn')}</span>}
      <Kbd>T</Kbd>
    </button>
  );
}

/** The race, always in view (pillar 4): you first, then every team you have met by rank, each with its VP. */
function Faces({ view }: { view: PlayerView }) {
  const model = useMemo(() => buildVpModel(view), [view]);
  const closed = view.finished || !!view.continued_after_victory;
  const mine = model.rows.find((row) => row.isMine);
  const met = model.rows.filter((row) => !row.isMine && !row.unmet);
  const unmet = model.rows.filter((row) => row.unmet).length;
  const leader = model.rows[0];
  const open = (row: VpRow) => {
    useGame.getState().set(row.isMine ? { vpExpanded: true } : { diplomacyOpen: true, diplomacyTeam: row.team });
    feel.select();
  };
  const face = (row: VpRow) => {
    const hold = !closed ? row.hold : null;
    const words = `${row.isMine ? 'You' : row.label}: ${row.vp} of ${row.target} VP${hold ? `, ${row.isMine ? 'you win' : 'wins'} in ${counted(hold.left, 'turn')}` : ''}`;
    return (
      <Tip key={row.team} hoverOnly placement="bottom" content={`${words}. ${row.isMine ? 'Click for the Victory race.' : 'Click to talk to them.'}`}>
        <button type="button" className={`d-face${row.isMine ? ' me' : ''}${row === leader && row.vp > 0 ? ' lead' : ''}${hold ? ' hold' : ''}`}
          data-rival-team={row.isMine ? undefined : row.team} aria-label={words} aria-haspopup="dialog" onClick={() => open(row)}>
          <PortraitRoundel faction={row.members[0]!.faction} size={24} color={row.members[0]!.ink} />
          <b data-celebration-counter={row.isMine ? 'vp' : undefined}>{row.vp}</b>
          {hold && <small>{hold.left}t</small>}
        </button>
      </Tip>
    );
  };
  return (
    <div className="d-faces" role="group" aria-label="Victory race" data-advisor-target="race" data-overlay-slot="victory-race">
      {mine && face(mine)}
      {met.map(face)}
      {unmet > 0 && <button type="button" className="d-unmet" aria-haspopup="dialog" onClick={() => { useGame.getState().set({ vpExpanded: true }); feel.select(); }}>{unmet} not met</button>}
    </div>
  );
}

/** `menu` and `extras` (a faction's own readout) are still the game's own parts until they are rebuilt. */
export function Strip({ view, menu, extras }: { view: PlayerView; menu: ReactNode; extras?: ReactNode }) {
  const net = useGame((s) => (s.client?.kind === 'remote' ? s.net : null));
  return (
    <header className="d-strip d-chrome" data-overlay-slot="top-bar">
      <Treasury view={view} />
      <Science view={view} />
      <SupplyChips view={view} />
      {extras}
      <Research view={view} />
      <span className="d-grow" />
      {net && <span className={`d-net${net.conn === 'open' ? '' : ' warn'}`}>{net.conn === 'open' ? 'Online' : 'Reconnecting'}</span>}
      <Faces view={view} />
      <span className="d-menu">{menu}</span>
    </header>
  );
}
