// Declaring War as a full-screen moment on the phone (docs/design/phone-native/02-spec.md, section 11; prototype screen
// `war`): the rival's painting fading into paper, where you stand now, `Declare War on Germany?`, what happens as icon
// rows (when it starts, who else joins, the Gold it costs, a betrayal), each side's army points, then `Keep the Peace`
// first with focus and `Declare War` as the one filled button, in red. The words are `warPlate.ts`, shared with the
// desktop plate. Opened by an empire page's Declare War, the race's coalition button and an attack on a city at Peace.
import { useEffect, useRef } from 'react';
import { largePortraitUrl } from '../../../brand/ornaments';
import { relationWith } from '../../../diplomacy';
import { empireMembers, empireTitle } from '../../../empires';
import { feel } from '../../../feel';
import type { Order, PlayerView, TeamId } from '../../../types';
import { armyRows, warFacts, warPlateTerms } from '../../../warPlate';
import { Icon } from '../../../ui/index';
import { Portrait } from './parts';

export function WarPeacePlate({ view, team, attackText, confirmLabel = 'Declare War', allies = [], orders, onConfirm, onClose }: {
  view: PlayerView; team: TeamId; attackText?: string; confirmLabel?: string; allies?: TeamId[]; orders: readonly Order[];
  onConfirm: () => void; onClose: () => void;
}) {
  const keep = useRef<HTMLButtonElement>(null);
  useEffect(() => { keep.current?.focus({ preventScroll: true }); feel.sheet(); }, [team]);
  const t = warPlateTerms(view, team, { attackText, allies, orders });
  const rows = armyRows(view, team, t.armyTeams);
  const lead = empireMembers(view, team)[0];
  const art = lead ? largePortraitUrl(lead.faction) : null;
  const name = empireTitle(view, team);
  const relation = relationWith(view, team);
  const since = relation ? `You are ${relation.state === 'Alliance' ? 'allied' : `at ${relation.state}`} since turn ${relation.effective_turn}` : null;
  const facts = warFacts(view, team);
  const ok = !!t.action && !t.action.blocked_reason;
  return <section className="m-rpage m-war" role="dialog" aria-label={`Declare War on ${name}?`} data-testid="war-plate" data-game-overlay="">
    <div className="m-rp-body m-ep-body">
      <header className="m-ep-hero m-war-hero">
        {art ? <img className="m-ep-art" src={art} alt="" draggable={false} /> : <span className="m-ep-art blank"><Portrait faction={lead?.faction} size={96} /></span>}
        <div className="m-ep-title">
          {since && <p className="m-war-kicker">{since}</p>}
          <h1>Declare War on {name}?</h1>
        </div>
      </header>
      {facts.length > 0 && <p className="m-rp-why">{facts.join(' · ')}</p>}
      <ul className="m-war-rows" aria-label="What happens">
        {t.lines.map((line, i) => <li key={line}><span className="m-row-art m-emblem bad"><Icon name={i === 0 ? 'unit-spearman' : /Gold/.test(line) ? 'yield-gold' : 'ui-alert'} size={18} /></span><span>{line}</span></li>)}
        {t.launch && <li data-testid="war-coalition-launch"><span className="m-row-art m-emblem bad"><Icon name="ui-alert" size={18} /></span><span>{t.launch}</span></li>}
        {t.offers.map((o) => <li key={o.text} data-testid="war-alliance-offer"><span className="m-row-art m-emblem"><Icon name="ui-check" size={18} /></span><span>{o.text}{o.cost ? <>: <b className="m-neg">{o.cost}</b>.</> : '.'}</span></li>)}
        {t.pledge && <li data-testid="war-coalition-pledge"><span className="m-row-art m-emblem"><Icon name="ui-check" size={18} /></span><span>{t.pledge}</span></li>}
      </ul>
      {rows && <dl className="m-war-army" aria-label="Army points">
        <dt><Icon name="title-strongest-army" size={16} /> Army points</dt>
        {rows.map((r) => <dd key={r.name} className={r.you ? 'you' : undefined}><span>{r.name}</span><b>{r.points.toLocaleString('en-US')}</b></dd>)}
      </dl>}
      {t.action?.blocked_reason && <p className="m-rp-why" data-testid="war-blocked">{t.action.blocked_reason}</p>}
      {!t.action && <p className="m-rp-why" data-testid="war-blocked">War is unavailable now.</p>}
    </div>
    <footer className="m-rp-dock">
      <div className="m-rp-dock-row">
        <button ref={keep} type="button" className="m-btn grow" data-testid="war-keep" onClick={() => { onClose(); feel.select(); }}>Keep the Peace</button>
        {ok && <button type="button" className="m-btn pri grow m-war-go" data-testid="war-declare" onClick={() => { onConfirm(); feel.commit(); }}>{confirmLabel}</button>}
      </div>
    </footer>
  </section>;
}
