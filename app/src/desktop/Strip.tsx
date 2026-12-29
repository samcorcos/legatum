// The strip along the top: what you have (Gold, Science, strategic resources), what you are researching, and the
// victory race as the leaders' faces (docs/design/desktop-native/02-spec.md, section 4).
import { useLayoutEffect, useMemo, useRef, type ReactNode } from 'react';
import { techName, decadenceRules } from '../data';
import { isIndustryMode } from '../industry';
import { feel } from '../feel';
import { connectionTip, connectionWord } from '../connectionWords';
import { effectiveResearchQueue, researchGoal } from '../orders';
import { rowIsPlural } from '../raceView';
import { counted } from '../plural';
import { firstScienceForecast } from '../research';
import { isReadOnlyObserver, useGame } from '../store';
import type { PlayerView } from '../types';
import { buildVpModel, type VpRow } from '../vpModel';
import { Amounts } from '../ui/Amounts';
import { AskNudge } from '../ui/ask/AskLink';
import { thousands } from '../score';
import { signed } from '../ui/bits';
import { DecadenceNote } from '../ui/DecadenceNote';
import { allResearched, queueSchedule, researchProgress, treatiseNotice, treatisePause, unpaidTreatise, withOrderedTreatise } from '../ui/eraResearch';
import { bankruptcyWarning, FORECAST_ASSUMPTIONS } from '../ui/forecastWarnings';
import { BreakdownTable, Icon, Kbd, Tip, YieldIcon } from '../ui/index';
import { PortraitRoundel } from '../ui/premium';
import { pendingSpend } from '../ui/productionPurchases';
import { Fill, Roll } from '../ui/settle';
import { SupplyChips } from '../ui/SupplyChips';

/** The decadence cut, where it applies, as the Gold and Science breakdowns explain it. */
function Decadence({ view }: { view: PlayerView }) {
  const me = view.players.find((p) => p.id === view.me);
  const percent = decadenceRules(view.rule_experiments).decadenceSlope > 0 ? me?.decadence_percent ?? 0 : 0;
  return percent > 0 && me ? <DecadenceNote percent={percent} lead={me.lead_percent ?? 0} /> : null;
}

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
    <Tip className={`d-stat${warn ? ' warn' : ''}`} summary={`Gold ${thousands(gold)}, ${signed(e.gold_per_turn.total)} a turn`}
      content={<>
        {warn && <><div><Amounts text={bankruptcy!} /></div><BreakdownTable b={e.bankruptcy!.gold} title="Next turn Gold before bankruptcy" /><div className="bd-note">{FORECAST_ASSUMPTIONS}</div></>}
        <BreakdownTable b={e.gold_per_turn} title="Gold per turn" />
        {queued > 0 && <div className="bd-note" data-testid="queued-gold-note">Treasury {thousands(e.gold)} · queued this turn −{thousands(queued)} · left to spend {thousands(gold)}</div>}
        <Decadence view={view} />
        <div className="bd-note" data-testid="desert-note">If your treasury cannot pay your upkeep, a unit deserts.</div>
        <AskNudge id="gold" when={e.gold_per_turn.total < 0} />
      </>}>
      {warn && <Icon name="ui-alert" size={13} label="Treasury warning" />}
      <YieldIcon k="gold" size={15} />
      <b data-celebration-counter="gold"><Roll value={gold} format={thousands} /></b>
      <span className={e.gold_per_turn.total < 0 ? 'neg' : 'pos'}><Roll value={e.gold_per_turn.total} format={signed} /></span>
    </Tip>
  );
}

function Science({ view }: { view: PlayerView }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const errors = useGame((s) => s.errors[s.seat]) ?? [];
  const e = view.economy;
  // A Treatise ordered this turn takes stored Science before research does.
  const notice = treatiseNotice(withOrderedTreatise(view, orders, errors));
  const none = firstScienceForecast(view);
  return (
    <Tip className="d-stat" summary={none ?? `Science per turn: ${e.science_per_turn.total}`}
      content={<>
        <BreakdownTable b={e.science_per_turn} title="Science per turn" />
        <Decadence view={view} />
        <div className="bd-note"><Amounts text={`${view.research.progress} Science ${notice ? 'stored; it goes to your Treatise first.' : 'stored toward research.'}`} /></div>
        {notice && <div className="bd-note">{notice}</div>}
        {none && <div className="bd-note"><Amounts text={none} /></div>}
      </>}>
      <YieldIcon k="science" size={15} />
      <b className="pos" data-celebration-counter="science"><Roll value={e.science_per_turn.total} format={signed} /></b>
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
  // While a Treatise takes all Science, the item says so in place of the meter.
  const pause = treatisePause(forecastView);
  const r = view.research;
  const done = tech && tech === r.current && r.cost ? Math.min(1, Math.max(0, researchProgress(forecastView) / r.cost)) : 0;
  // With nothing queued, a goal fills the queue when the turn ends: nothing to choose.
  const goal = researchGoal(orders, r);
  const complete = allResearched(r);
  const industry = isIndustryMode(view);
  const name = tech ? techName(tech, industry) : goal ? `Heading for ${techName(goal, industry)}` : complete ? 'Every technology is known' : readOnly ? 'Idle' : 'Choose a technology';
  return (
    <button type="button" className={`d-research${tech || goal || complete ? '' : ' needs'}`} data-advisor-target="research" aria-haspopup="dialog" title={treatiseNotice(forecastView) ?? undefined}
      aria-label={tech ? `Research: ${name}${turns == null ? '' : `, ${counted(turns, 'turn')}`}` : `Research: ${name}`}
      onClick={() => { useGame.getState().set({ techOpen: true }); feel.select(); }}>
      <Icon name="milestone-six-techs" size={15} />
      <span className="d-research-name">{name}</span>
      {tech && pause && <span className="d-turns" data-testid="research-chip-pause">Treatise first</span>}
      {tech && !pause && <span className="d-meter" aria-hidden="true"><Fill as="i" subject={tech} share={done} /></span>}
      {tech && !pause && turns != null && <span className="d-turns">{counted(turns, 'turn')}</span>}
      <Kbd>T</Kbd>
    </button>
  );
}

/** The race, always in view (pillar 4): you first, then every team you have met by rank, each with its VP. Clicking
 * opens the Victory race in the rail. */
function Faces({ view, onOpenRace }: { view: PlayerView; onOpenRace: () => void }) {
  const model = useMemo(() => buildVpModel(view), [view]);
  const closed = view.finished || !!view.continued_after_victory;
  const mine = model.rows.find((row) => row.isMine);
  const met = model.rows.filter((row) => !row.isMine && !row.unmet);
  const unmet = model.rows.filter((row) => row.unmet).length;
  const leader = model.rows[0];
  const open = () => { onOpenRace(); feel.select(); };
  const face = (row: VpRow) => {
    const hold = !closed ? row.hold : null;
    const words = `${row.isMine ? 'You' : row.label}: ${row.vp} of ${row.target} VP${hold ? `, ${row.isMine ? 'you win' : rowIsPlural(row) ? 'win' : 'wins'} in ${counted(hold.left, 'turn')}` : ''}`;
    return (
      <Tip key={row.team} hoverOnly placement="bottom" content={`${words}. Click for the Victory race.`}>
        <button type="button" className={`d-face${row.isMine ? ' me' : ''}${row === leader && row.vp > 0 ? ' lead' : ''}${hold ? ' hold' : ''}`} aria-label={words} onClick={open}>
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
      {unmet > 0 && <button type="button" className="d-unmet" onClick={open} title={`${counted(unmet, 'empire')} you have not met. Click for the Victory race.`} aria-label={`${counted(unmet, 'empire')} you have not met`}>{unmet} not met</button>}
    </div>
  );
}

/**
 * What the strip gives up, in order, when the window is too narrow for all of it (02-spec.md, section 4). Measured,
 * not media queries, because what the strip holds varies: 0 to 6 supplies, 1 to 8 faces, a faction's readout.
 */
const COMPACTION = ['names', 'faces', 'cities', 'spare', 'chip', 'meter', 'readout'] as const;

function useStripFit() {
  const strip = useRef<HTMLElement>(null);
  // After every render: the content decides how much room is needed.
  useLayoutEffect(() => {
    const el = strip.current, left = el?.querySelector<HTMLElement>('.d-strip-left');
    if (!el || !left) return;
    const fits = () => left.scrollWidth <= left.clientWidth + 1 && [...left.querySelectorAll<HTMLElement>('.d-research-name')].every((n) => n.scrollWidth <= n.clientWidth);
    const fit = () => {
      let steps = 0;
      el.dataset.compact = '';
      while (!fits() && steps < COMPACTION.length) el.dataset.compact = COMPACTION.slice(0, ++steps).join(' ');
    };
    fit();
    if (typeof ResizeObserver === 'undefined') return;
    const observer = new ResizeObserver(fit);
    observer.observe(el);
    let live = true;
    document.fonts?.ready.then(() => { if (live) fit(); });
    return () => { live = false; observer.disconnect(); };
  });
  return strip;
}

/** Online: whether the host is reachable, and for the host the game's name in the public list. */
function Online() {
  const net = useGame((s) => (s.client?.kind === 'remote' ? s.net : null));
  if (!net) return null;
  return <Tip hoverOnly content={connectionTip(net)} className={`d-net${net.conn === 'open' ? '' : ' warn'}`}>{connectionWord(net)}</Tip>;
}

function Supplies({ view }: { view: PlayerView }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const errors = useGame((s) => s.errors[s.seat]) ?? [];
  return <SupplyChips view={view} orders={orders} errors={errors} />;
}

/** `menu` (with today's Cities button) and `extras` (a faction's own readout) are still the game's own parts until they
 * are rebuilt. The right end (the race and the menu) never gives way: the left end compacts and then clips. */
export function Strip({ view, menu, extras, onOpenRace }: { view: PlayerView; menu: ReactNode; extras?: ReactNode; onOpenRace: () => void }) {
  const strip = useStripFit();
  return (
    <header ref={strip} className="d-strip d-chrome" data-overlay-slot="top-bar">
      <div className="d-strip-left">
        <Treasury view={view} />
        <Science view={view} />
        <Supplies view={view} />
        {extras}
        <Research view={view} />
      </div>
      <Online />
      <Faces view={view} onOpenRace={onOpenRace} />
      <span className="d-menu">{menu}</span>
    </header>
  );
}
