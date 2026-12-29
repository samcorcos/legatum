// Limited wars (Beta): the peace table as a phone page, on the deal page's frame.
import { useEffect } from 'react';
import { dealName, dealSubject } from '../../../dealDraft';
import { feel } from '../../../feel';
import { useSettlementDraft } from '../../../settlementDraft';
import type { PeaceProposal, PlayerView, WarFront } from '../../../types';
import { IMPOSE_WHEN, settlementVerdict, SettlementTerms } from '../../shared';
import { PageNav } from './parts';

export function SettlementPage({ view, front, offer, onClose, onBack }: { view: PlayerView; front: WarFront; offer?: PeaceProposal; onClose(sent: boolean): void; /** Opened from the deal page to ask for a city. */ onBack?(): void }) {
  const d = useSettlementDraft(view, front, offer);
  const name = dealName(view, front.enemy), they = dealSubject(view, front.enemy);
  const title = d.impose ? `Impose Peace on ${name}` : offer ? 'Your counter-offer' : `Peace with ${name}`;
  useEffect(() => { feel.sheet(); }, []);
  const verdict = settlementVerdict(d, they);
  const send = () => { if (d.propose()) { feel.queue(); onClose(true); } };
  return <section tabIndex={-1} className="m-rpage m-deal" role="dialog" aria-label={title} data-testid="settlement-page" data-game-overlay="">
    <PageNav title={title} onBack={onBack ?? (() => onClose(false))} backLabel={onBack ? 'Back to the deal' : offer ? 'Back to their offer' : 'Close the deal'} />
    <div className="m-vr-body"><SettlementTerms view={view} draft={{ ...d, toggle: (c) => { d.toggle(c); feel.select(); }, keepAll: (keep) => { d.keepAll(keep); feel.select(); } }} name={they} asking={!!onBack} /></div>
    <footer className="m-vr-dock m-dl-dock">
      {verdict && <p className={`m-dl-verdict ${verdict.tone}`} role="status" data-testid="deal-verdict">{verdict.text}</p>}
      {d.blocked && <p className="m-dl-line error" role="alert">{d.blocked}</p>}
      {d.impose && !d.blocked && <p className="m-dl-when">{IMPOSE_WHEN}</p>}
      {offer && !d.impose && <p className="m-dl-when">{d.unchanged ? 'Change a city to make a counter-offer.' : 'Sending a counter-offer ends their offer.'}</p>}
      <div className="m-vr-dock-row">
        <button type="button" className={`m-btn grow${(d.answer === 'no' && !d.impose) || d.blocked || d.unchanged ? '' : ' pri'}`} data-testid="settlement-propose" disabled={!!d.blocked || d.unchanged} onClick={send}>{d.impose ? 'Impose Peace' : offer ? 'Send counter-offer' : 'Offer Peace'}</button>
      </div>
    </footer>
  </section>;
}
