// The goods on a deal table: one row per term, its amount set in place, and rows for what else each side could put in.
import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { DEAL_GOLD_STEP, DEAL_GPT_STEP, FOOD_DEAL_TURNS, GPT_DEAL_TURNS, MAX_DEAL_GOLD, MAX_DEAL_GPT, MAX_DEAL_RESOURCE, DEAL_RESOURCE_STEP } from '../deals';
import type { DealDraft, DealSide } from '../dealDraft';
import type { DealForecast } from '../deals';
import type { Resource, SupplyKind } from '../types';
import { GoldStepper } from '../ui/GoldStepper';
import { thousands } from '../score';
import { Amounts } from '../ui/Amounts';
import { Tip } from '../ui/Tip';
import { marketPrice } from '../market';
import { useGame } from '../store';
import { TradeIcon } from '../ui/TradeIcon';
import { Half } from './Table';

/** Explicit input state for a numeric deal term so uncommitted/invalid text can never submit a stale prior number. */
export type TermInputState =
  | { readonly status: 'synced'; readonly value: number }
  | { readonly status: 'invalid'; readonly text: string; readonly reason: 'empty' | 'not-integer' | 'too-low' | 'too-high' };

export function parseTermInput(text: string, max: number, min = 1): TermInputState {
  const trimmed = text.trim();
  if (trimmed === '') return { status: 'invalid', text, reason: 'empty' };
  const n = Number(trimmed);
  if (!Number.isFinite(n) || !Number.isInteger(n)) return { status: 'invalid', text, reason: 'not-integer' };
  if (n < min) return { status: 'invalid', text, reason: 'too-low' };
  if (n > max) return { status: 'invalid', text, reason: 'too-high' };
  return { status: 'synced', value: n };
}

export function termInputError(label: string, max: number, state: TermInputState, min = 1): string | null {
  if (state.status === 'synced') return null;
  if (min === 0) return `Enter a whole number from 0 to ${max} for ${label}.`;
  return `Enter a whole number from 1 to ${max} for ${label}, or remove it.`;
}

/**
 * Align "What would it take?" with `blocked` forecast checks: block asking when the agreement itself is blocked,
 * a non-Gold term has a forecast error (GPT/resources) that setting lump Gold cannot fix, or a non-Gold term
 * input currently holds uncommitted invalid text.
 */
export function canAskDealPrice(
  d: Pick<DealDraft, 'canAsk' | 'engineBlocked' | 'gptForecast' | 'supplyError'>,
  nonGoldTermError: string | null,
): boolean {
  return d.canAsk && !d.engineBlocked && !d.gptForecast?.error && !d.supplyError && nonGoldTermError === null;
}

/** Counters that make a field show its term again: `gold` after a set price, both after Back. */
interface TermSync { gold: number; all: number }
/** The terms whose typed text is not a usable number yet, and the counters that reset the fields. */
export function useTermErrors() {
  const [invalid, setInvalid] = useState<Record<string, string>>({});
  const [sync, setSync] = useState<TermSync>({ gold: 0, all: 0 });
  const onInvalidChange = useCallback((key: string, error: string | null) => {
    setInvalid((prev) => {
      if (error === null) {
        if (!(key in prev)) return prev;
        const next = { ...prev };
        delete next[key];
        return next;
      }
      return prev[key] === error ? prev : { ...prev, [key]: error };
    });
  }, []);
  return {
    errors: Object.values(invalid), nonGoldError: Object.entries(invalid).find(([k]) => k !== 'gold')?.[1] ?? null, sync, onInvalidChange,
    syncGold: () => { onInvalidChange('gold', null); setSync((n) => ({ ...n, gold: n.gold + 1 })); },
    clear: () => { setInvalid({}); setSync((n) => ({ gold: n.gold + 1, all: n.all + 1 })); },
  };
}

type Good = SupplyKind | 'Gold' | 'Food';

/** A good's picture. What is paid every turn says so on the picture, so Gold a turn is never read as Gold. */
const Picture = ({ item, name }: { item: Good; name: string }) => <><TradeIcon item={item} size={52} />{name.endsWith(' a turn') && <i className="nt-each" aria-hidden="true">/ turn</i>}</>;

/** An amount to set by its buttons or by typing. Text that isn't a usable number stays in the box, and is told with `onInvalidChange`. */
export function AmountBox({ termKey, label, value, min = 1, max, step, resource, disabled, syncVersion = 0, onChange, onInvalidChange }: {
  termKey: string; label: string; value: number; min?: number; max: number; step: number; resource?: Resource; disabled?: boolean; syncVersion?: number;
  onChange(n: number): void; onInvalidChange(key: string, error: string | null): void;
}) {
  const [input, setInput] = useState<TermInputState>({ status: 'synced', value });
  const [shown, setShown] = useState({ value, syncVersion });
  if (value !== shown.value || syncVersion !== shown.syncVersion) {
    setShown({ value, syncVersion });
    setInput({ status: 'synced', value });
  }
  const error = disabled ? null : termInputError(label, max, input, min);
  useEffect(() => {
    onInvalidChange(termKey, error);
    return () => onInvalidChange(termKey, null);
  }, [termKey, error, onInvalidChange]);
  const set = (t: string) => {
    const parsed = parseTermInput(t, max, min);
    setInput(parsed);
    if (parsed.status === 'synced') onChange(parsed.value);
  };
  return <GoldStepper showIcon={false} disabled={disabled} value={input.status === 'synced' ? String(input.value) : input.text} min={min} max={max} step={step} label={label} resource={resource}
    onChange={set} onBlur={() => { if (input.status === 'synced') setInput({ status: 'synced', value }); }} />;
}

/** One good on the table: its picture, its amount and a cross that takes it off. */
function Term({ termKey, at, item, name, when, label, value, max, step, forecast, syncVersion = 0, fixed, onChange, onRemove, onInvalidChange }: {
  termKey: string; /** Where the keyboard finds it. */ at: string; item: Good; name: string; when: string; label: string; value: number; max: number; step: number; forecast?: DealForecast | null; syncVersion?: number; fixed?: boolean;
  onChange(n: number): void; onRemove(): void; onInvalidChange(key: string, error: string | null): void;
}) {
  const view = useGame((s) => s.views?.[s.seat]);
  const market = view && item !== 'Gold' && item !== 'Food' ? marketPrice(view, item, value) : null;
  const [input, setInput] = useState<TermInputState>({ status: 'synced', value });
  const [shown, setShown] = useState({ value, syncVersion });
  if (value !== shown.value || syncVersion !== shown.syncVersion) {
    setShown({ value, syncVersion });
    setInput({ status: 'synced', value });
  }
  const error = termInputError(label, max, input);
  useEffect(() => {
    onInvalidChange(termKey, error);
    return () => onInvalidChange(termKey, null);
  }, [termKey, error, onInvalidChange]);
  const set = (t: string) => {
    const parsed = parseTermInput(t, max);
    setInput(parsed);
    if (parsed.status === 'synced') onChange(parsed.value);
  };
  // Normalize valid formatting (e.g. "050" -> "50"), but never silently revert invalid text to a stale prior number.
  const onBlur = () => { if (input.status === 'synced') setInput({ status: 'synced', value }); };
  const bad = !!error || !!forecast?.error;
  return <li className={`nt-row nt-term${bad ? ' bad' : ''}`} data-testid="deal-term" data-term={at}>
    <Tip as="div" className="nt-pic" content={<><b>{value} {name}</b>{forecast && <p>{forecast.error ?? forecast.text}</p>}</>}><Picture item={item} name={name} />{forecast && !bad && <span className="sr-only" data-testid="deal-forecast">{forecast.text}</span>}</Tip>
    <span className="nt-what"><b>{name.replace(/ a turn$/, '')}</b><small>{when}</small></span>
    {fixed ? <b className="nt-amount">{thousands(value)}</b> : <><GoldStepper showIcon={false} value={input.status === 'synced' ? String(input.value) : input.text} onChange={set} onBlur={onBlur} max={max} step={step} label={label} resource={item === 'Gold' || item === 'Food' ? undefined : item} food={item === 'Food'} />
    <button type="button" className="nt-mark nt-remove" aria-label={`Remove ${label}`} onClick={onRemove}>×</button></>}
    {market && <small className="nt-market" data-testid="term-market"><Amounts text={`World market: ${market.buy !== null ? `buy for ${thousands(market.buy)} Gold, ` : ''}sell for ${thousands(market.sell)} Gold`} /></small>}
  </li>;
}

/** The keyboard follows a good that a click moved between the deal and a tray: there it is a new control. */
export function useMovedGood() {
  const moved = useRef<string | null>(null);
  useLayoutEffect(() => {
    const key = moved.current, table = document.querySelector<HTMLElement>('dialog.nt');
    moved.current = null;
    if (!key || !table || (document.activeElement && document.activeElement !== document.body)) return;
    const to = table.querySelector<HTMLElement>(`[data-term="${key}"] input`) ?? table.querySelector<HTMLElement>(`[data-add="${key}"]`) ?? table.querySelector<HTMLElement>('.nt-close');
    to?.focus({ preventScroll: true });
    to?.scrollIntoView?.({ block: 'nearest' });
  });
  return (key: string, act: () => void) => () => { moved.current = key; act(); };
}
type Move = ReturnType<typeof useMovedGood>;

/** One side of the board: every good that side gives, its amount set in place. */
export function Goods({ side, title, testId, sync, onInvalidChange, sign, move, tray, stock, fixed }: {
  side: DealSide; /** Names each field: "You give". */ title: string; testId: string; sync: TermSync; onInvalidChange(key: string, error: string | null): void;
  /** What the agreement itself gives this side. */ sign?: ReactNode; move: Move; tray: string; stock: ReactNode; /** These terms can only be read. */ fixed?: boolean;
}) {
  const { gold, gpt, food, resources, onGold, onGpt, onResource } = side;
  const empty = gold <= 0 && gpt <= 0 && !food?.amount && !resources.length;
  const key = (k: string) => `${testId}:${k}`;
  return <Half title={title} testId={testId} tray={tray} stock={stock}>
    {empty && !sign ? <p className="nt-none">Nothing yet</p> : <ul className="nt-rows">
      {sign}
      {gold > 0 && onGold && <Term termKey="gold" at={key('gold')} item="Gold" name="Gold" when="once" label={`${title}: Gold`} value={gold} max={MAX_DEAL_GOLD} step={DEAL_GOLD_STEP} syncVersion={sync.gold} onChange={onGold} onRemove={move(key('gold'), () => onGold(0))} onInvalidChange={onInvalidChange} fixed={fixed} />}
      {gpt > 0 && onGpt && <Term termKey="gpt" at={key('gpt')} item="Gold" name="Gold a turn" when={`${GPT_DEAL_TURNS} turns`} label={`${title}: Gold a turn`} value={gpt} max={MAX_DEAL_GPT} step={DEAL_GPT_STEP} syncVersion={sync.all} onChange={onGpt} onRemove={move(key('gpt'), () => onGpt(0))} onInvalidChange={onInvalidChange} fixed={fixed} />}
      {food && food.amount > 0 && <Term termKey="food" at={key('food')} item="Food" name="Food a turn" when={`${FOOD_DEAL_TURNS} turns`} label={`${title}: Food a turn`} value={food.amount} max={food.max} step={1} syncVersion={sync.all} forecast={food.forecast} onChange={food.setAmount} onRemove={move(key('food'), () => food.setAmount(0))} onInvalidChange={onInvalidChange} fixed={fixed} />}
      {resources.map((r) => <Term key={r.resource} termKey={`res:${r.resource}`} at={key(r.resource)} item={r.resource} name={r.resource} when="once" label={`${title}: ${r.resource}`} value={r.amount} max={Math.min(r.max, MAX_DEAL_RESOURCE)} step={DEAL_RESOURCE_STEP} syncVersion={sync.all} forecast={r.forecast}
        onChange={(n) => onResource(r.resource, n)} onRemove={move(key(r.resource), () => onResource(r.resource, 0))} onInvalidChange={onInvalidChange} fixed={fixed} />)}
    </ul>}
  </Half>;
}

/** Everything else that side could put in, for its tray. What it has none of is greyed, at the end, with the reason. */
export function Stock({ side, testId, noGold, gold: has, move }: { side: DealSide; testId: string; /** How much Gold that side has. */ gold?: number; /** Why no Gold can change hands. */ noGold: string | null; move: Move }) {
  const { gold, gpt, food, addableResources, spentResources, onGold, onGpt, onResource, startGold, startGpt } = side;
  const row = (k: string, item: Good, name: string, note: string, id: string, add: () => void) =>
    <button key={k} type="button" className="nt-row nt-stock" data-add={`${testId}:${k}`} data-testid={id} aria-label={`Add ${name} (${note})`} onClick={move(`${testId}:${k}`, add)}>
      <span className="nt-pic"><Picture item={item} name={name} /></span><span className="nt-what"><b>{name}</b><small>{note}</small></span><i className="nt-mark" aria-hidden="true">+</i></button>;
  const none = [...(noGold ? [{ item: 'Gold' as Good, why: noGold }] : []), ...spentResources.map((r) => ({ item: r as Good, why: 'None free' }))];
  return <>
    {!gold && onGold && row('gold', 'Gold', 'Gold', has === undefined ? 'once' : `once, up to ${thousands(has)}`, `${testId}-add-gold`, () => onGold(startGold))}
    {!gpt && onGpt && row('gpt', 'Gold', 'Gold a turn', `${GPT_DEAL_TURNS} turns`, `${testId}-add-gpt`, () => onGpt(startGpt))}
    {food && !food.amount && row('food', 'Food', 'Food a turn', food.spare === undefined ? `${FOOD_DEAL_TURNS} turns` : `${FOOD_DEAL_TURNS} turns, up to ${food.spare}`, `${testId}-add-food`, () => food.setAmount(1))}
    {addableResources.map((r) => row(r.resource, r.resource, r.resource, `once, up to ${thousands(r.free)}`, `deal-add-${r.resource.toLowerCase()}`, () => onResource(r.resource, r.start)))}
    {none.map(({ item, why }) => <div key={item} className="nt-row off"><span className="nt-pic"><Picture item={item} name={item} /></span><span className="nt-what"><b>{item}</b><small>{why}</small></span></div>)}
  </>;
}
