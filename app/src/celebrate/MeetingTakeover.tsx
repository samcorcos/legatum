import { showEmpire } from '../map/empireOpen';
import { useEffect, useRef } from 'react';
import { FACTION_INFO } from '../data';
import { relationWith } from '../diplomacy';
import { empireNameOf, knownPlayers } from '../empires';
import { FACTION_SHEETS, sheetPairs } from '../factionSheets';
import { feel, useCombatFx } from '../feel';
import { useGame } from '../store';
import { Crest } from '../brand/ornaments';
import { MedallionRow, PortraitFrame } from '../ui/premium';
import { TreatyEmblem } from '../ui/ringMedallion';
import { useReducedMotion } from '../ui/useReducedMotion';
import { eraArt, worldEra } from './eraArt';
import { GREETING, MEETING_AT_WAR } from './greetings';
import { useMeetingMusic } from './meetingMusic';
import type { Moment } from './moments';
import { asTheirs, showMeetingPlace, whereLine } from './momentActions';

export { asTheirs, showMeetingPlace, whereLine };
import './eraTakeover.css';
import './meeting.css';

/**
 * First contact (Sam's co-op partner, 2026-11-25: "like in Civ, when you first meet a civ, there's an unwrapping"): a
 * full-screen plate in the era takeover's language. A sealed letter breaks open on the current era's painting, their
 * people's portrait and greeting in their own words, what they do well and what it costs them (the faction sheet's own
 * lines), where they are and where you stand. Their people's music plays while it is up (`store.meetingPeople`).
 *
 * `momentsForTurn` makes one held `Moment` with `meeting` set for each empire the viewer's team met this turn (the
 * viewer's `diplomacy.met` grew). `MomentLane` shows it like the era-up: it waits for Return, Esc or its own
 * buttons, never times out and never blocks a teammate. Under reduced motion the letter is already open.
 */
export function MeetingTakeover({ moment, dismiss }: { moment: Moment; dismiss(): void }) {
  const card = moment.meeting;
  const view = useGame((s) => s.views?.[s.seat] ?? null);
  const motionOff = useReducedMotion();
  const animationsOn = useCombatFx((s) => s.enabled);
  const reduced = motionOff || !animationsOn;
  const primary = useRef<HTMLButtonElement>(null);
  const lead = card?.members[0];
  useEffect(() => { primary.current?.focus({ preventScroll: true }); }, [moment.id]);
  // Their people's music while the plate is up; your own returns when it closes without clobbering another active owner.
  useMeetingMusic(lead?.faction);
  if (!view || !card || !lead) return null;
  const info = FACTION_INFO[lead.faction];
  const sheet = FACTION_SHEETS[lead.faction];
  const relation = relationWith(view, card.team)?.state ?? 'Peace';
  const greeting = relation === 'War' ? { line: MEETING_AT_WAR[lead.faction] } : GREETING[lead.faction];
  const name = empireNameOf(card.members.map((m) => view.players.find((p) => p.id === m.id)).filter((p): p is NonNullable<typeof p> => !!p), knownPlayers(view));
  const art = eraArt(worldEra(view));
  // A team of two describes both peoples (UI review of PR 184): each column gives each people its own labelled rows,
  // fewer of them, so the plate still fits at 1000x600.
  const peoples = [...new Set(card.members.map((m) => m.faction))];
  const two = peoples.length > 1;
  const about = peoples.map((f) => {
    const pairs = sheetPairs(f, view.rule_experiments);
    // A row written for the piece's own card stays out only when it leans on that card's header ("Iron Working unlocks it").
    const strengths = pairs.filter((p) => p.strength && p.strengthIcon && !(p.onCard && /\bunlocks it\b/.test(p.strength))).slice(0, two ? 2 : 3);
    const prices = pairs.filter((p) => p.price && p.priceIcon).slice(0, two ? 1 : 2);
    return { faction: f, name: FACTION_INFO[f].name, strengths, prices };
  });
  const them = view.players.filter((p) => p.team === card.team);
  const cities = them.reduce((n, p) => n + p.cities, 0);
  const vp = them.reduce((n, p) => n + p.vp, 0);
  const where = whereLine(card.where);
  const close = () => { feel.select(); dismiss(); showMeetingPlace(card); };
  const diplomacy = () => { feel.select(); dismiss(); useGame.getState().set({ ...(showEmpire(card.team) ? {} : { diplomacyOpen: true, diplomacyTeam: card.team }), reportOpen: false, techOpen: false }); };
  return <div key={moment.id} className={`era-takeover meeting ${reduced ? 'reduced' : ''}`} role="dialog" aria-modal="true" aria-label={`You meet ${name}`}
    data-testid="meeting-takeover" data-people={lead.faction} data-tier={moment.tier}>
    <div className="et-art" aria-hidden="true">
      {art && <img src={art.small} srcSet={`${art.small} 1280w, ${art.large} 1920w`} sizes="100vw" alt="" draggable={false} />}
    </div>
    <div className="et-wash" aria-hidden="true" />
    {!reduced && <div className="mt-seal" aria-hidden="true">
      {(['l', 'r'] as const).map((half) => <span key={half} className={`mt-half ${half}`}><Crest faction={lead.faction} size={132} /></span>)}
    </div>}
    <div className="mt-letter">
      <header className="et-head mt-head">
        <div className="mt-portraits">
          {card.members.map((m) => <PortraitFrame key={m.id} faction={m.faction} className="mt-portrait" crestSize={44} />)}
        </div>
        <div className="mt-title">
          <div className="et-kicker">First contact</div>
          <h2 className="et-title">{name}</h2>
          <p className="mt-identity">“{info.motto}”</p>
          <blockquote className="mt-greeting" data-testid="meeting-greeting">
            {greeting.native && <p className="mt-native">{greeting.native}{greeting.meaning && <span className="mt-meaning"> {greeting.meaning}</span>}</p>}
            <p className="mt-line">{greeting.line}</p>
          </blockquote>
        </div>
      </header>
      <section className="et-changes mt-cols" aria-label={`About ${name}`}>
        <div className="et-col" data-testid="meeting-strengths">
          <h3>What they do well</h3>
          {about.map((a) => <div key={a.faction} className="mt-people" data-people={a.faction}>
            {two && <h4 className="mt-people-name">{a.name}</h4>}
            {a.strengths.map((p, i) => <MedallionRow key={i} icon={p.strengthIcon!} tone="good" sign="Strength">{asTheirs(p.strength!)}</MedallionRow>)}
          </div>)}
        </div>
        <div className="et-col" data-testid="meeting-prices">
          <h3>Where they are weak</h3>
          {about.map((a) => <div key={a.faction} className="mt-people" data-people={a.faction}>
            {two && <h4 className="mt-people-name">{a.name}</h4>}
            {a.prices.map((p, i) => <MedallionRow key={i} icon={p.priceIcon!} tone="bad" sign="Weakness">{asTheirs(p.price!)}</MedallionRow>)}
          </div>)}
          {!two && sheet.counteredBy && <p className="mt-counter"><b>To face them:</b> {sheet.counteredBy}</p>}
        </div>
        <div className="et-col mt-between" data-testid="meeting-between">
          <h3>Between you</h3>
          <p className={`mt-state ${relation.toLowerCase()}`}><TreatyEmblem kind={relation} size={20} />{relation === 'War' ? <b>At War.</b> : relation === 'Alliance' ? <b>In an Alliance.</b> : <><b>At Peace.</b> You can offer them an Alliance.</>}</p>
          {where && <p>{where}</p>}
          <p className="mt-facts"><span>{cities} {cities === 1 ? 'city' : 'cities'}</span><span>{vp} VP</span></p>
        </div>
      </section>
    </div>
    <footer className="et-foot mt-foot">
        <div className="mt-links">
          <button className="btn quiet" onClick={diplomacy}>Diplomacy</button>
        </div>
        <div className="et-buttons">
          <button ref={primary} className="btn primary" data-primary-action onClick={close}>Continue <span className="kbd">Return</span></button>
        </div>
    </footer>
  </div>;
}
