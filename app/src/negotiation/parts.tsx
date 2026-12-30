// Small pieces every negotiating table shares: tiles, the leaders' figures and the other side's answer.
import type { ReactNode } from 'react';
import { wearinessParts } from '../limitedWars';
import { cityStem, cityTier, cityUrl } from '../map/cityArt';
import type { DealVerdict } from '../dealDraft';
import { useCoarsePointer } from '../ui/useCoarsePointer';
import { Icon, Kbd } from '../ui/bits';
import { Tip } from '../ui/Tip';
import { thousands } from '../score';
import { armyRows } from '../warPlate';
import type { CityId, PlayerView, TeamId, Weariness } from '../types';
import { empireMembers, unmetTeam } from '../empires';
import { playerInk } from '../theme';
import { EmpireCrest } from '../ui/vpParts';
import { Face } from './Table';

/** The city as the map paints it, for its size and its owner's era. */
export function CityArt({ view, city }: { view: PlayerView; city: CityId }) {
  const c = view.cities.find((x) => x.id === city);
  const stem = c && cityStem((view.players.find((p) => p.id === c.owner)?.era ?? 1) - 1, cityTier(c.population), c.id);
  const src = stem ? cityUrl(stem, 128) ?? cityUrl(stem) : null;
  return src ? <img className="nt-cityart" src={src} alt="" draggable={false} /> : <Icon name="ui-tally-city" size={30} />;
}

export function SideCrest({ view, team }: { view: PlayerView; team: TeamId }) {
  const lead = team === view.team ? view.players.find((p) => p.id === view.me) : empireMembers(view, team)[0];
  return lead ? <EmpireCrest e={{ faction: lead.faction, ink: playerInk(lead.id), unmet: unmetTeam(view, team) }} size={20} /> : null;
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
  return row ? <Tip as="div" className="nt-stat" content="The fighting strength of all their units together."><Icon name="ui-tally-battle" size={15} /><span>{thousands(row.points)} army points</span></Tip> : null;
}

export function GoldStat({ text, tip }: { text: string; tip: string }) {
  return <Tip as="div" className="nt-stat" content={tip}><Icon name="yield-gold" size={15} color="#d3b36a" /><span>{text}</span></Tip>;
}

/** What they say to the terms on the table, beside their face. */
export function Answer({ view, team, tone, head, children, testId }: { view: PlayerView; team: TeamId; tone?: 'yes' | 'no'; head: ReactNode; children?: ReactNode; testId?: string }) {
  return <div className={`nt-answer${tone ? ` ${tone}` : ''}`} role="status" data-testid={testId} data-verdict={testId ? tone : undefined}>
    <Face view={view} team={team} size={42} />
    <div><strong>{tone === 'yes' && <Icon name="ui-check" size={13} />}{head}</strong>{children && <> <p>{children}</p></>}</div>
  </div>;
}

/** A deal's live answer (`dealDraft.ts::dealVerdict`, shared with the phone's deal page). */
export function Verdict({ view, team, verdict, retry }: { view: PlayerView; team: TeamId; verdict: DealVerdict | null; retry(): void }) {
  if (!verdict) return null;
  const tone = verdict.tone === 'muted' ? undefined : verdict.tone;
  return <Answer view={view} team={team} tone={tone} testId="deal-verdict" head={verdict.strong ?? verdict.text}>
    {(verdict.strong || verdict.retry) && <>{verdict.strong && verdict.text}{verdict.retry && <button type="button" className="nt-link" onClick={retry}>Ask again</button>}</>}
  </Answer>;
}

/** Puts the keyboard on the table's next step, or on Close when there is none yet, never on nothing. */
export const focusStep = (el: HTMLButtonElement | null) => (el?.disabled ? el.closest('dialog')?.querySelector<HTMLButtonElement>('.nt-close') : el)?.focus({ preventScroll: true });

/** A table's button, with its single key when it has one. The primary is the one thing to do next. */
export function Act({ hotkey, primary, children, ref, ...rest }: { hotkey?: string; primary?: boolean; children: ReactNode; ref?: React.Ref<HTMLButtonElement> } & React.ButtonHTMLAttributes<HTMLButtonElement>) {
  const touch = useCoarsePointer();
  return <button ref={ref} type="button" className={`btn nt-act ${primary ? 'primary' : ''}`} aria-keyshortcuts={touch ? undefined : hotkey} {...rest}><span>{children}</span>{hotkey && !touch && <span aria-hidden="true"><Kbd>{hotkey}</Kbd></span>}</button>;
}
