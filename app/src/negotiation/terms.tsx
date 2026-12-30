// The goods on a deal table: one tile per term, its amount set in place, and the shelf of what else each side could put in.
import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { DEAL_GOLD_STEP, DEAL_GPT_STEP, FOOD_DEAL_TURNS, GPT_DEAL_TURNS, MAX_DEAL_GOLD, MAX_DEAL_GPT, MAX_DEAL_RESOURCE, RESOURCE_DEAL_TURNS } from '../deals';
import type { DealDraft, DealSide } from '../dealDraft';
import type { DealForecast } from '../deals';
import type { Resource } from '../types';
import { GoldStepper } from '../ui/GoldStepper';
import { thousands } from '../score';
import { Tip } from '../ui/Tip';
import { TradeIcon } from '../ui/TradeIcon';

/** Explicit input state for a numeric deal term so uncommitted/invalid text can never submit a stale prior number. */
export type TermInputState =
  | { readonly status: 'synced'; readonly value: number }
  | { readonly status: 'invalid'; readonly text: string; readonly reason: 'empty' | 'not-integer' | 'too-low' | 'too-high' };

export function parseTermInput(text: string, max: number): TermInputState {
  const trimmed = text.trim();
  if (trimmed === '') return { status: 'invalid', text, reason: 'empty' };
  const n = Number(trimmed);
  if (!Number.isFinite(n) || !Number.isInteger(n)) return { status: 'invalid', text, reason: 'not-integer' };
  if (n < 1) return { status: 'invalid', text, reason: 'too-low' };
  if (n > max) return { status: 'invalid', text, reason: 'too-high' };
  return { status: 'synced', value: n };
}

export function termInputError(label: string, max: number, state: TermInputState): string | null {
  if (state.status === 'synced') return null;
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

/** The terms whose typed text is not a usable number yet, and the counter that resets the Gold field after a set price. */
export function useTermErrors() {
  const [invalid, setInvalid] = useState<Record<string, string>>({});
  const [goldSync, setGoldSync] = useState(0);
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
    errors: Object.values(invalid), nonGoldError: Object.entries(invalid).find(([k]) => k !== 'gold')?.[1] ?? null, goldSync, onInvalidChange,
    syncGold: () => { onInvalidChange('gold', null); setGoldSync((n) => n + 1); },
    clear: () => { setInvalid({}); setGoldSync((n) => n + 1); },
  };
}

type Good = Resource | 'Gold' | 'Food';

/** One good on the table: its picture, its amount and a cross that takes it off. */
function Term({ termKey, at, item, name, when, label, value, max, step, forecast, syncVersion = 0, onChange, onRemove, onInvalidChange }: {
  termKey: string; /** Where the keyboard finds it. */ at: string; item: Good; name: string; when: string; label: string; value: number; max: number; step: number; forecast?: DealForecast | null; syncVersion?: number;
  onChange(n: number): void; onRemove(): void; onInvalidChange(key: string, error: string | null): void;
}) {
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
  return <li className={`nt-term${bad ? ' bad' : ''}`} data-testid="deal-term" data-term={at}>
    <Tip as="div" className="nt-tile-art" content={<><b>{value} {name}</b>{forecast && <p>{forecast.error ?? forecast.text}</p>}</>}><TradeIcon item={item} size={52} />{forecast && !bad && <span className="sr-only" data-testid="deal-forecast">{forecast.text}</span>}</Tip>
    <button type="button" className="nt-remove" aria-label={`Remove ${label}`} onClick={onRemove}>×</button>
    <span className="nt-term-name"><b>{name}</b><small>{when}</small></span>
    <GoldStepper showIcon={false} value={input.status === 'synced' ? String(input.value) : input.text} onChange={set} onBlur={onBlur} max={max} step={step} label={label} resource={item === 'Gold' || item === 'Food' ? undefined : item} food={item === 'Food'} />
  </li>;
}

/** The keyboard follows a good that a click moved between the board and a shelf: there it is a new control. */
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
export function Goods({ side, title, testId, goldSync, onInvalidChange, sign, move }: {
  side: DealSide; /** Names each field: "You give". */ title: string; testId: string; goldSync: number; onInvalidChange(key: string, error: string | null): void;
  /** What the agreement itself gives this side. */ sign?: ReactNode; move: Move;
}) {
  const { gold, gpt, food, resources, onGold, onGpt, onResource } = side;
  const empty = gold <= 0 && gpt <= 0 && !food?.amount && !resources.length;
  const key = (k: string) => `${testId}:${k}`;
  return <section className="nt-side" data-testid={testId} aria-label={title}>
    <h2>{title}</h2>
    {empty && !sign ? <p className="nt-none">Nothing yet</p> : <ul className="nt-terms">
      {sign}
      {gold > 0 && onGold && <Term termKey="gold" at={key('gold')} item="Gold" name="Gold" when="once" label={`${title}: Gold`} value={gold} max={MAX_DEAL_GOLD} step={DEAL_GOLD_STEP} syncVersion={goldSync} onChange={onGold} onRemove={move(key('gold'), () => onGold(0))} onInvalidChange={onInvalidChange} />}
      {gpt > 0 && onGpt && <Term termKey="gpt" at={key('gpt')} item="Gold" name="Gold a turn" when={`${GPT_DEAL_TURNS} turns`} label={`${title}: Gold a turn`} value={gpt} max={MAX_DEAL_GPT} step={DEAL_GPT_STEP} onChange={onGpt} onRemove={move(key('gpt'), () => onGpt(0))} onInvalidChange={onInvalidChange} />}
      {food && food.amount > 0 && <Term termKey="food" at={key('food')} item="Food" name="Food a turn" when={`${FOOD_DEAL_TURNS} turns`} label={`${title}: Food a turn`} value={food.amount} max={food.max} step={1} forecast={food.forecast} onChange={food.setAmount} onRemove={move(key('food'), () => food.setAmount(0))} onInvalidChange={onInvalidChange} />}
      {resources.map((r) => <Term key={r.resource} termKey={`res:${r.resource}`} at={key(r.resource)} item={r.resource} name={r.resource} when={`${RESOURCE_DEAL_TURNS} turns`} label={`${title}: ${r.resource}`} value={r.amount} max={Math.min(r.max, MAX_DEAL_RESOURCE)} step={1} forecast={r.forecast}
        onChange={(n) => onResource(r.resource, n)} onRemove={move(key(r.resource), () => onResource(r.resource, 0))} onInvalidChange={onInvalidChange} />)}
    </ul>}
  </section>;
}

/** Everything else that side could put in, for its shelf. What it has none of is a small mark at the end. */
export function Stock({ side, testId, noGold, gold: has, move }: { side: DealSide; testId: string; /** How much Gold that side has. */ gold?: number; /** Why no Gold can change hands. */ noGold: string | null; move: Move }) {
  const { gold, gpt, food, resources, addableResources, spentResources, onGold, onGpt, onResource, startGold, startGpt } = side;
  // What is in the deal leaves its place on the shelf, faded.
  const away = (k: string, item: Good, name: string) => <div key={k} className="nt-stock away" aria-hidden="true"><TradeIcon item={item} size={38} /><b>{name}</b><small>in the deal</small></div>;
  const tile = (k: string, item: Good, name: string, note: string, id: string, add: () => void) =>
    <button key={k} type="button" className="nt-stock" data-add={`${testId}:${k}`} data-testid={id} aria-label={`Add ${name} (${note})`} onClick={move(`${testId}:${k}`, add)}><TradeIcon item={item} size={38} /><b>{name}</b><small>{k === 'gold' && has !== undefined ? `up to ${thousands(has)}` : note}</small></button>;
  const none = [...(noGold ? [{ item: 'Gold' as Good, why: noGold }] : []), ...spentResources.map((r) => ({ item: r as Good, why: `No ${r} to spare.` }))];
  return <>
    {gold > 0 ? away('gold', 'Gold', 'Gold') : onGold && tile('gold', 'Gold', 'Gold', 'once', `${testId}-add-gold`, () => onGold(startGold))}
    {gpt > 0 ? away('gpt', 'Gold', 'Gold') : onGpt && tile('gpt', 'Gold', 'Gold', 'a turn', `${testId}-add-gpt`, () => onGpt(startGpt))}
    {food && (food.amount ? away('food', 'Food', 'Food') : tile('food', 'Food', 'Food', food.spare !== undefined ? `${food.spare} spare` : 'a turn', `${testId}-add-food`, () => food.setAmount(1)))}
    {resources.map((r) => away(r.resource, r.resource, r.resource))}
    {addableResources.map((r) => tile(r.resource, r.resource, r.resource, `${r.spare} spare`, `deal-add-${r.resource.toLowerCase()}`, () => onResource(r.resource, 1)))}
    {none.length > 0 && <div className="nt-spent">{none.map(({ item, why }) => <Tip key={item} as="span" content={why}><TradeIcon item={item} size={22} /><span className="sr-only">{why}</span></Tip>)}</div>}
  </>;
}
