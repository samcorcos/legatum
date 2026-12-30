// Limited wars (Beta): the desktop peace table. At War the only deal is a Peace, and what it settles is cities: each one
// goes to a side by a click on the map or in the tray, on the same draft the phone uses (settlementDraft.ts). With an offer
// of theirs open it is your counter-offer; with no free city left to them, it imposes Peace.
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { answerWindow, backlashText, imposeText, noDealText, ours, settlementSpeaker, type Backlash } from '../limitedWars';
import { IMPOSE_WHEN, settlementVerdict, useSettlementDraft, type SettlementAnswer } from '../settlementDraft';
import { empireTitle } from '../empires';
import { counted, upperFirst } from '../plural';
import { withThe } from '../resources';
import { useGame } from '../store';
import { playerInk } from '../theme';
import type { CityId, ClaimView, PeaceProposal, PlayerView, WarFront } from '../types';
import { Icon } from '../ui/bits';
import { keepNameTogether } from '../ui/nameWrap';
import { Tip } from '../ui/Tip';
import { warFacts } from '../warPlate';
import { Act, Answer, ArmyStat, CityArt, SideCrest, WearinessStat } from './parts';
import { cityOwner, quickTreaties, settlementFixes } from './settlementFixes';
import { Face, Table, type CityMark } from './Table';

/** What these terms do with a city, in two or three words, and what a click changes it to. */
export function cityFate(view: PlayerView, c: ClaimView, on: boolean, impose = false): { gain: boolean; text: string; change: string } {
  const held = c.holder !== c.legal, mine = ours(view, held ? c.holder : c.legal);
  if (!held) return on ? { gain: !mine, text: mine ? 'They get it' : 'You get it', change: 'Leave it' } : { gain: mine, text: mine ? 'Stays yours' : 'Stays theirs', change: 'Ask for it' };
  if (mine) return on ? { gain: true, text: 'You keep it', change: 'Give it back' } : { gain: false, text: 'Goes back', change: 'Keep it' };
  return on && !impose ? { gain: false, text: 'They keep it', change: 'Get it back' } : { gain: true, text: 'Comes home', change: 'Let them keep it' };
}

/** Who might turn on a side over these terms, hung under the title in one strip. Each side's whole sentence is its hover. */
export function BacklashNote({ view, sides }: { view: PlayerView; sides: readonly Backlash[] }) {
  if (!sides.length) return null;
  const hot = (b: Backlash) => b.after >= b.target && b.joiners.length > 0, two = sides.length > 1;
  return <div className={`nt-notice nt-backlash${sides.some(hot) ? ' hot' : ''}`}>{sides.map((b) => {
    const mine = b.team === view.team, text = backlashText(view, b);
    return <Tip key={b.team} as="div" content={text}><span className="nt-notice-in" data-testid="settle-backlash"><span className="sr-only">{text}</span>
      <span aria-hidden="true" className="nt-notice-face">{hot(b) ? b.joiners.slice(0, two ? 2 : 4).map((t) => <Face key={t} view={view} team={t} size={26} />) : <Icon name="ui-siege" size={14} />}</span>
      <span aria-hidden="true">{hot(b) && <b>{counted(b.joiners.length, 'neighbour')} may unite against {mine ? 'you' : 'them'}</b>}
        {!(two && hot(b)) && <small>{mine ? 'Your' : 'Their'} conquests {b.before} → {b.after}{hot(b) || two ? '' : b.after < b.target ? `. Neighbours may unite at ${b.target}` : '. No neighbour can reach'}</small>}</span></span></Tip>;
  })}</div>;
}

/** The War's own end, in the title's second line; the whole rule is its hover. */
export function NoDealFact({ view, front, draft }: { view: PlayerView; front: WarFront; draft?: readonly CityId[] }) {
  const last = front.ends_turn ?? front.due_turn, text = noDealText(view, front, draft);
  return <Tip className="nt-fact" content={text}><span data-testid="settle-no-deal"><span className="sr-only">{text}</span>
    <span aria-hidden="true">{front.waits ? 'No deal: the War goes on' : last != null ? `No deal: Peace on turn ${last}` : 'No deal: Peace at 100 weariness'}</span></span></Tip>;
}

export function CityTile({ view, c, fate, owner, small, onToggle, onHot }: { view: PlayerView; c: ClaimView; fate: ReturnType<typeof cityFate>; owner: number; small?: boolean; onToggle?(): void; onHot?(city: CityId | null): void }) {
  const inside = <><span className="nt-tile-art"><CityArt view={view} city={c.city} />{c.points > 1 && c.holder !== c.legal && <span className="nt-tile-mark"><Icon name="capital" size={13} /></span>}</span>
    <span className="nt-tile-text"><b>{c.name}</b><small>{fate.text}</small></span></>;
  const props = { className: `nt-tile${small ? ' small' : ''}`, 'data-testid': `settle-${c.city}`, style: { ['--ec' as string]: playerInk(owner) } };
  const city = view.cities.find((x) => x.id === c.city);
  const tip = <><b>{c.name}</b>{city && <p>{city.population} population</p>}<p>{c.points > 1 && c.holder !== c.legal ? `Original capital: counts as ${c.points} conquests` : `Counts as ${counted(c.points, 'conquest')} for the empire that gains it`}</p></>;
  return <Tip as="div" className="nt-tile-tip" content={tip}>{onToggle
    ? <button type="button" {...props} aria-label={`${c.name}. ${fate.text}. ${fate.change}`} onClick={onToggle}
        onPointerEnter={() => onHot?.(c.city)} onPointerLeave={() => onHot?.(null)} onFocus={() => onHot?.(c.city)} onBlur={() => onHot?.(null)}>{inside}</button>
    : <div {...props}>{inside}</div>}</Tip>;
}

export function PeaceTable({ view, front, offer, asking = false, close }: { view: PlayerView; front: WarFront; offer?: PeaceProposal; /** Opened to ask for a city: that list starts open. */ asking?: boolean; close(): void }) {
  const team = front.enemy;
  const d = useSettlementDraft(view, front, offer);
  const client = useGame((s) => s.client);
  const name = empireTitle(view, team), them = withThe(name), They = upperFirst(them);
  const speaker = settlementSpeaker(view, team);
  const ask = useCallback((cities: CityId[]): SettlementAnswer => {
    if (!speaker) return 'human';
    const says = client?.settlementAnswer?.(view.me, speaker.id, cities);
    return says == null ? 'unknown' : says ? 'yes' : 'no';
  }, [client, view, speaker?.id]);
  const [picking, setPicking] = useState(asking);
  const [hot, setHot] = useState<CityId | null>(null);
  const terms = d.cities.join();
  const refused = d.answer === 'no' && !d.impose && !d.unchanged && !d.blocked;
  const fixes = useMemo(() => (refused ? settlementFixes(d, ask) : []), [refused, terms, ask]);
  const starts = useMemo(() => (d.impose ? [] : quickTreaties(view, d, ask)), [view, terms, ask]);

  const all = [...d.held, ...d.lost, ...d.others];
  const on = (c: ClaimView) => d.cities.includes(c.city);
  // A tile that changes column is a new button: the keyboard stays on that city.
  const moved = useRef<CityId | null>(null);
  const toggle = (c: ClaimView) => { moved.current = c.city; d.toggle(c.city); };
  useLayoutEffect(() => {
    const id = moved.current;
    moved.current = null;
    if (id !== null && (!document.activeElement || document.activeElement === document.body)) document.querySelector<HTMLElement>(`.nt [data-testid="settle-${id}"]`)?.focus({ preventScroll: true });
  }, [terms]);
  const fixed = (c: ClaimView) => d.impose && d.lost.includes(c);
  const rows = all.map((c) => ({ c, fate: cityFate(view, c, on(c), d.impose), owner: cityOwner(view, c, d.cities) }));
  const table = rows.filter(({ c }) => c.holder !== c.legal || on(c));
  const marks = useMemo<CityMark[]>(() => rows.flatMap(({ c, fate, owner }) => {
    const city = view.cities.find((x) => x.id === c.city);
    return city && (c.holder !== c.legal || on(c) || picking) ? [{ city, owner, fate: fate.text, ours: ours(view, owner), change: fate.change, onToggle: fixed(c) ? undefined : () => toggle(c) }] : [];
  }), [view, terms, picking, d.front]);
  const show = useMemo(() => {
    const cities = (cs: ClaimView[]) => cs.flatMap((c) => view.cities.find((x) => x.id === c.city) ?? []);
    const main = cities(table.map((r) => r.c));
    return main.length ? main : cities(d.others.slice(0, 3));
  }, [view, terms]);

  const mine = d.backlash.find((b) => b.team === view.team), theirs = d.backlash.find((b) => b.team !== view.team && b.after >= b.target);
  const verdict = settlementVerdict(d, They), imposing = imposeText(view, front);
  const primary = useRef<HTMLButtonElement>(null);
  useEffect(() => { primary.current?.focus({ preventScroll: true }); }, []);
  const send = () => { if (d.propose()) close(); };
  const facts = [...warFacts(view, team)];
  const column = (gain: boolean) => {
    const list = table.filter((r) => r.fate.gain === gain), small = list.length > 3;
    return <section className="nt-side" aria-label={gain ? 'You get' : `${They} get`}>
      <h3><SideCrest view={view} team={gain ? view.team : team} />{gain ? 'You get' : `${They} get`}</h3>
      <div className={`nt-tiles${small ? ' many' : ''}`}>
        {list.map(({ c, fate, owner }) => <CityTile key={c.city} view={view} c={c} fate={fate} owner={owner} small={small} onHot={setHot} onToggle={fixed(c) ? undefined : () => toggle(c)} />)}
        {!list.length && <p className="nt-none">{table.length ? 'No city' : 'Peace, and no city changes hands'}</p>}
        {gain && d.others.length > 0 && <button type="button" className={`nt-tile nt-ask${small ? ' small' : ''}`} data-testid="settle-more" aria-expanded={picking} onClick={() => setPicking((p) => !p)}>
          <span className="nt-tile-art">+</span><span className="nt-tile-text"><b>Ask for a city</b></span></button>}
      </div>
    </section>;
  };

  return <Table view={view} team={team} tone="peace" label={`Peace with ${them}`} testId="deal-table" onClose={picking && !asking ? () => setPicking(false) : close}
    title={<>{d.impose ? 'Impose Peace on' : offer ? 'Your counter-offer to' : 'Peace with'} {keepNameTogether(them)}</>}
    facts={<>{facts.map((f) => <span key={f} className="nt-fact">{f}</span>)}<NoDealFact view={view} front={front} draft={d.blocked || d.unchanged || d.impose ? undefined : d.cities} /></>}
    notice={<>{imposing && !d.impose && <p className="nt-notice hot long" data-testid="settle-impose"><Icon name="ui-alert" size={14} />{imposing}</p>}
      <BacklashNote view={view} sides={[mine, theirs].filter((b) => !!b)} /></>}
    scene={{ show, marks, hot, joiners: mine && mine.after >= mine.target ? mine.joiners : undefined }}
    us={<><WearinessStat who="You" w={front.mine} /><ArmyStat view={view} team={view.team} /></>}
    them={<><WearinessStat who={They} w={front.theirs} /><ArmyStat view={view} team={team} /></>}
    over={<>
      {starts.length > 1 && <div className="nt-starts" data-nt-block role="group" aria-label="Quick treaties">{starts.map((t) => <button key={t.label} type="button" aria-pressed={t.on} onClick={() => d.set(t.cities)}
        aria-label={`${t.label}. ${t.answer === 'yes' ? 'They would sign' : t.answer === 'no' ? 'They won’t sign' : ''}. ${counted(t.conquests, 'conquest')}`}>
        {(t.answer === 'yes' || t.answer === 'no') && <Icon name={t.answer === 'yes' ? 'ui-check' : 'ui-cross'} size={11} className={t.answer} />}<span>{t.label}</span><small><Icon name="ui-siege" size={11} />{t.conquests}</small></button>)}</div>}
      {picking && d.others.length > 0 && <Picker view={view} cities={d.others} on={on} toggle={toggle} hot={setHot} done={() => setPicking(false)} />}
    </>}
    tray={<div className="nt-cols" data-testid="settlement-table">
      {column(true)}{column(false)}
      <section className="nt-answer-col" aria-label="Their answer">
        {d.impose ? <Answer view={view} team={team} tone="yes" head="They can’t refuse"><span data-testid="settle-impose">{imposing}</span></Answer>
          : verdict ? <Answer view={view} team={team} tone={verdict.tone === 'muted' ? undefined : verdict.tone} testId="deal-verdict" head={verdict.text}>
            {refused ? fixes[0]?.reason ?? 'They won’t sign any Peace this turn.' : d.answer === 'yes' ? answerWindow(front, them) : undefined}</Answer>
            : d.unchanged && <Answer view={view} team={team} head="This is their offer">Change a city to make a counter-offer.</Answer>}
        {d.blocked && <p className="nt-blocked">{d.blocked}</p>}
        <div className="nt-acts">
          {fixes.map((f, i) => <Act key={f.label} ref={i ? undefined : primary} primary={!i} data-testid="settle-fix" onClick={() => { d.set(f.cities); primary.current?.focus({ preventScroll: true }); }}>{f.label}</Act>)}
          <Act ref={fixes.length ? undefined : primary} primary={!refused} className={`btn nt-act ${refused ? 'nt-link' : 'primary'}`} data-testid="settlement-propose" disabled={!!d.blocked || d.unchanged} onClick={send}>
            {d.impose ? 'Impose Peace' : refused ? 'Offer anyway' : offer ? 'Send counter-offer' : 'Offer Peace'}</Act>
        </div>
        <p className="nt-window" data-testid="deal-window">{d.impose ? !d.blocked && IMPOSE_WHEN : offer && !d.unchanged ? 'Sending a counter-offer ends their offer.' : !d.blocked && !d.unchanged && `Sent when you end the turn.${d.answer === 'human' || d.answer === 'unknown' ? ` ${answerWindow(front, them)}` : ''}`}</p>
      </section>
    </div>} />;
}

/** The cities your army doesn't hold, to ask for one: every one of them, however far off on the map. */
function Picker({ view, cities, on, toggle, hot, done }: { view: PlayerView; cities: ClaimView[]; on(c: ClaimView): boolean; toggle(c: ClaimView): void; hot(city: CityId | null): void; done(): void }) {
  const first = useRef<HTMLDivElement>(null);
  useEffect(() => { first.current?.querySelector('button')?.focus({ preventScroll: true }); }, []);
  return <div ref={first} className="nt-picker" data-nt-block role="group" aria-label="Ask for a city">
    <header><b>Ask for a city</b><span>Your army doesn’t hold these. Each counts as 2 conquests.</span><button type="button" className="btn nt-act" onClick={done}>Done</button></header>
    <div className="nt-tiles many">{cities.map((c) => <button key={c.city} type="button" className="nt-tile small" data-testid={`ask-${c.city}`} aria-pressed={on(c)} style={{ ['--ec' as string]: playerInk(on(c) ? view.me : c.legal) }}
      onClick={() => toggle(c)} onPointerEnter={() => hot(c.city)} onPointerLeave={() => hot(null)}>
      <span className="nt-tile-art"><CityArt view={view} city={c.city} /></span><span className="nt-tile-text"><b>{c.name}</b><small>{on(c) ? 'You ask for it' : 'Theirs'}</small></span></button>)}</div>
  </div>;
}
