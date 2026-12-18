// The phone's Pay plate (docs/design/phone-native/02-spec.md, sections 11 and 12): an Age card's trade spelled out
// before it is paid, as a full-screen plate. The Age's painting, the question, what you pay with your own numbers,
// what you get, the exposure in one line, then `Not now` and `Pay 320 Gold` as the one filled button. Opened through
// the shared `useAgePay` store by the New Age plate, the Race page's `Pay` and the Score ledger; the logic is the
// desktop plate's own (`ui/ageCard/payDialog.ts`). Paying queues the order; it happens when the turn ends.
import { useEffect, useMemo, useState } from 'react';
import { ageCards, priceWords, riskLine, type AgeCard, type AgeCardVeteran } from '../../ageCards';
import { feel } from '../../feel';
import { counted } from '../../plural';
import { isReadOnlyObserver, useGame } from '../../store';
import type { PlayerView, UnitId } from '../../types';
import { confirmAgePay, firstVeterans, payBlocker, payRows, payWhen, toggleVeteran, useAgePay, vpAfter } from '../../ui/ageCard/payDialog';
import { Icon } from '../../ui/index';
import { eraPic, Plate, PlateButton, PlateLink } from './Plate';
import { SwitchRow } from '../kit/Page';
import './moments.css';

/** The plate for the seat in play, while the card it names can be paid now. */
export function PayLayer({ view, reduced }: { view: PlayerView; reduced: boolean }) {
  const era = useAgePay((s) => s.era);
  const close = useAgePay((s) => s.close);
  const orders = useGame((s) => s.orders[s.seat]);
  const errors = useGame((s) => s.errors[s.seat]);
  const readOnly = useGame(isReadOnlyObserver);
  const card = useMemo(() => (era !== null ? ageCards(view, orders ?? [], errors ?? []).find((c) => c.era === era) ?? null : null), [view, era, orders, errors]);
  // Only a card that can be paid now: once it is ordered, scored or out of reach, the plate closes.
  const up = !view.finished && !readOnly && !!card && card.paid && card.status === 'ready';
  useEffect(() => { if (era !== null && !up) close(); }, [era, up, close]);
  if (!up || !card) return null;
  return <PayPlate key={card.era} view={view} card={card} reduced={reduced} onClose={close} />;
}

/** "1 tile SE of St. Gallen · 63 health": where a veteran stands, and its health when it is hurt. */
export function veteranSub(v: AgeCardVeteran): string {
  return [v.where, v.hp < 100 ? `${v.hp}\u00a0health` : null].filter(Boolean).join(' · ') || 'Full health';
}

function PayPlate({ view, card, reduced, onClose }: { view: PlayerView; card: AgeCard; reduced: boolean; onClose(): void }) {
  const [picked, setPicked] = useState<UnitId[]>(() => firstVeterans(card));
  const price = card.price;
  const triumph = price?.price === 'Veterans';
  const rows = payRows(view, card);
  const vp = vpAfter(view, card);
  const why = payBlocker(card, picked);
  const cost = price ? priceWords(price) : card.rule;
  const later = () => { feel.select(); onClose(); };
  // Escape is Not now, as on every plate; the map and End turn under it never see it.
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || e.defaultPrevented || document.querySelector('dialog[open]')) return;
      e.preventDefault(); e.stopImmediatePropagation(); onClose();
    };
    window.addEventListener('keydown', key, true);
    return () => window.removeEventListener('keydown', key, true);
  }, [onClose]);
  return <Plate testId="pay-plate" label={`Pay the ${card.name}?`} reduced={reduced} className="pay" art={eraPic(card.era - 1)}
    kicker={`${card.age} card · kept for good`} title={`Pay the ${card.name}?`}
    actions={<>
      <PlateLink testId="pay-not-now" onClick={later}>Not now</PlateLink>
      <PlateButton testId="pay-confirm" disabled={!!why} onClick={() => { feel.commit(); confirmAgePay(card, picked); }}>Pay {cost}</PlateButton>
    </>}>
    <div className="m-pay" data-testid="pay-trade">
      <section className="m-pay-side" aria-label="You pay">
        <p className="m-pay-head"><span>You pay</span><b>{cost.replace(/^./, (c) => c.toUpperCase())}</b></p>
        {rows.length > 0 && <dl className="m-pay-rows">{rows.map((r) => <div key={r.label}><dt>{r.label}</dt><dd className={r.tone === 'neg' ? 'm-neg' : r.tone === 'pos' ? 'm-pos' : undefined}>{r.value}</dd></div>)}</dl>}
      </section>
      <section className="m-pay-side get" aria-label="You get">
        <p className="m-pay-head"><span>You get</span><b className="m-pos"><Icon name="vp" size={16} /> +{card.vp} VP</b></p>
        <dl className="m-pay-rows">
          <div><dt>Your VP</dt><dd className="m-pos">{vp.now} → {vp.after} of {vp.target}</dd></div>
          <div><dt>When</dt><dd>{card.price?.price === 'Science' ? payWhen(card) : 'At turn end'}</dd></div>
        </dl>
      </section>
    </div>
    {triumph && <fieldset className="m-pay-pick" data-testid="pay-veterans">
      <legend>Retire {counted(card.need, 'unit')} · {picked.length} of {card.need} chosen</legend>
      {/* The kit's switch rows (Settings' own), never a native box. */}
      {/* Rows that share a name differ in their second line: where it stands, and its health when hurt (#2131). */}
      {card.veterans.map((v) => <SwitchRow key={v.id} label={`${v.name} · ${counted(v.level, 'promotion')}`} sub={veteranSub(v)}
        on={picked.includes(v.id)} disabled={card.need > 1 && !picked.includes(v.id) && picked.length >= card.need}
        testid={`pay-veteran-${v.id}`} onChange={() => setPicked((p) => toggleVeteran(card, p, v.id))} />)}
    </fieldset>}
    <p className="m-plate-lines one" data-testid="pay-risk">{card.price?.price === 'Gold' ? 'Rivals will see this.' : riskLine(card)}{card.nextPrice && <> Next Age it costs {priceWords(card.nextPrice)}.</>}</p>
    {why && <p className="m-plate-lines one warn" role="alert" data-testid="pay-why">{why}.</p>}
  </Plate>;
}
