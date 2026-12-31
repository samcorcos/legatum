// Small pieces every negotiating table shares: a city's row, the leaders' figures and the other side's answer.
import { useLayoutEffect, useRef, type ReactNode } from 'react';
import { conquestPoints, limitedWars, ours, wearinessParts, backlashText, type Backlash } from '../limitedWars';
import { mapPlayerColor } from '../map/style';
import { counted } from '../plural';
import { cityStem, cityTier, cityUrl } from '../map/cityArt';
import type { DealVerdict } from '../dealDraft';
import { useCoarsePointer } from '../ui/useCoarsePointer';
import { Icon, Kbd } from '../ui/bits';
import { Tip } from '../ui/Tip';
import { thousands } from '../score';
import { armyRows, UNKNOWN_ARMY } from '../warPlate';
import type { CityId, ClaimView, PlayerView, TeamId, Weariness } from '../types';
import { playerInk } from '../theme';
import { EmpireCrest } from '../ui/vpParts';

/** The city as the map paints it, for its size and its owner's era. */
function CityArt({ view, city }: { view: PlayerView; city: CityId }) {
  const c = view.cities.find((x) => x.id === city);
  const stem = c && cityStem((view.players.find((p) => p.id === c.owner)?.era ?? 1) - 1, cityTier(c.population), c.id);
  const src = stem ? cityUrl(stem, 128) ?? cityUrl(stem) : null;
  return src ? <img className="nt-cityart" src={src} alt="" draggable={false} /> : <Icon name="ui-tally-city" size={30} />;
}

/** A city as one row, in the deal or waiting under it: its picture on its holder's colour, striped in its owner's while an
 *  army occupies it as on the map, with its population and holder; its name; and what these terms do with it. */
export function CityRow({ view, c, fate, does, mark, onClick }: { view: PlayerView; c: ClaimView; /** Two or three words. */ fate: string; /** What a click does, for a screen reader. */ does?: string; /** What a click does, as a sign. */ mark: '+' | '×'; onClick?(): void }) {
  const occupied = c.holder !== c.legal, capital = occupied && c.points > 1;
  const people = view.cities.find((x) => x.id === c.city)?.population, holder = view.players.find((p) => p.id === c.holder);
  const inside = <><span className={`nt-pic nt-land${occupied ? ' occupied' : ''}`}><CityArt view={view} city={c.city} />
      {people !== undefined && <span className="nt-pop">{people}</span>}{capital && <span className="nt-cap"><Icon name="capital" size={12} /></span>}
      {occupied && holder && <span className="nt-holder"><EmpireCrest e={{ faction: holder.faction, ink: playerInk(holder.id), unmet: false }} size={16} /></span>}</span>
    <span className="nt-what"><b>{c.name}</b>{fate && <small>{fate}</small>}</span>{onClick && <i className="nt-mark" aria-hidden="true">{mark}</i>}</>;
  const props = { className: 'nt-row', 'data-testid': `settle-${c.city}`, style: { ['--holds' as string]: mapPlayerColor(c.holder), ['--owns' as string]: mapPlayerColor(c.legal) } };
  const tip = <><b>{c.name}</b>{people !== undefined && <p>{people} population</p>}{occupied && <p>{holder && ours(view, holder.id) ? 'Your army holds it' : 'Their army holds it'}</p>}
    <p>{capital ? `Original capital: counts as ${c.points} conquests` : `Counts as ${counted(c.points, 'conquest')} for the empire that gains it`}</p></>;
  return <Tip as="div" className="nt-city" content={tip}>{onClick
    ? <button type="button" {...props} aria-label={[c.name, fate, does].filter(Boolean).join('. ')} onClick={onClick}>{inside}</button> : <div {...props}>{inside}</div>}</Tip>;
}

/** How tired a side is of this War: ten soldiers, one falls for every ten points. */
export function WearinessStat({ who, w }: { who: string; w: Weariness }) {
  const fallen = Math.min(10, Math.floor(w.total / 10));
  return <Tip as="div" className="nt-stat" content={<><b>War weariness: {w.total} of 100</b><p>{wearinessParts(w)}</p></>}>
    <span className="nt-soldiers" role="meter" aria-label={`${who}: war weariness`} aria-valuemin={0} aria-valuemax={100} aria-valuenow={w.total}>
      {Array.from({ length: 10 }, (_, i) => <Icon key={i} name={i < fallen ? 'ui-tally-kill' : 'ui-tally-battle'} size={13} className={i < fallen ? 'down' : ''} />)}
    </span><b className="nt-n">{w.total}</b><span className="sr-only">War weariness of 100. {wearinessParts(w)}</span>
  </Tip>;
}

export function ArmyStat({ view, team }: { view: PlayerView; team: TeamId }) {
  const row = armyRows(view, team)?.find((r) => r.team === team);
  if (row?.points === null) return <div className="nt-stat unknown" data-testid="army-unknown"><Icon name="ui-tally-battle" size={15} /><span>{UNKNOWN_ARMY}</span></div>;
  return row ? <Tip as="div" className="nt-stat" content="The fighting strength of all their units together."><Icon name="ui-tally-battle" size={15} /><span>{thousands(row.points)} army points</span></Tip> : null;
}

/** A figure these terms change shows both: before → after. */
export function GoldStat({ who, from, to = from, plus = false, unit, tip, children }: { /** Whose, on a team. */ who?: string; from: number; to?: number; plus?: boolean; unit: string; tip: ReactNode; children?: ReactNode }) {
  const say = (n: number) => `${plus && n >= 0 ? '+' : ''}${thousands(n)}`;
  return <Tip as="div" className="nt-stat" content={tip}><Icon name="yield-gold" size={16} color="#d3b36a" /><span>{who && `${who}: `}{say(from)}{to !== from && <> → <b className={to < from ? 'cost' : 'gain'}>{say(to)}</b></>} {unit}</span>{children}</Tip>;
}

/** What a side has conquered lately, and what these terms make of it. */
export function ConquestStat({ view, team, b }: { view: PlayerView; team: TeamId; b?: Backlash }) {
  const now = conquestPoints(view, team), then = b?.after ?? now, target = limitedWars(view)?.target;
  if (!now && !then) return null;
  return <Tip as="div" className="nt-stat" content={b ? backlashText(view, b) : `At ${target}, neighbours may unite against them.`}><Icon name="ui-tally-city" size={15} />
    <span>{b && then !== now ? <>{now} → <b className={target !== undefined && then >= target ? 'cost' : ''}>{then}</b></> : then} {then === 1 ? 'conquest' : 'conquests'}</span></Tip>;
}

/** What they say to the terms on the table. */
export function Answer({ tone, head, children, testId }: { tone?: 'yes' | 'no'; head: ReactNode; children?: ReactNode; testId?: string }) {
  return <div className={`nt-answer${tone ? ` ${tone}` : ''}`} role="status" data-testid={testId} data-verdict={testId ? tone : undefined}>
    <strong>{tone === 'yes' && <Icon name="ui-check" size={13} />}{head}</strong>{children && <> <p>{children}</p></>}
  </div>;
}

/** A deal's live answer (`dealDraft.ts::dealVerdict`). */
export function Verdict({ verdict, retry }: { verdict: DealVerdict | null; retry(): void }) {
  if (!verdict) return null;
  const tone = verdict.tone === 'muted' ? undefined : verdict.tone;
  return <Answer tone={tone} testId="deal-verdict" head={verdict.strong ?? verdict.text}>
    {(verdict.strong || verdict.retry) && <>{verdict.strong && verdict.text}{verdict.retry && <button type="button" className="nt-link" onClick={retry}>Ask again</button>}</>}
  </Answer>;
}

/** Puts the keyboard on the table's next step, or on Close when there is none yet, never on nothing. */
export const focusStep = (el: HTMLButtonElement | null) => (el?.disabled ? el.closest('dialog')?.querySelector<HTMLButtonElement>('.nt-close') : el)?.focus({ preventScroll: true });

/** After a click that swaps the buttons, the keyboard goes to the new next step instead of nowhere. */
export function useNextStep(primary: React.RefObject<HTMLButtonElement | null>) {
  const wanted = useRef(false);
  useLayoutEffect(() => {
    if (!wanted.current) return;
    wanted.current = false;
    if (!document.activeElement || document.activeElement === document.body) focusStep(primary.current);
  });
  return () => { wanted.current = true; };
}

/** A table's button, with its single key when it has one. The primary is the one thing to do next. */
export function Act({ hotkey, primary, children, ref, ...rest }: { hotkey?: string; primary?: boolean; children: ReactNode; ref?: React.Ref<HTMLButtonElement> } & React.ButtonHTMLAttributes<HTMLButtonElement>) {
  const touch = useCoarsePointer();
  return <button ref={ref} type="button" className={`btn nt-act ${primary ? 'primary' : ''}`} aria-keyshortcuts={touch ? undefined : hotkey} {...rest}><span>{children}</span>{hotkey && !touch && <span aria-hidden="true"><Kbd>{hotkey}</Kbd></span>}</button>;
}
