// The Pay plate: the trade of an Age card spelled out before it is paid. Left is what leaves your empire, right is what
// you get; one line names the exposure, one says what waiting costs. Confirming queues the payment as this turn's order
// (core `Action::PayAgeCard`), the way the faction goals' one-time actions are queued; it happens when the turn ends.
import { useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { useGame } from '../../store';
import { closeTips } from '../Tip';
import { Kbd } from '../bits';
import { useCoarsePointer } from '../useCoarsePointer';
import { counted } from '../../plural';
import { ageCards, priceWords, riskLine, type AgeCard } from '../../ageCards';
import type { PlayerView, UnitId } from '../../types';
import { VpHex } from './AgeCardFace';
import { confirmAgePay, firstVeterans, payBlocker, payRows, payWhen, payWorth, toggleVeteran, useAgePay, vpAfter } from './payDialog';
import './ageCard.css';

/** Moved to `payDialog.ts` (shared with the phone's Pay plate, `mobile/moments/PayPlate.tsx`). */
export { payRows, vpAfter };

export interface PayPlateProps {
  view: PlayerView;
  card: AgeCard;
  titleId?: string;
  descriptionId?: string;
  /** Queue the payment; `units` are the veterans a Triumph retires. */
  onConfirm: (units: UnitId[]) => void;
  onClose: () => void;
  /** Focus lands on the primary button, so Return pays as on the other confirms. */
  primaryRef?: React.Ref<HTMLButtonElement>;
}

/** The plate's content, without the dialog shell. */
export function PayPlate({ view, card, titleId, descriptionId, onConfirm, onClose, primaryRef }: PayPlateProps) {
  const touch = useCoarsePointer();
  const price = card.price;
  const triumph = price?.price === 'Veterans';
  // A Triumph names the units: exactly the price's count, the most promoted first until you choose otherwise.
  const [picked, setPicked] = useState<UnitId[]>(() => firstVeterans(card));
  const toggle = (id: UnitId) => setPicked((p) => toggleVeteran(card, p, id));
  const rows = payRows(view, card);
  const vp = vpAfter(view, card);
  const why = payBlocker(card, picked);
  const worth = payWorth(card);
  return <>
    <h2 id={titleId} className="agp-title">Pay the {card.name}?</h2>
    <p id={descriptionId} className="agp-sub">{card.age} card. You choose when. The VP is kept for good.</p>
    <div className="agp-cols">
      <div className="agp-col" data-testid="age-pay-cost">
        <span className="agp-label">You pay</span>
        <b className="agp-big">{price ? priceWords(price).replace(/^./, (c) => c.toUpperCase()) : card.rule}</b>
        {rows.length > 0 && <dl>{rows.map((r) => <div key={r.label}><dt>{r.label}</dt><dd className={r.tone}>{r.value}</dd></div>)}</dl>}
        {triumph && <fieldset className="agp-pick" data-testid="age-pay-veterans">
          <legend>Choose {counted(card.need, 'unit')} to retire ({picked.length} of {card.need} chosen)</legend>
          {card.veterans.map((v) => <label key={v.id}>
            <input type={card.need === 1 ? 'radio' : 'checkbox'} name="age-pay-veteran" checked={picked.includes(v.id)} disabled={card.need > 1 && !picked.includes(v.id) && picked.length >= card.need} onChange={() => toggle(v.id)} />
            <span>{v.name}{v.place ? ` in ${v.place}` : ''}</span><small>{counted(v.level, 'promotion')}</small>
          </label>)}
        </fieldset>}
      </div>
      <div className="agp-col agp-get" data-testid="age-pay-gain">
        <span className="agp-label">You get</span>
        <b className="agp-big"><VpHex vp={card.vp} size={26} /> VP</b>
        <dl>
          <div><dt>Your VP</dt><dd className="pos">{vp.now} → {vp.after} of {vp.target}</dd></div>
          <div><dt>Can it be lost?</dt><dd>No</dd></div>
          <div><dt>When</dt><dd>{payWhen(card)}</dd></div>
        </dl>
      </div>
    </div>
    <p className="agp-risk" data-testid="age-pay-risk"><b>{riskLine(card)}</b>{card.nextPrice && <> Wait for the next Age and it costs {priceWords(card.nextPrice)}.</>}</p>
    {why && <p className="goal-why" role="alert">{why}.</p>}
    <div className="end-turn-actions agp-acts">
      <button type="button" className="btn" onClick={onClose}>Not now{!touch && <> <Kbd>Esc</Kbd></>}</button>
      <button ref={primaryRef} type="button" className="btn primary agp-confirm" data-testid="age-pay-confirm" disabled={!!why} onClick={() => onConfirm(triumph ? picked : [])}>
        <span>Pay {worth}{!touch && <> <Kbd>Return</Kbd></>}</span>
      </button>
    </div>
  </>;
}

/** The plate as a modal over the map, for the seat in play. */
export function AgePayDialog() {
  const era = useAgePay((s) => s.era);
  const close = useAgePay((s) => s.close);
  const view = useGame((s) => (s.views ? s.views[s.seat] : null));
  const orders = useGame((s) => s.orders[s.seat]);
  const errors = useGame((s) => s.errors[s.seat]);
  const dialog = useRef<HTMLDialogElement>(null);
  const primary = useRef<HTMLButtonElement>(null);
  const title = useId(), description = useId();
  const card = useMemo(() => (view && era !== null ? ageCards(view, orders ?? [], errors ?? []).find((c) => c.era === era) ?? null : null), [view, era, orders, errors]);
  // The plate is for a card that can be paid now: once it is ordered, scored or out of reach, it closes.
  const up = !!view && !view.finished && !!card && card.paid && card.status === 'ready';
  useEffect(() => { if (era !== null && !up) close(); }, [era, up, close]);
  useLayoutEffect(() => {
    const el = dialog.current;
    if (!up || !el) return;
    const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    closeTips();
    el.showModal();
    primary.current?.focus({ preventScroll: true });
    return () => { el.close(); if (opener?.isConnected) opener.focus({ preventScroll: true }); };
  }, [up, era]);
  if (!up || !view || !card) return null;
  const confirm = (units: UnitId[]) => confirmAgePay(card, units);
  return <dialog ref={dialog} className="modal age-pay" aria-labelledby={title} aria-describedby={description} data-testid="age-pay" data-era={card.era}
    onCancel={(e) => { e.preventDefault(); close(); }}>
    <button type="button" className="btn quiet agp-close" onClick={close} aria-label="Close" title="Close (Esc)">×</button>
    <PayPlate key={card.era} view={view} card={card} titleId={title} descriptionId={description} onConfirm={confirm} onClose={close} primaryRef={primary} />
  </dialog>;
}
