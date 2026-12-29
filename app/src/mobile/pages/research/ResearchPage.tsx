// The Research page (docs/design/phone-native/02-spec.md, section 10): a full-screen page over the map. An era
// scrubber; what is being researched now; every era as a list of technology cards whose state reads without a tap;
// a tapped card opens in place with every benefit and its buttons (opening one changes nothing); the queue in the
// dock with Done, the one filled button once something is queued.
import { Fragment, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { isIndustryMode } from '../../../industry';
import { techName, effectiveTurnLimit } from '../../../data';
import { feel } from '../../../feel';
import { effectiveResearchQueue, researchGoal, setResearchGoal, setResearchQueue } from '../../../orders';
import { firstScienceForecast, researchTitle } from '../../../research';
import { thousands } from '../../../score';
import { isReadOnlyObserver, useGame } from '../../../store';
import type { Faction, PlayerView, TechId } from '../../../types';
import { unlockEntryArt } from '../../../unlockArt';
import { Amount, Amounts } from '../../../ui/Amounts';
import { arrivalText, eraName, eraNumeral, queueSchedule, removeFromQueue, researchCatalog, researchFirst, researchProgress, treatiseNotice, treatisePause, turnsText, unpaidTreatise, withOrderedTreatise } from '../../../ui/eraResearch';
import { BreakdownTable, Icon, Tip, YieldIcon } from '../../../ui/index';
import { techCardLine, techCardUnlocks, type TechCardUnlock } from '../../../ui/techCardUnlocks';
import { arrivalIfStarted, dockLines, eraSections, queueLast, queuedWords, researchNow, type TechCard } from './researchCards';
import './research.css';

/** A painting from a file at least twice its size: 64 px (128 on a dense screen), or 128 (256) for the now card. */
export function Art({ entry, faction, size }: { entry: TechCardUnlock | undefined; faction: Faction; size: number }) {
  const base = size > 48 ? 128 : 64;
  const one = entry ? unlockEntryArt(entry.unlock?.item, entry.label, entry.tech, faction, base) : null;
  const two = entry ? unlockEntryArt(entry.unlock?.item, entry.label, entry.tech, faction, base === 128 ? 256 : 128) : null;
  if (!one) return <span className="m-rp-art m-rp-art-none" style={{ width: size, height: size }}><Icon name={entry?.icon ?? 'milestone-six-techs'} size={Math.round(size / 2)} /></span>;
  return <img className="m-rp-art" src={one} srcSet={`${one} 1x, ${two ?? one} 2x`} alt="" width={size} height={size} draggable={false} />;
}

/** The card's own painting: its first benefit that has one (a wonder leads its card). */
export const lead = (entries: TechCardUnlock[], faction: Faction) => entries.find((e) => unlockEntryArt(e.unlock?.item, e.label, e.tech, faction, 64)) ?? entries[0];

export const PLUS = <svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true"><path d="M12 5v14M5 12h14" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" /></svg>;
export const BACK = <svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true"><path d="M15 5l-7 7 7 7" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" /></svg>;

/** One benefit of an open card: its painting and line. A tap opens its slip only when the slip says more than the row
 *  (a strength, notes, or the full rule), and the slip opens above the row, clear of the card's buttons. */
export function Benefit({ entry, faction }: { entry: TechCardUnlock; faction: Faction }) {
  const line = techCardLine(entry), full = entry.locked ?? entry.label;
  const row = <>
    <Art entry={entry} faction={faction} size={32} />
    <span className="m-rp-ben-t"><Amounts text={line} />{entry.yields.map(([k, v]) => <span key={k} className="m-rp-yield"> <YieldIcon k={k} size={13} />{v > 0 ? `+${v}` : v}</span>)}</span>
  </>;
  if (!entry.strength && !entry.supply && entry.notes.length === 0 && full === line) return <div className="m-rp-ben">{row}</div>;
  return <Tip as="div" placement="top" className="m-rp-ben slip" content={<><b>{full}</b>{entry.supply && <div><Amounts text={entry.supply} /></div>}{entry.strength && <div>Strength {entry.strength}</div>}{entry.notes.length > 0 && <div>{entry.notes.join(' · ')}</div>}</>}>{row}</Tip>;
}

export function ResearchPage() {
  const view = useGame((s) => s.views?.[s.seat]);
  if (!view) return null;
  return <Page view={view} />;
}

function Page({ view }: { view: PlayerView }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const errors = useGame((s) => s.errors[s.seat]) ?? [];
  const readOnly = useGame(isReadOnlyObserver);
  const editOrders = useGame((s) => s.editOrders);
  const [openTech, setOpenTech] = useState<TechId | null>(null);
  const [inView, setInView] = useState<number | null>(null);
  const body = useRef<HTMLDivElement>(null);
  const page = useRef<HTMLElement>(null);
  // Badges already there when the page opens stand still; one that appears after a tap pops in (research.css).
  const opened = useRef(false);
  useEffect(() => { opened.current = true; }, []);
  const r = view.research;
  const faction = view.players.find((p) => p.id === view.me)?.faction ?? 'India';
  const queue = effectiveResearchQueue(orders, r);
  // With nothing queued, a goal fills the queue when the turn ends: the page names it instead of asking.
  const goal = queue.length ? null : researchGoal(orders, r);
  const science = view.economy.science_per_turn.total;
  const lastTurn = effectiveTurnLimit(view.turn_limit);
  // A Treatise ordered this turn takes stored Science before research does, so every date counts it.
  const forecastView = withOrderedTreatise(view, orders, errors);
  const owed = unpaidTreatise(forecastView);
  const schedule = queueSchedule(forecastView.research, queue, science, view.turn, owed);
  const industry = isIndustryMode(view);
  const sections = useMemo(() => eraSections(r, queue, schedule, industry), [r, queue.join(), schedule.map((s) => s.arrivalTurn).join(), industry]); // eslint-disable-line react-hooks/exhaustive-deps
  const catalog = researchCatalog(r);
  const knownCount = catalog.filter((t) => r.known.includes(t.tech)).length;
  const complete = knownCount === catalog.length;
  const locked = view.finished || readOnly;
  const title = researchTitle(view, readOnly);
  const pause = treatisePause(forecastView);
  const close = () => useGame.getState().set({ techOpen: false });
  const editQueue = (techs: TechId[]) => { if (!locked) editOrders((o) => setResearchQueue(o, techs, r), 'queue'); };

  // It opens on what is being researched now, with its era under it; earlier eras are above.
  useLayoutEffect(() => {
    page.current?.focus({ preventScroll: true });
    const el = body.current, now = el?.querySelector<HTMLElement>('[data-now]');
    if (el && now) el.scrollTop = now.offsetTop - 8;
    onScroll();
  }, []); // eslint-disable-line react-hooks/exhaustive-deps
  // An opened card is brought fully into view (its buttons too).
  useEffect(() => {
    if (!openTech) return;
    body.current?.querySelector<HTMLElement>(`.m-tc[data-tech="${openTech}"]`)?.scrollIntoView?.({ block: 'nearest', behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' });
  }, [openTech]);
  const onScroll = () => {
    const el = body.current;
    if (!el) return;
    // The era in view: the last era heading (or the now card, which leads its era) at or above the list's top.
    let at = sections[0]?.era ?? 0;
    for (const s of el.querySelectorAll<HTMLElement>('[data-era-at]')) if (s.offsetTop - el.scrollTop <= 60) at = Number(s.dataset.eraAt);
    setInView(at);
  };
  const jump = (era: number) => {
    const el = body.current;
    const target = era === nowEra ? el?.querySelector<HTMLElement>('[data-now]') : el?.querySelector<HTMLElement>(`[data-era-section="${era}"]`);
    if (el && target) el.scrollTop = target.offsetTop - 8;
    feel.select();
  };
  const show = (tech: TechId) => {
    setOpenTech(tech);
    feel.select();
  };
  const toggle = (tech: TechId) => { if (openTech === tech) setOpenTech(null); else show(tech); };

  const open = openTech ? sections.flatMap((s) => s.cards).find((c) => c.tech === openTech) ?? null : null;
  // Done is the one filled button once something is queued, unless an open card offers Research: that is then the call.
  const cardLeads = !!open && !locked && (open.state === 'available' || open.state === 'locked');
  const doneFilled = (queue.length > 0 || !!goal || complete) && !cardLeads;
  const dock = dockLines(queue, schedule, lastTurn, complete, goal, industry);
  const badge = (n: number) => <i className={`m-tc-qn${opened.current ? ' pop' : ''}`} aria-hidden="true">{n}</i>;
  const now = queue[0];
  const nowCard = now ? sections.flatMap((s) => s.cards).find((c) => c.tech === now) : undefined;
  const nowEntries = now ? techCardUnlocks(r, now, faction, isIndustryMode(view)) : [];
  const nowCost = nowCard?.cost ?? 0;
  const banked = Math.min(researchProgress(forecastView), nowCost);
  const noScience = firstScienceForecast(view, readOnly);
  // The now card sits above the era of what is being researched (your era with nothing queued): the page opens there.
  const nowEra = nowCard?.era ?? sections.find((sec) => sec.era >= r.era)?.era ?? r.era;

  const card = (c: TechCard) => {
    const entries = techCardUnlocks(r, c.tech, faction, isIndustryMode(view));
    const isOpen = openTech === c.tech;
    const known = c.state === 'known';
    // The headline unlock: a unit, building or wonder by name; a rule in its card wording.
    const head = entries[0] ? (entries[0].kind === 'Effect' ? techCardLine(entries[0]) : `unlocks ${entries[0].label}`) : null;
    const line = c.order !== null ? (c.arrival ? arrivalText(c.arrival, lastTurn) : 'No Science yet') : head ?? '';
    const needs = c.needs.length ? c.needs : [];
    return <div key={c.tech} className={`m-tc ${c.state}${isOpen ? ' open' : ''}`} data-tech={c.tech} data-state={c.state}>
      <button type="button" className="m-tc-hd" data-enter-activates aria-expanded={isOpen}
        aria-label={`${c.name}. ${known ? 'Researched' : c.order !== null ? `${queuedWords(c.order)}${c.arrival ? `, ${arrivalText(c.arrival, lastTurn)}` : ''}` : c.state === 'available' ? 'Available' : 'Not yet available'}.`}
        onClick={() => toggle(c.tech)}>
        <Art entry={lead(entries, faction)} faction={faction} size={known ? 28 : 44} />
        {/* Researched is one line; an open card's benefits and forecast say the rest, so its header is the name. */}
        <span className="m-tc-text">
          <b>{c.name}</b>
          {!known && !isOpen && <small><YieldIcon k="science" size={12} /> <span className="m-num">{thousands(c.cost)}</span>{line ? ' · ' : ''}<Amounts text={line} /></small>}
        </span>
        {c.order !== null ? badge(c.order)
          : known ? <span className="m-tc-mark m-pos"><Icon name="ui-check" size={16} /></span>
          : c.state === 'available' && !locked && !isOpen ? <span className="m-tc-mark">{PLUS}</span> : null}
      </button>
      {c.state === 'locked' && !isOpen && (needs.length > 0 || c.older.length > 0) && <p className="m-tc-needs">Needs {needs.length
        ? needs.map((p, i) => <Fragment key={p}>{i > 0 && ', '}<button type="button" className="m-tc-link" onClick={() => { show(p); }}>{nameOf(p)}</button></Fragment>)
        : `${c.older.length} older ${c.older.length === 1 ? 'technology' : 'technologies'}`}</p>}
      {isOpen && openCard(c, entries)}
    </div>;
  };
  const nameOf = (t: TechId) => sections.flatMap((s) => s.cards).find((c) => c.tech === t)?.name ?? t;

  // Called, not mounted: its slips keep their state while the page re-renders.
  function openCard(c: TechCard, entries: TechCardUnlock[]) {
    const solo = c.order === null && c.state !== 'known' ? arrivalIfStarted(forecastView.research, c.tech, science, view.turn, owed) : null;
    const slot = c.order !== null ? schedule[c.order - 1] : undefined;
    const turns = slot ? slot.turns : solo?.turns ?? null;
    const extra = solo?.needs ?? 0;
    // The cost and a count of turns describe this technology alone; a date that counts others (queued ahead of it, or
    // the ones it needs) is a date and says so. A date after the last turn says only that, with no length beside it.
    const arrival = slot?.arrivalTurn ?? solo?.arrival ?? null;
    const facts = c.state === 'known' ? null : <p className="m-tc-facts">
      {c.order !== null && <><b>{queuedWords(c.order)}</b> · </>}
      <YieldIcon k="science" size={13} /> <b className="m-num">{thousands(c.cost)}</b>
      {' · '}{turns === null || arrival === null ? 'No Science yet'
        : arrival > lastTurn ? arrivalText(arrival, lastTurn)
        : c.order === 1 ? `${turnsText(turns)} · ${arrivalText(arrival, lastTurn)}`
        : c.order !== null ? arrivalText(arrival, lastTurn)
        : extra > 0 ? `${arrivalText(arrival, lastTurn)}, counting the ${extra} it needs`
        : `${turnsText(turns)} · ${arrivalText(arrival, lastTurn)} if started now`}
    </p>;
    return <div className="m-tc-body">
      {entries.length ? entries.map((e, i) => <Benefit key={i} entry={e} faction={faction} />) : <p className="m-tc-facts">No new unlocks</p>}
      {c.state === 'locked' && (c.needs.length > 0 || c.older.length > 0) && <p className="m-tc-facts">Needs {[...c.needs.map(nameOf), ...(c.older.length ? [`${c.older.length} older ${c.older.length === 1 ? 'technology' : 'technologies'}`] : [])].join(', ')}</p>}
      {facts}
      {!locked && c.state !== 'known' && <div className="m-tc-acts">
        {c.order === null ? <>
          <button type="button" className="m-btn pri grow" data-research-now={c.tech} onClick={() => { editQueue(researchNow(r, queue, c.tech)); }}>Research</button>
          {queue.length > 0 && <button type="button" className="m-btn grow" data-queue-tech={c.tech} onClick={() => { editQueue(queueLast(r, queue, c.tech)); }}>+ Queue</button>}
        </> : <>
          <button type="button" className="m-btn grow" aria-label={`Remove ${c.name} from the queue`} onClick={() => { editQueue(removeFromQueue(r, queue, c.tech)); }}>Remove</button>
          {c.order > 1 && c.state !== 'locked' && researchCatalog(r).find((t) => t.tech === c.tech)?.researchable
            && <button type="button" className="m-btn grow" data-research-first={c.tech} onClick={() => editQueue(researchFirst(queue, c.tech))}>Research first</button>}
        </>}
      </div>}
    </div>;
  }

  const nowBlock = <div className="m-rp-now" data-now="" data-era-at={nowEra}>
    {now && nowCard ? <button type="button" className="m-rp-now-card" onClick={() => show(now)} aria-label={`Researching now: ${nowCard.name}`}>
      <Art entry={lead(nowEntries, faction)} faction={faction} size={56} />
      <span className="m-tc-text">
        <small>{pause ? 'Paused' : 'Researching now'}</small>
        <b>{nowCard.name}</b>
        <span className="m-rp-meter" role="progressbar" aria-label={`${nowCard.name} research progress`} aria-valuemin={0} aria-valuemax={nowCost} aria-valuenow={banked}><i style={{ width: `${nowCost ? (banked / nowCost) * 100 : 0}%` }} /></span>
        <small>{pause ? (pause.resumes ? `Resumes turn ${pause.resumes}` : `Waits for ${readOnly ? 'the' : 'your'} Treatise`)
          : schedule[0]?.turns == null || schedule[0].arrivalTurn == null ? 'No Science yet' : schedule[0].arrivalTurn > lastTurn ? <b>{arrivalText(schedule[0].arrivalTurn, lastTurn, { capital: true })}</b>
          : <><b>{turnsText(schedule[0].turns)}</b> · {arrivalText(schedule[0].arrivalTurn, lastTurn)}</>}</small>
      </span>
    </button> : <div className="m-rp-now-card empty">
      <span className="m-rp-art m-rp-art-none" style={{ width: 56, height: 56 }}><YieldIcon k="science" size={26} /></span>
      <span className="m-tc-text"><small>{goal ? 'Heading for' : 'Researching now'}</small><b>{goal ? techName(goal, industry) : 'Nothing'}</b><small>{goal ? pause ? `Waits for ${readOnly ? 'the' : 'your'} Treatise` : 'Starts when the turn ends' : locked ? 'Viewing only' : 'Tap a technology to choose'}</small></span>
      {goal && !locked && <button type="button" className="m-btn m-rp-clear" data-testid="clear-goal" onClick={() => {
        editOrders((o) => setResearchGoal(o, null, r), 'queue');
        page.current?.focus({ preventScroll: true });
      }}>Clear goal</button>}
    </div>}
    {pause && <p className="m-rp-note">{treatiseNotice(forecastView, readOnly)}</p>}
    {noScience && <p className="m-rp-note"><Amounts text={noScience} /></p>}
  </div>;

  return (
    <section ref={page} tabIndex={-1} data-keys-pass="" className="m-rp" role="dialog" aria-modal="true" aria-label={title} data-testid="research-page" data-game-overlay="" data-dismissible="research">
      <header className="m-rp-nav">
        <button type="button" className="m-rp-back" aria-label="Close research" onClick={close}>{BACK}</button>
        <h1 className={readOnly ? 'whose' : undefined}>{title}</h1>
        <Tip className="m-rp-side" content={<BreakdownTable b={view.economy.science_per_turn} title="Science per turn" />} summary={`Science ${thousands(science)} a turn; ${knownCount} of ${catalog.length} technologies known`}>
          <YieldIcon k="science" size={14} /><b className={pause ? 'm-rp-struck' : undefined}>{thousands(science)}</b><span className="m-rp-wide"> a turn</span> · {knownCount} of {catalog.length}
        </Tip>
      </header>
      <nav className="m-rp-eras" aria-label="Eras">
        {sections.map((s) => <button key={s.era} type="button" className={`${s.known > 0 ? 'k' : ''}${s.era === r.era ? ' on' : ''}${s.era === inView ? ' seen' : ''}`}
          aria-label={`${eraName(s.era)}${s.era === r.era ? readOnly ? ', current era' : ', your era' : ''}`} aria-current={s.era === r.era ? 'true' : undefined} onClick={() => jump(s.era)}>{eraNumeral(s.era)}</button>)}
      </nav>
      <div className="m-rp-body" ref={body} onScroll={onScroll}>
        {complete && <Conversion view={view} locked={locked} watching={readOnly} />}
        {sections.map((s) => <Fragment key={s.era}>
          {s.era === nowEra && !complete && nowBlock}
          <section className="m-rp-era" data-era-section={s.era} data-era-at={s.era} aria-label={`${eraName(s.era)} technologies`}>
            <h2>{s.title} <small>{s.known} of {s.total} known</small></h2>
            {s.cards.map(card)}
          </section>
        </Fragment>)}
      </div>
      <footer className="m-rp-dock">
        <span className="m-rp-q"><b>{dock.head}</b><small>{dock.names}</small></span>
        <button type="button" className={`m-btn${doneFilled ? ' pri' : ''}`} data-testid="research-done" onClick={close}>Done</button>
      </footer>
    </section>
  );
}

/** Every technology known: half of Science becomes Gold, Food or Production, chosen each turn. Someone who can't
 *  choose reads what it becomes. */
function Conversion({ view, locked, watching }: { view: PlayerView; locked: boolean; watching: boolean }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const editOrders = useGame((s) => s.editOrders);
  const science = view.economy.science_per_turn.total;
  const last = orders.findLast((o) => o.type === 'SetScienceConversion');
  const conversion = last?.type === 'SetScienceConversion' ? last.to : view.research.science_conversion ?? 'Gold';
  const local = view.economy.science_per_turn.parts.filter(([label]) => view.cities.some((c) => c.owner === view.me && c.name === label))
    .reduce((sum, [, amount]) => sum + Math.floor(amount / 2), 0);
  const gain = (to: 'Gold' | 'Food' | 'Production', sign: '+' | '' = '+') => <Amount sign={sign} n={thousands(to === 'Gold' ? Math.floor(science / 2) : local)} unit={to} />;
  const choose = (to: 'Gold' | 'Food' | 'Production') => {
    editOrders((current) => [...current.filter((o) => o.type !== 'SetScienceConversion'), { type: 'SetScienceConversion', to }], 'queue');
  };
  return <section className="m-rp-era" aria-label="After the last technology">
    <h2>After the last technology</h2>
    {locked ? <p className="m-rp-note">Half {watching ? 'the' : 'your'} Science becomes {gain(conversion, '')} a turn.</p> : <>
      <p className="m-rp-note">Half your Science now becomes Gold, Food or Production. You can change it every turn.</p>
      <div className="m-seg" role="group" aria-label="What half your Science becomes">
        {(['Gold', 'Food', 'Production'] as const).map((to) => <button key={to} type="button" className={conversion === to ? 'on' : ''} aria-pressed={conversion === to} onClick={() => choose(to)}>{gain(to)}</button>)}
      </div>
    </>}
  </section>;
}
