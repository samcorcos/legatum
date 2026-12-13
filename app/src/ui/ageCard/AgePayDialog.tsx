// The Pay plate: the trade of an Age card spelled out before it is paid. Left is what leaves your empire, right is what
// you get; one line names the exposure, one says what waiting costs. Confirming queues the payment as this turn's order
// (core `Action::PayAgeCard`), the way the faction goals' one-time actions are queued; it happens when the turn ends.
import { useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { useGame } from '../../store';
import { answerDecision } from '../../notice';
import { closeTips } from '../Tip';
import { Kbd } from '../bits';
import { useCoarsePointer } from '../useCoarsePointer';
import { counted } from '../../plural';
import { UNSUPPLIED_PERCENT, ageCards, payAgeCard, paymentWords, priceWords, riskLine, tributeFoodPerTurn, vpWords, type AgeCard } from '../../ageCards';
import type { PlayerView, UnitId } from '../../types';
import { VpHex } from './AgeCardFace';
import { useAgePay } from './payDialog';
import './ageCard.css';

type Row = { label: string; value: string; tone?: 'neg' | 'pos' };

/** What leaves your empire, line by line, with your own numbers. */
export function payRows(view: PlayerView, card: AgeCard): Row[] {
  const price = card.price;
  if (!price) return [];
  switch (price.price) {
    case 'Gold': {
      const income = view.economy.gold_per_turn.total;
      return [
        { label: 'Gold now', value: `${card.current}` },
        { label: 'Gold after', value: `${card.current - price.amount}`, tone: 'neg' },
        { label: 'Your income', value: `${income >= 0 ? '+' : '−'}${Math.abs(income)} a turn` },
        ...(income > 0 ? [{ label: 'Turns to earn it back', value: `${Math.ceil(price.amount / income)}` }] : []),
      ];
    }
    case 'Food': {
      const perTurn = tributeFoodPerTurn(view);
      return [
        { label: 'Your surplus Food', value: `+${perTurn} a turn` },
        ...(perTurn > 0 ? [{ label: 'Cities stop growing', value: `about ${counted(Math.ceil(price.amount / perTurn), 'turn')}`, tone: 'neg' as const }] : []),
      ];
    }
    case 'Science': {
      const perTurn = view.economy.science_per_turn.total;
      const now = Math.min(card.current, price.amount);
      const left = price.amount - now;
      return [
        { label: 'Science stored, paid at once', value: `${now}` },
        { label: 'Still to pay', value: `${left}`, tone: left > 0 ? 'neg' : undefined },
        { label: 'Your Science', value: `+${perTurn} a turn` },
        ...(left > 0 && perTurn > 0 ? [{ label: 'Research waits', value: `about ${counted(Math.ceil(left / perTurn), 'turn')}`, tone: 'neg' as const }] : []),
      ];
    }
    case 'Veterans': return [];
    case 'Supply': return [
      { label: price.resources.length === 1 ? 'Resource given up' : 'Resources given up', value: price.resources.join(', ') },
      { label: price.resources.length === 1 ? 'Your units that use it' : 'Your units that use them', value: `${card.unitsHit}` },
      { label: 'Their strength', value: `−${UNSUPPLIED_PERCENT}%`, tone: 'neg' },
      // Core lifts the Levy as turn `paid + turns` ends, so supply is back the turn after (`levy_text`'s "until turn N").
      { label: 'Supply returns', value: `turn ${view.turn + price.turns + 1}` },
    ];
    case 'People': return card.cities.map((c) => ({ label: c.name, value: `${c.population} → ${c.population - c.lost} people`, tone: 'neg' as const }));
    case 'Captures': return [];
  }
}

/** Your team's VP now and after the card, against the target. */
export function vpAfter(view: PlayerView, card: AgeCard): { now: number; after: number; target: number } {
  const mine = view.standings.find((s) => s.team === view.team);
  const now = mine?.vp ?? 0;
  return { now, after: now + card.vp, target: mine?.target ?? 0 };
}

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
  const [picked, setPicked] = useState<UnitId[]>(() => card.veterans.slice(0, card.need).map((v) => v.id));
  const toggle = (id: UnitId) => setPicked((p) => (p.includes(id) ? p.filter((x) => x !== id) : p.length < card.need ? [...p, id] : card.need === 1 ? [id] : p));
  const rows = payRows(view, card);
  const vp = vpAfter(view, card);
  const pickShort = triumph && picked.length !== card.need;
  const why = card.status !== 'ready' ? card.blocker ?? 'This card cannot be paid now' : pickShort ? `Choose ${counted(card.need, 'unit')} to retire` : null;
  const worth = `${price ? priceWords(price) : 'the price'} for ${vpWords(card.vp)}`;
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
          <div><dt>When</dt><dd>{price?.price === 'Science' ? 'Once the Science is paid' : 'When the turn ends'}</dd></div>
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
  const confirm = (units: UnitId[]) => {
    close();
    answerDecision(`${paymentWords(card)}: it happens when the turn ends`, (o) => payAgeCard(o, card.era, units), undefined, 'commit');
  };
  return <dialog ref={dialog} className="modal age-pay" aria-labelledby={title} aria-describedby={description} data-testid="age-pay" data-era={card.era}
    onCancel={(e) => { e.preventDefault(); close(); }}>
    <button type="button" className="btn quiet agp-close" onClick={close} aria-label="Close" title="Close (Esc)">×</button>
    <PayPlate key={card.era} view={view} card={card} titleId={title} descriptionId={description} onConfirm={confirm} onClose={close} primaryRef={primary} />
  </dialog>;
}
