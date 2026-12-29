// Limited wars (Beta): the desktop peace table. At War the only deal is a Peace, and what it settles is cities: who keeps
// the occupied ones, and any other city you dare ask for. With an offer of theirs open it is your counter-offer.
import { useRef } from 'react';
import { answerWindow } from '../limitedWars';
import { useSettlementDraft } from '../settlementDraft';
import { empireTitle } from '../empires';
import { upperFirst } from '../plural';
import { withThe } from '../resources';
import type { PeaceProposal, PlayerView, WarFront } from '../types';
import { IMPOSE_WHEN, settlementVerdict, SettlementTerms } from '../ui/SettlementTerms';
import { keepNameTogether } from '../ui/nameWrap';
import { Verdict } from './DealTable';
import { armyLine, People, Plate, Top } from './PeaceTalks';

export function SettlementTable({ view, front, offer, close, back }: { view: PlayerView; front: WarFront; offer?: PeaceProposal; close(): void; /** Opened from the deal table to ask for a city. */ back?(): void }) {
  const team = front.enemy;
  const d = useSettlementDraft(view, front, offer);
  const cancel = useRef<HTMLButtonElement>(null);
  const name = empireTitle(view, team), them = withThe(name);
  const armies = armyLine(view, team);
  const verdict = settlementVerdict(d, upperFirst(them));
  const send = () => { if (d.propose()) close(); };
  return <Plate view={view} team={team} mode="deal" onClose={close}>
    <Top view={view} team={team} kicker="Peace talks" extraFacts={armies ? [armies] : []} />
    <main className="pt-terms-main dt-main">
      <People view={view} team={view.team} own />
      <section className="pt-deal-card dt-card" aria-label={`Peace with ${them}`} data-testid="settlement-table">
        <div className="dt-scroll">
          <div className="pt-deal-head dt-head"><h1>{d.impose ? 'Impose Peace on' : offer ? 'Your counter-offer to' : 'Peace with'} {keepNameTogether(them)}</h1></div>
          <SettlementTerms view={view} draft={d} name={upperFirst(them)} asking={!!back} />
        </div>
        <footer className="pt-deal-foot dt-foot">
          <Verdict verdict={verdict} retry={() => {}} />
          {d.blocked && <p className="pt-blocked">{d.blocked}</p>}
          {offer && !d.impose && <p className="dt-note">{d.unchanged ? 'Change a city to make a counter-offer.' : 'Sending a counter-offer ends their offer.'}</p>}
          <div className="pt-actions">
            <button ref={cancel} className="btn quiet" onClick={back ?? close}>{back ? 'Back' : 'Cancel'}</button>
            <button className={`btn ${d.answer === 'no' && !d.impose ? 'quiet' : 'primary'}`} data-testid="settlement-propose" disabled={!!d.blocked || d.unchanged} onClick={send}>{d.impose ? 'Impose Peace' : offer ? 'Send counter-offer' : 'Offer Peace'}</button>
          </div>
          {d.impose && !d.blocked && <p className="pt-deal-window">{IMPOSE_WHEN}</p>}
          {d.action && !d.blocked && !d.impose && <p className="pt-deal-window">Sent when you end the turn. {answerWindow(front, them)}</p>}
        </footer>
      </section>
      <People view={view} team={team} />
    </main>
  </Plate>;
}
