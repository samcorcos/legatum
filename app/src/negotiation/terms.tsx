// The goods on a deal table: one tile per term, its amount set in place, and under them what else that side could put in.
import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { DEAL_GOLD_STEP, DEAL_GPT_STEP, FOOD_DEAL_TURNS, GPT_DEAL_TURNS, MAX_DEAL_GOLD, MAX_DEAL_GPT, MAX_DEAL_RESOURCE, RESOURCE_DEAL_TURNS } from '../deals';
import type { DealDraft, DealSide } from '../dealDraft';
import type { DealForecast } from '../deals';
import type { Resource } from '../types';
import { GoldStepper } from '../ui/GoldStepper';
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
function Term({ termKey, item, name, when, label, value, max, step, forecast, syncVersion = 0, onChange, onRemove, onInvalidChange }: {
  termKey: string; item: Good; name: string; when: string; label: string; value: number; max: number; step: number; forecast?: DealForecast | null; syncVersion?: number;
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
  return <li className={`nt-term${bad ? ' bad' : ''}`} data-testid="deal-term" data-term={termKey}>
    <Tip as="div" className="nt-tile-art" content={<><b>{value} {name}</b>{forecast && <p>{forecast.error ?? forecast.text}</p>}</>}><TradeIcon item={item} size={52} />{forecast && !bad && <span className="sr-only" data-testid="deal-forecast">{forecast.text}</span>}</Tip>
    <button type="button" className="nt-remove" aria-label={`Remove ${label}`} onClick={onRemove}>×</button>
    <span className="nt-term-name"><b>{name}</b><small>{when}</small></span>
    <GoldStepper showIcon={false} value={input.status === 'synced' ? String(input.value) : input.text} onChange={set} onBlur={onBlur} max={max} step={step} label={label} resource={item === 'Gold' || item === 'Food' ? undefined : item} food={item === 'Food'} />
  </li>;
}

/** Something a side could put in, or why it can't. */
function Stock({ addKey, item, name, note, testId, why, onAdd }: { addKey: string; item: Good; name: string; note?: string; testId: string; why?: string; onAdd?(): void }) {
  const inside = <><TradeIcon item={item} size={30} /><b>{name}</b>{note && <small>{note}</small>}</>;
  return why ? <Tip as="span" className="nt-stock off" content={why}><TradeIcon item={item} size={26} /><span className="sr-only">{why}</span></Tip>
    : <button type="button" className="nt-stock" data-add={addKey} data-testid={testId} aria-label={`Add ${name}${note ? ` (${note})` : ''}`} onClick={onAdd}>{inside}<i aria-hidden="true">+</i></button>;
}

/** What one side gets out of the deal: the goods the other side gives, and what else it could give. */
export function Goods({ side, title, heading, stockTitle, noGold, testId, goldSync, onInvalidChange, sign, closed }: {
  side: DealSide; /** Names each field: "The Mongols get". */ title: string; heading: ReactNode; stockTitle: string;
  /** Why no Gold can change hands. */ noGold: string | null;
  testId: string; goldSync: number; onInvalidChange(key: string, error: string | null): void;
  /** What the agreement itself gives this side. */ sign?: ReactNode; /** Why nothing more can be traded. */ closed?: string | null;
}) {
  const { gold, gpt, food, resources, addableResources, spentResources, onGold, onGpt, onResource, startGold, startGpt } = side;
  const root = useRef<HTMLElement>(null);
  // A good that moves between the table and the stock is a new control: the keyboard goes with it.
  const moved = useRef<string | null>(null);
  const move = (key: string, act: () => void) => () => { moved.current = key; act(); };
  useLayoutEffect(() => {
    const key = moved.current, el = root.current;
    moved.current = null;
    if (!key || !el || (document.activeElement && document.activeElement !== document.body)) return;
    const to = el.querySelector<HTMLElement>(`[data-term="${key}"] input`) ?? el.querySelector<HTMLElement>(`[data-add="${key}"]`) ?? el.querySelector<HTMLElement>('button, input');
    to?.focus({ preventScroll: true });
    (el.querySelector(`[data-term="${key}"]`) ?? to)?.scrollIntoView?.({ block: 'nearest' });
  });
  const more = (gold <= 0 && !!onGold) || (gpt <= 0 && !!onGpt) || (!!food && !food.amount) || addableResources.length > 0;
  const empty = gold <= 0 && gpt <= 0 && !food?.amount && !resources.length;
  return <section ref={root} className="nt-side" data-testid={testId} aria-label={title}>
    {heading}
    <div className="nt-goods">
      {empty && !sign && <p className="nt-none nt-slot">Nothing yet</p>}
      {(!empty || sign) && <ul className="nt-terms">
        {sign && <li>{sign}</li>}
        {gold > 0 && onGold && <Term termKey="gold" item="Gold" name="Gold" when="once" label={`${title}: Gold`} value={gold} max={MAX_DEAL_GOLD} step={DEAL_GOLD_STEP} syncVersion={goldSync} onChange={onGold} onRemove={move('gold', () => onGold(0))} onInvalidChange={onInvalidChange} />}
        {gpt > 0 && onGpt && <Term termKey="gpt" item="Gold" name="Gold a turn" when={`${GPT_DEAL_TURNS} turns`} label={`${title}: Gold a turn`} value={gpt} max={MAX_DEAL_GPT} step={DEAL_GPT_STEP} onChange={onGpt} onRemove={move('gpt', () => onGpt(0))} onInvalidChange={onInvalidChange} />}
        {food && food.amount > 0 && <Term termKey="food" item="Food" name="Food a turn" when={`${FOOD_DEAL_TURNS} turns`} label={`${title}: Food a turn`} value={food.amount} max={food.max} step={1} forecast={food.forecast} onChange={food.setAmount} onRemove={move('food', () => food.setAmount(0))} onInvalidChange={onInvalidChange} />}
        {resources.map((r) => <Term key={r.resource} termKey={`res:${r.resource}`} item={r.resource} name={r.resource} when={`${RESOURCE_DEAL_TURNS} turns`} label={`${title}: ${r.resource}`} value={r.amount} max={Math.min(r.max, MAX_DEAL_RESOURCE)} step={1} forecast={r.forecast}
          onChange={(n) => onResource(r.resource, n)} onRemove={move(`res:${r.resource}`, () => onResource(r.resource, 0))} onInvalidChange={onInvalidChange} />)}
      </ul>}
      <h4>{closed ?? (more ? stockTitle : noGold || spentResources.length ? 'Nothing more to spare' : '')}</h4>
      <div className="nt-stocks">
        {gold <= 0 && onGold && <Stock addKey="gold" testId={`${testId}-add-gold`} item="Gold" name="Gold" note="once" onAdd={move('gold', () => onGold(startGold))} />}
        {gpt <= 0 && onGpt && <Stock addKey="gpt" testId={`${testId}-add-gpt`} item="Gold" name="Gold" note="a turn" onAdd={move('gpt', () => onGpt(startGpt))} />}
        {food && !food.amount && <Stock addKey="food" testId={`${testId}-add-food`} item="Food" name="Food" note={food.spare !== undefined ? `${food.spare} spare` : 'a turn'} onAdd={move('food', () => food.setAmount(1))} />}
        {addableResources.map((r) => <Stock key={r.resource} addKey={`res:${r.resource}`} testId={`deal-add-${r.resource.toLowerCase()}`} item={r.resource} name={r.resource} note={`${r.spare} spare`} onAdd={move(`res:${r.resource}`, () => onResource(r.resource, 1))} />)}
        {noGold && <Stock addKey="" testId="" item="Gold" name="Gold" why={noGold} />}
        {spentResources.map((r) => <Stock key={r} addKey="" testId="" item={r} name={r} why={`No ${r} to spare.`} />)}
      </div>
    </div>
  </section>;
}
