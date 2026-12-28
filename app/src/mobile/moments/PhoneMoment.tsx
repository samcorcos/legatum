// The held moments a phone draws as plates (docs/design/phone-native/02-spec.md, section 12): world and natural
// wonders, the era-up and the Age's score check, first contact, a first unit and a veteran's name. The moment lane
// (celebrate/MomentLane.tsx) still owns the queue, the keys and the timing; this only draws the card it hands over.
// Every plate is closed by its own controls (a held card), except a natural wonder with nothing to claim, which a tap
// on its painting also closes.
import { openMissions } from '../../missions/state';
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { ageCards } from '../../ageCards';
import { deedStory } from '../../battleRecord';
import { CrestMedallion, largePortraitUrl, leaderPortraitUrl } from '../../brand/ornaments';
import { activateEraUp, activateUnlock, asTheirs, chooseResearch, momentPrimary, showMeetingPlace, showNamedUnit, whereLine } from '../../celebrate/momentActions';
import { momentPicture, vignetteFor } from '../../celebrate/momentArt';
import { markRaidFilmSeen, useRaidFilm } from '../../celebrate/raidFilmModel';
import type { UnlockTile } from '../../celebrate/unlockCard';
import { worldEra } from '../../celebrate/eraArt';
import { eraCinematic, eraFilmPlayed, markEraFilmPlayed } from '../../celebrate/eraCinematic';
import { useFilmScope } from '../../celebrate/filmScope';
import type { EraUpCard } from '../../celebrate/eraUp';
import { ERA_FILM_KICKER, filmCaption } from '../../celebrate/filmCaption';
import { filmUrl } from '../../celebrate/filmManifest';
import { GREETING } from '../../celebrate/greetings';
import { treatyUpkeep, type Moment } from '../../celebrate/moments';
import type { NamingCard } from '../../celebrate/naming';
import type { ScoreCheckCard } from '../../celebrate/scoreCheckCards';
import { unitIntroCopy, unitScene, unitSceneCaption, type UnitIntroCard } from '../../celebrate/unitIntroModel';
import { renameUnit } from '../../commands';
import { ageName, costInFactionYield, costYield, FACTION_INFO, itemName } from '../../data';
import { relationWith } from '../../diplomacy';
import { empireNameOf } from '../../empires';
import { FACTION_SHEETS } from '../../factionSheets';
import { feel } from '../../feel';
import { cleanUnitName, unitNameDraftOk, unitNameFits } from '../../promotionChoices';
import { resourceArtUrl } from '../../icons';
import { useGame } from '../../store';
import { playerColor } from '../../theme';
import type { Faction, PlayerView, UnitKind } from '../../types';
import { unitMiniatureUrl, unitPanelUrl } from '../../unitArt';
import { HOLD_TURNS } from '../../victoryHold';
import { buildingArtSlug, itemArtUrl, slugUrl, unlockEntryArt } from '../../unlockArt';
import { worldWonderHistory } from '../../wonderHistory';
import { WONDER_INFO } from '../../wonders';
import { missionPainting } from '../../missions/catalog';
import { PrizeRow } from '../../missions/MissionCard';
import { MissionArt } from '../../missions/parts';
import { useAgePay } from '../../ui/ageCard/payDialog';
import { useAdvisor } from '../../ui/advisorModel';
import { useGuide } from '../../ui/guideState';
import { Amounts } from '../../ui/Amounts';
import { Icon } from '../../ui/index';
import { Cinematic, keepNameTogether } from '../shared';
import { RecordTally } from '../../ui/TallyMarks';
import { eraPic, Plate, PlateButton, PlateFilm, PlateLink, type Pic } from './Plate';
import { eraBrings, eraProgress, eraTitle, naturalWonderLines, unitLines, vpBoxes, wonderKicker } from './plateText';
import './moments.css';

export interface PhoneMomentProps { card: Moment; dismiss(): void; onFilmDone?(): void; reduced: boolean; /** Cards folded into the turn report, and the way there. */ more?: { count: number; open(): void } }

export { eraPic };
/** The world as the viewer sees it now (0-based): its own era, or the latest Age when the world is further on. */
const myEra = (view: PlayerView | null) => worldEra(view);
/** A unit's miniature standing on the plate: the 256 px file, the 512 px panel on a dense screen. */
const unitPic = (kind: UnitKind, faction?: Faction): (Pic & { kind: 'unit' }) | null => {
  const mini = unitMiniatureUrl(kind, faction);
  return mini ? { src: mini, x2: unitPanelUrl(kind, faction), kind: 'unit' } : null;
};

export default function PhoneMoment({ card, dismiss, onFilmDone, reduced, more }: PhoneMomentProps) {
  if (card.raid) return <RaidPlate key={card.id} card={card} dismiss={dismiss} onFilmDone={onFilmDone} />;
  if (card.unlock) return <UnlockPlate key={card.id} moment={card} dismiss={dismiss} reduced={reduced} />;
  if (card.vp && !card.wonder) return <VpPlate key={card.id} moment={card} dismiss={dismiss} reduced={reduced} />;
  if (card.chapter) return <ChapterPlate key={card.id} card={card} dismiss={dismiss} reduced={reduced} />;
  if (card.scoreCheck) return <AgePlate key={card.id} card={card.scoreCheck} dismiss={dismiss} reduced={reduced} />;
  if (card.eraUp) return <EraPlate key={card.id} card={card.eraUp} dismiss={dismiss} reduced={reduced} />;
  if (card.meeting) return <ContactPlate key={card.id} moment={card} dismiss={dismiss} reduced={reduced} />;
  if (card.unitIntro) return <UnitPlate key={card.id} card={card.unitIntro} dismiss={dismiss} reduced={reduced} />;
  if (card.naming) return <NamingPlate key={card.id} card={card.naming} dismiss={dismiss} reduced={reduced} />;
  if (card.wonder || card.naturalWonder || card.eliminated) return <RevealPlate key={card.id} card={card} dismiss={dismiss} reduced={reduced} />;
  return <MomentStrip key={card.id} card={card} dismiss={dismiss} more={more} />;
}

/**
 * A timed moment (a city founded, a treaty signed, a camp cleared, a city grown): one strip in the shell's notices column,
 * its picture, the title and what it gave, for a few seconds (the lane's timing). Never a card over the map: a tap on it
 * takes its one action (the place it happened, or the city that must choose), × puts it away, and the turn report keeps
 * every line.
 */
function MomentStrip({ card, dismiss, more }: { card: Moment; dismiss(): void; more?: PhoneMomentProps['more'] }) {
  const primary = momentPrimary(card);
  const view = useGame((s) => s.views?.[s.seat] ?? null);
  const picture = momentPicture(card);
  const vignette = vignetteFor(card);
  // Who it is about, when it has no painting: their leader for a treaty or a fallen empire, else your crest.
  const people = card.treaty?.theirs.faction ?? card.frame ?? null;
  const portrait = people ? leaderPortraitUrl(people, true) : null;
  // A treaty's terms (its deal Gold and the upkeep that starts now) are what the strip says; both and the effect would be cut at 320 px.
  const terms = [card.treaty?.gold?.text, card.treaty?.upkeep ? treatyUpkeep(card.treaty) : null].filter(Boolean).join('. ');
  const detail = card.keepDetails ? card.details[0] : null;
  const effectSentence = card.effect.endsWith('.') ? card.effect : `${card.effect}.`;
  const line = card.gains?.length ? card.gains.map((g) => g.text).join(' · ') : terms || (detail ? `${effectSentence} ${detail}` : card.effect);
  const go = () => {
    feel.select();
    const s = useGame.getState();
    // The place wins over a turn report that is due: its sheet would cover the map.
    if (card.at && card.choose === undefined) { s.set({ reportOpen: false }); s.jumpTo(card.at, true); } else primary.act();
    dismiss();
  };
  // Under a title too long to share its row the count wraps onto a row of its own: its target then grows downward only,
  // never over the title (whose tap shows the place). Measured, since CSS cannot tell a wrapped flex item.
  const head = useRef<HTMLSpanElement>(null);
  const [wrapped, setWrapped] = useState(false);
  useLayoutEffect(() => {
    const el = head.current;
    const link = el?.querySelector<HTMLElement>('.m-ms-more');
    const title = el?.querySelector<HTMLElement>('b');
    if (!el || !link || !title) { setWrapped(false); return; }
    const measure = () => setWrapped(link.offsetTop >= title.offsetTop + title.offsetHeight - 2);
    measure();
    const seen = new ResizeObserver(measure);
    seen.observe(el);
    return () => seen.disconnect();
  }, [card.id, more?.count]);
  const strip = <div className={`m-fl m-note plate m-moment-strip${card.loss ? ' loss' : ''}${detail ? ' keep-details' : ''}`} data-testid="moment-strip" data-tier={card.tier} data-moment-lane>
    {/* The whole strip is one tap (the go button lies under its words); the count of cards behind it is a quiet link on
        the title row, so it never adds a row of its own to a one-line strip. */}
    <button type="button" className="m-ms-go" onClick={go} aria-label={`${card.title}. ${line}${primary.label === 'Continue' ? '' : `. ${primary.label}`}`} />
    <span className="m-ms-body">
      {vignette ? <img className="m-ms-art" src={vignette} alt="" width={40} height={40} draggable={false} />
        : picture ? <img className="m-ms-art" src={picture} alt="" width={40} height={40} draggable={false} />
        : portrait ? <img className="m-ms-art round" src={portrait} alt="" width={40} height={40} draggable={false} />
        : card.goalMark ? <span className="m-ms-art seal"><Icon name={card.goalMark} size={22} /></span>
        : <span className="m-ms-art seal"><CrestMedallion faction={card.faction} color={playerColor(card.owner)} size={32} /></span>}
      <span className="m-ms-text">
        <span className="m-ms-head" ref={head}>
          <b aria-hidden="true">{card.title}</b>
          {more && more.count > 0 && <button type="button" className="m-ms-more" data-testid="moment-more" data-wrapped={wrapped || undefined} onClick={() => { feel.select(); more.open(); }} aria-label={`See ${more.count} more in the turn report`}>{more.count} more</button>}
        </span>
        <small className={card.loss && !detail ? 'm-neg' : undefined} aria-hidden="true">
          {card.loss && detail ? <><span className="m-neg"><Amounts text={keepNameTogether(effectSentence)} /></span> <Amounts text={keepNameTogether(detail)} /></>
            : <Amounts text={keepNameTogether(line)} />}
        </small>
      </span>
    </span>
    <button type="button" className="m-x m-note-x" aria-label="Dismiss" onClick={() => { feel.select(); dismiss(); }}><Icon name="ui-cross" size={14} /></button>
    {view && card.partner && <span className="sr-only">From your ally</span>}
  </div>;
  // One column of lines over the map (shell/Notices.tsx, placed by MobileShell's --m-note-bottom): the strip joins it.
  const notes = document.querySelector<HTMLElement>('.m-shell [data-testid="phone-notices"]');
  return notes ? createPortal(strip, notes) : strip;
}

/** A painted tile for an unlock row: the resource's painting, else the item's. */
const tileArt = (t: UnlockTile, size: 64 | 128) => t.icon.startsWith('resource-') ? resourceArtUrl(t.icon.slice('resource-'.length), size === 64 ? 64 : 128) : unlockEntryArt(t.item, t.name, t.tech, t.faction, size);

/**
 * A technology you finished (legatum-ui: Civ 6's "you unlocked something"): the era's painting with the first unlock
 * standing on it, the technology's name, what it unlocks as up to three rows (a painting, the name, its price or what
 * it does) and a count of the rest, what research carries on with, then `Later` and the one primary: show the first
 * unlock in the city that can build it, or choose research when none is set, or Continue.
 */
function UnlockPlate({ moment, dismiss, reduced }: { moment: Moment; dismiss(): void; reduced: boolean }) {
  const view = useGame((s) => s.views?.[s.seat] ?? null);
  const card = moment.unlock!;
  const items = card.tiles.filter((t) => t.item && t.kind !== 'Effect');
  const lead = items[0];
  const figure = lead ? tileArt(lead, 128) : null;
  const rows = card.tiles.slice(0, 3);
  const rest = card.tiles.length - rows.length;
  const label = card.primary === 'show' && card.show ? `Show ${card.show.itemName}` : card.primary === 'research' ? 'Choose research' : 'Continue';
  const go = () => { feel.select(); dismiss(); activateUnlock(card); };
  return <Plate testId="unlock-plate" label={`${moment.title}: technology discovered`} reduced={reduced} className="unlock" art={eraPic(myEra(view))}
    figure={figure ? { src: figure, kind: lead!.kind === 'Unit' ? 'unit' : 'building' } : null}
    kicker={card.kicker} title={moment.title}
    actions={<>
      {card.primary !== 'continue' && <PlateLink testId="unlock-later" onClick={() => { feel.select(); dismiss(); }}>Later</PlateLink>}
      {card.chooseNext && card.primary === 'show' && <PlateLink testId="unlock-research" onClick={() => { feel.select(); dismiss(); chooseResearch(); }}>Research</PlateLink>}
      <PlateButton testId="unlock-go" onClick={go}>{label}</PlateButton>
    </>}>
    <ul className="m-plate-unlocks" aria-label="Unlocks" data-testid="unlock-rows">
      {rows.map((t, i) => {
        const art = tileArt(t, 64);
        const sub = t.kind === 'Effect' ? null : t.locked ?? (t.cost !== null ? `${costInFactionYield(t.faction, t.cost)} ${costYield(t.faction)}${t.turns !== null && t.inCity ? ` · ${t.turns} ${t.turns === 1 ? 'turn' : 'turns'} in ${t.inCity}` : ''}` : t.sentence);
        return <li key={`${t.key ?? t.name}-${i}`}>
          {art ? <img src={art} alt="" width={32} height={32} draggable={false} /> : <span className="m-pu-icon"><Icon name={t.icon} size={18} /></span>}
          <span><b><Amounts text={t.name} /></b>{sub && <small><Amounts text={sub} /></small>}</span>
        </li>;
      })}
    </ul>
    {rest > 0 && <p className="m-plate-lines one">And {rest} more in Research.</p>}
    {card.next ? <p className="m-plate-lines one" data-testid="unlock-next">Research continues: <b>{card.next.name}</b>{card.next.turns !== null && ` · ${card.next.turns} ${card.next.turns === 1 ? 'turn' : 'turns'}`}</p>
      : card.chooseNext && <p className="m-plate-lines one warn" data-testid="unlock-choose-next">No research is set.</p>}
  </Plate>;
}

/**
 * A victory point your team scored (the desktop VP takeover): what scored, `+1`, where the team now stands as the
 * target's boxes with the new points filled and ringed (so the filled boxes always count the VP), how it was earned and whether it can be lost, and the next point within
 * reach. Held: only Continue closes it.
 */
function VpPlate({ moment, dismiss, reduced }: { moment: Moment; dismiss(): void; reduced: boolean }) {
  const view = useGame((s) => s.views?.[s.seat] ?? null);
  const card = moment.vp!;
  const painting = card.mission && missionPainting(card.mission.faction, card.mission.text.chapter, card.mission.text.route);
  const boxes = Array.from({ length: Math.max(card.target, card.total) }, (_, i) => (i < card.total - card.amount ? 'kept' : i < card.total ? 'won' : 'open'));
  return <Plate testId="vp-plate" label={`VP scored: +${card.amount}. ${card.how} ${card.total} of ${card.target}.`} reduced={reduced} className="scored" art={painting ? { src: painting } : eraPic(myEra(view))}
    kicker={`VP scored${card.teammate ? ` · ${card.teammate}` : ''}`} title={card.name}
    actions={<PlateButton testId="vp-continue" onClick={() => { feel.select(); dismiss(); }}>Continue</PlateButton>}>
    <p className="m-vp-count" data-testid="vp-count"><b className="m-pos">+{card.amount} VP</b><span>{card.scoreVp ? `+${card.scoreVp} score` : `${card.total} of ${card.target} to win`}</span></p>
    <div className="m-vp-boxes" role="img" aria-label={`${card.total} of ${card.target} VP`}>
      {boxes.map((b, i) => <span key={i} className={`m-vp-box ${b}`} style={{ ['--i' as string]: i }} />)}
    </div>
    {card.mission?.prize && <PrizeRow prize={card.mission.prize} faction={card.mission.faction} />}
    {card.mission && <p className="m-plate-history" data-testid="vp-mission">{card.mission.text.history}</p>}
    <ul className="m-plate-rows">
      <li data-testid="vp-how">{card.how}</li>
      {card.keep && <li>{card.keep}</li>}
    </ul>
    {card.hold && <p className="m-plate-lines one warn" role="alert">{card.hold}</p>}
    {card.next && <div className="m-age-card" data-testid="vp-next">
      <Icon name="vp" size={24} />
      <p><b>Next: {card.next.title}</b><small>{[card.next.eyebrow, card.next.status || card.next.rule].filter(Boolean).join(' · ')}</small></p>
      <b className="m-age-vp">{card.next.worth}</b>
    </div>}
  </Plate>;
}

/** An Age brought two missions of your tree, and the way to them. */
function ChapterPlate({ card, dismiss, reduced }: { card: Moment; dismiss(): void; reduced: boolean }) {
  const c = card.chapter!;
  return <Plate testId="chapter-plate" label={`${card.kicker}. ${card.effect}`} reduced={reduced} art={eraPic(c.missions[0]!.age - 1)} kicker={card.kicker} title="Two new missions"
    actions={<>
      <PlateLink testId="chapter-later" onClick={() => { feel.select(); dismiss(); }}>Continue</PlateLink>
      <PlateButton testId="chapter-go" onClick={() => { feel.select(); openMissions(); dismiss(); }}>See your missions</PlateButton>
    </>}>
    {c.win && <p className="m-plate-lines one"><b>{c.win}</b></p>}
    <ul className="m-plate-missions">{c.missions.map((m) => <li key={m.route}><MissionArt faction={c.faction} text={m} eager seal={28} /><span><b>{m.name}</b><small>{m.vp} VP + {m.prize.name}</small></span></li>)}</ul>
    <p className="m-plate-lines one">{c.rule}</p>
  </Plate>;
}

/**
 * The first barbarian raid on one of your cities: its film, once per game, letterboxed through the shared player, after
 * the loot has played on the map; then the city's own strip says what was lost. None under reduced motion or with Map
 * animations off (the lane leaves the film out then).
 */
function RaidPlate({ card, dismiss, onFilmDone }: { card: Moment; dismiss(): void; onFilmDone?(): void }) {
  const filmScope = useFilmScope();
  const { src, phase, finish } = useRaidFilm(dismiss, onFilmDone);
  if (!src || phase === 'done') return null;
  if (phase === 'waiting-combat') {
    return <span className="sr-only" data-testid="raid-film-waiting" data-raid-phase="waiting-combat" />;
  }
  return <div className="moment-film" data-game-overlay="film" role="dialog" aria-modal="true" aria-label={card.title} data-raid-phase="playing">
    <Cinematic src={src} title={card.title} kicker={card.kicker} testId="raid-film" started={() => markRaidFilmSeen(filmScope, card.owner)} done={finish} />
  </div>;
}

/**
 * A wonder's reveal (spec section 12, `wonder`): the film first, then the painting, a kicker with the city and the VP,
 * the name, and its history in three lines with Read more opening the rest in place (legatum-ui: a world wonder's
 * reveal keeps readable historical context, with Continue immediately available and primary). A natural wonder
 * gives its reward and bonus instead.
 */
export function RevealPlate({ card, dismiss, reduced }: PhoneMomentProps) {
  const view = useGame((s) => s.views?.[s.seat] ?? null);
  const [more, setMore] = useState(false);
  const world = card.wonder;
  const history = world ? worldWonderHistory(world) : undefined;
  // A wonder's piece has no file over 256 px: drawn at 128 px at most, sharp on a dense screen.
  const pieceAt = (size: 128 | 256) => world ? slugUrl(buildingArtSlug(world, card.faction), size) ?? slugUrl(buildingArtSlug(world), size) : null;
  const building = pieceAt(128);
  const film = reduced ? null : world ? filmUrl(`wonders/${world}`) : card.naturalWonder ? filmUrl(`natural-wonders/${WONDER_INFO[card.naturalWonder].slug}`) : card.eliminated ? filmUrl(`fall/${card.eliminated.toLowerCase()}`) : null;
  const go = () => { feel.select(); momentPrimary(card).act(); dismiss(); };
  const portrait = card.eliminated && leaderPortraitUrl(card.eliminated);
  return <PlateFilm id={card} url={film} {...filmCaption(card)} scene={card.eliminated ? { onContinue: () => { feel.select(); dismiss(); } } : undefined} testId="moment-film">
    <Plate testId="reveal-plate" label={card.title} reduced={reduced} className={world ? 'world' : card.eliminated ? 'fallen' : 'natural'}
      art={world || card.eliminated ? eraPic(myEra(view)) : card.art ? { src: card.art } : null}
      figure={building ? { src: building, x2: pieceAt(256), kind: 'building' } : portrait ? { src: portrait, x2: largePortraitUrl(card.eliminated!), kind: 'portrait' } : null}
      kicker={world ? wonderKicker(card) : card.kicker} title={card.title}
      onBackdrop={card.noReward ? () => { feel.select(); dismiss(); } : undefined}
      actions={<>
        {history && !more && <PlateLink testId="wonder-read-more" onClick={() => setMore(true)}>Read more</PlateLink>}
        <PlateButton testId="reveal-continue" onClick={go}>{momentPrimary(card).label}</PlateButton>
      </>}>
      {world ? <div className={`m-plate-text${more ? ' open' : ''}`} data-wonder-history data-testid="wonder-history">
        {history ? <>
          {/* Opened, where and when comes first: on a small screen the scroll then never hides it. */}
          {more && <p className="m-plate-src">{history.place} · {history.period} · {history.sources.map((s, i) => <span key={s.url}>{i > 0 && ', '}<a href={s.url} target="_blank" rel="noreferrer">{s.label}</a></span>)}</p>}
          <p className="m-plate-lines">{history.summary}</p>
        </> : <p className="m-plate-lines">{card.effect}</p>}
      </div>
        : <ul className="m-plate-rows">{(card.eliminated ? [card.effect, ...card.details] : naturalWonderLines(card)).map((line, i) => <li key={line} className={i === 0 && !card.noReward ? 'gain' : undefined}>{line}</li>)}</ul>}
    </Plate>
  </PlateFilm>;
}

/** The era-up (spec section 12): the era's painting and film, what it brings in one line, how far the next era is. */
function EraPlate({ card, dismiss, reduced }: { card: EraUpCard; dismiss(): void; reduced: boolean }) {
  const filmScope = useFilmScope();
  const [fresh] = useState(() => !eraFilmPlayed(card.era, filmScope));
  const film = reduced || !fresh ? null : eraCinematic(card.era);
  const brings = eraBrings(card);
  const pieces = card.brings.map((b) => ({ key: b.key, url: itemArtUrl(b.item, b.faction, 64), x2: itemArtUrl(b.item, b.faction, 128) })).filter((b) => b.url).slice(0, 5);
  const research = card.primary === 'research';
  return <PlateFilm id={card} url={film} kicker={ERA_FILM_KICKER} title={eraTitle(card.eraName)} testId="era-cinematic" onStart={() => markEraFilmPlayed(card.era, filmScope)}>
    <Plate testId="era-plate" label={`${eraTitle(card.eraName)} begins`} reduced={reduced} art={eraPic(card.era)}
      kicker={card.first ? `Era ${card.numeral} · you are the first into it` : `Era ${card.numeral}`} title={eraTitle(card.eraName)}
      actions={<>
        {research && <PlateLink onClick={() => { feel.select(); dismiss(); }}>Later</PlateLink>}
        <PlateButton testId="era-continue" onClick={() => { feel.select(); dismiss(); activateEraUp(card); }}>{research ? 'Choose research' : 'Continue'}</PlateButton>
      </>}>
      {pieces.length > 0 && <div className="m-plate-pieces" aria-hidden="true">{pieces.map((p) => <img key={p.key} src={p.url!} srcSet={p.x2 && p.x2 !== p.url ? `${p.url} 1x, ${p.x2} 2x` : undefined} alt="" width={40} height={40} loading="eager" draggable={false} />)}</div>}
      <ul className="m-plate-rows">
        {brings && <li>{brings}</li>}
        <li>Your cities are rebuilt in the new style.</li>
        <li>{eraProgress(card)}{research && <span className="sr-only"> No research is set.</span>}</li>
      </ul>
    </Plate>
  </PlateFilm>;
}

/** The capital star the map draws, always filled (the desktop score sheet's mark). */
const StarGlyph = () => <svg width={12} height={12} viewBox="-6 -6 12 12" aria-hidden="true"><path d="M0 -5.4L1.6 -1.6L5.4 0L1.6 1.6L0 5.4L-1.6 1.6L-5.4 0L-1.6 -1.6Z" fill="currentColor" /></svg>;

/** The advisor's score-sheet note shows on this many score checks (the desktop check counts the same lessons). */
const SCORE_HELP = ['scoreHelp1', 'scoreHelp2'];

/**
 * A new Age's score check (spec section 12, `age`): the Age's painting and name, your VP as the target's boxes with the
 * new card outlined, where you stand, the Age card as one row, then Pay the price when it can be paid now. The boxes
 * stamp in on opening (none under reduced motion or with animations off); it fits whole at 320x568.
 */
function AgePlate({ card, dismiss, reduced }: { card: ScoreCheckCard; dismiss(): void; reduced: boolean }) {
  const view = useGame((s) => s.views?.[s.seat] ?? null);
  const orders = useGame((s) => s.orders[s.seat]);
  const errors = useGame((s) => s.errors[s.seat]);
  const coached = useAdvisor((s) => (s.enabled ? SCORE_HELP.filter((id) => !s.seen.includes(id))[0] ?? null : null));
  const [coach] = useState(coached);
  const markSeen = useAdvisor((s) => s.markSeen);
  useEffect(() => { if (coach) markSeen(coach); }, [coach, markSeen]);
  const fresh = card.board.fresh;
  // Pay the price only for a card that can be paid now: the plate the race and the ledger open (`AgePayDialog`).
  const payable = !!view && !!fresh && !fresh.paid && !card.replay
    && ageCards(view, orders ?? [], errors ?? []).some((c) => c.era === fresh.era && c.paid && c.status === 'ready');
  const boxes = vpBoxes(card);
  // A card never expires but its price can rise with each Age: the old price is shown crossed out (the Guide says so).
  const risen = card.board.unpaid.find((c) => c.was);
  const rises = card.board.unpaid.filter((c) => c.was).length;
  const vp = card.track.flatMap((s) => s.pieces).find((p) => p.isMine)?.vp ?? 0;
  const close = () => { feel.select(); dismiss(); };
  // The first press anywhere on the check finishes its tally, as on a computer (the press still reaches a button).
  const [skipped, setSkipped] = useState(false);
  return <Plate testId="score-check" label={`Score check: the ${ageName(card.name)} begins`} reduced={reduced || skipped} onPress={skipped ? undefined : () => setSkipped(true)} className="age" art={eraPic(card.era - 1)}
    kicker={card.replay ? `The score now · turn ${card.turn}` : `Age ${card.numeral} · turn ${card.turn}`} title={`The ${ageName(card.name)}`}
    actions={payable ? <>
      <PlateLink testId="age-not-now" onClick={close}>Not now</PlateLink>
      <PlateButton testId="age-pay" onClick={() => { feel.select(); dismiss(); useAgePay.getState().open(fresh!.era); }}>Pay the price</PlateButton>
    </> : <PlateButton testId="age-continue" onClick={close}>Continue</PlateButton>}>
    <div className="m-vp-boxes" role="img" aria-label={`You hold ${vp} of ${card.target} VP`} data-testid="score-boxes">
      {boxes.map((b, i) => <span key={i} className={`m-vp-box ${b.state}`} title={b.title} style={{ ['--i' as string]: i, flexGrow: b.span }}>
        {b.state !== 'open' && (b.face.star ? <StarGlyph /> : b.face.icon ? <Icon name={b.face.icon} size={14} /> : b.face.mark)}
      </span>)}
    </div>
    <p className="m-plate-lines one" data-testid="score-standing">{card.standing} {card.leader}</p>
    {card.hold && <p className="m-plate-lines one warn" role="alert">{card.hold}</p>}
    {fresh && <div className={`m-age-card${fresh.paid ? ' paid' : ''}`} data-testid="age-new-card">
      <Icon name="vp" size={24} />
      <p><b>Age card: {fresh.name}</b><small>{fresh.paid ? 'Paid. Yours for good.' : `${fresh.rule} ${fresh.status}.`}</small></p>
      <b className="m-age-vp">+{fresh.vp} VP</b>
    </div>}
    {risen && <p className="m-plate-lines one" data-testid="age-risen">{rises > 1 ? 'Older cards cost more now' : 'An older card costs more now'}: <b>{risen.name}</b> <span className="sr-only">was </span><s>{risen.was}</s> <span className="sr-only">now </span>{risen.price}{rises > 1 ? `, and ${rises - 1} more` : ''}.</p>}
    {coach ? <div className="m-plate-coach" data-testid="score-coach" aria-label="Advisor">
      <b>How to win</b>
      {card.scoreVp
        ? <span>Each VP adds <b>{card.scoreVp}</b> to your score. Each box is 1 VP; filled ones are yours.{fresh && !fresh.paid ? ' Pay the Age card to score it.' : ''}</span>
        : <span>Hold <b>{card.target} VP</b> for <b>{HOLD_TURNS} turns</b>. Each box is 1 VP; filled ones are yours.{fresh && !fresh.paid ? ' Pay the Age card to score it.' : ''}</span>}
    </div> : card.scoreVp ? <p className="m-plate-lines one">Each VP adds <b>{card.scoreVp}</b> to your score.</p>
      : <p className="m-plate-lines one">Hold <b>{card.target} VP</b> for <b>{HOLD_TURNS} turns</b> to win.</p>}
  </Plate>;
}

/**
 * First contact (spec section 12): their leader's portrait over the era's painting, the empire's name, their greeting in
 * their own words, one strength and one weakness turned to the third person, and where they are. Their music plays
 * while it is up. Continue shows where you met; Diplomacy is the quiet way to their page.
 */
function ContactPlate({ moment, dismiss, reduced }: { moment: Moment; dismiss(): void; reduced: boolean }) {
  const meeting = moment.meeting!;
  const view = useGame((s) => s.views?.[s.seat] ?? null);
  const lead = meeting.members[0];
  useEffect(() => {
    if (!lead) return;
    useGame.setState({ meetingPeople: lead.faction });
    return () => useGame.setState({ meetingPeople: null });
  }, [lead]);
  const film = reduced || !lead ? null : filmUrl(`first-contact/${lead.faction.toLowerCase()}`);
  if (!view || !lead) return null;
  const name = empireNameOf(meeting.members.map((m) => view.players.find((p) => p.id === m.id)).filter((p): p is NonNullable<typeof p> => !!p), view.players);
  const sheet = FACTION_SHEETS[lead.faction];
  const greeting = GREETING[lead.faction];
  const strength = sheet.pairs.find((p) => p.strength && !(p.onCard && /\bunlocks it\b/.test(p.strength)));
  const price = sheet.pairs.find((p) => p.price);
  const relation = relationWith(view, meeting.team)?.state ?? 'Peace';
  const where = whereLine(meeting.where);
  const portrait = leaderPortraitUrl(lead.faction);
  const close = () => { feel.select(); dismiss(); showMeetingPlace(meeting); };
  const diplomacy = () => { feel.select(); dismiss(); useGame.getState().set({ diplomacyOpen: true, diplomacyTeam: meeting.team, reportOpen: false, techOpen: false }); };
  return <PlateFilm id={moment} url={film} {...filmCaption(moment)} testId="moment-film">
    <Plate testId="meeting-plate" label={`You meet ${name}`} reduced={reduced} className="contact" art={eraPic(myEra(view))}
      figure={portrait ? { src: portrait, x2: largePortraitUrl(lead.faction), kind: 'portrait' } : null}
      kicker={<>First contact · {relation === 'War' ? <span className="m-neg">at War</span> : relation === 'Alliance' ? 'in an Alliance' : 'at Peace'}</>} title={name}
      actions={<><PlateLink onClick={diplomacy}>Diplomacy</PlateLink><PlateButton testId="meeting-continue" onClick={close}>Continue</PlateButton></>}>
      <p className="m-plate-greet" data-testid="meeting-greeting">{greeting.native ? <><i>{greeting.native}</i>{greeting.meaning && <> {greeting.meaning}</>}</> : greeting.line}</p>
      <ul className="m-plate-rows">
        {strength?.strength && <li className="gain"><Icon name={strength.strengthIcon ?? 'vp'} size={16} />{asTheirs(strength.strength)}</li>}
        {price?.price && <li className="cost"><Icon name={price.priceIcon ?? 'ui-cross'} size={16} />{asTheirs(price.price)}</li>}
        {where && <li>{where}</li>}
      </ul>
      <span className="sr-only">{FACTION_INFO[lead.faction].motto}</span>
    </Plate>
  </PlateFilm>;
}

/** A first unit of its kind (spec section 12): its film, then its miniature, what it is for, its numbers. */
function UnitPlate({ card, dismiss, reduced }: { card: UnitIntroCard; dismiss(): void; reduced: boolean }) {
  const view = useGame((s) => s.views?.[s.seat] ?? null);
  const copy = unitIntroCopy(card);
  const film = reduced ? null : filmUrl(`unit/${card.id}`);
  const guide = () => useGuide.getState().show(copy.guide);
  const close = () => { feel.select(); dismiss(); };
  return <PlateFilm id={card} url={film} {...unitSceneCaption(card, copy)} scene={{ ...unitScene(card, copy), onContinue: close, onGuide: guide }} testId="unit-intro-film">
    <Plate testId="unit-intro" label={`Introducing the ${copy.name}`} reduced={reduced} className="unit" art={eraPic(myEra(view))}
      figure={unitPic(card.kind, card.faction)}
      kicker="New unit" title={copy.name}
      actions={<><PlateLink onClick={guide}>How to Play</PlateLink><PlateButton testId="unit-intro-continue" onClick={close}>Continue</PlateButton></>}>
      <p className="m-plate-stats">
        <span><Icon name="fortify" size={16} /><b>{copy.stats.strength}</b> strength</span>
        {copy.aircraft ? <span><Icon name="mark-move" size={16} /><b>{copy.strikeRange}</b> range</span> : <span><Icon name="mark-move" size={16} /><b>{copy.stats.moves}</b> moves</span>}
        {!copy.aircraft && copy.stats.ranged > 0 && <span><Icon name="unit-archer" size={16} /><b>{copy.stats.ranged}</b> range {copy.stats.range}</span>}
      </p>
      <p className="m-plate-lines">{unitLines(copy.summary, copy.description)}</p>
    </Plate>
  </PlateFilm>;
}

/**
 * A veteran's name (spec section 12; legatum-ui "Veterans look and feel special"): its miniature, the name, the deed
 * and place, the battle record in words, Rename, and Continue, which selects it on the map so its ribbon is in view.
 */
function NamingPlate({ card, dismiss, reduced }: { card: NamingCard; dismiss(): void; reduced: boolean }) {
  const view = useGame((s) => s.views?.[s.seat] ?? null);
  const [name, setName] = useState(card.name);
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(card.name);
  const unitName = itemName({ kind: 'Unit', unit: card.kind }, card.faction);
  const save = () => {
    const next = cleanUnitName(draft);
    if (next && next !== name && unitNameFits(next) && renameUnit(card.unit, next)) { setName(next); feel.commit(); }
    setEditing(false);
  };
  return <Plate testId="naming-ceremony" label={`Your ${unitName} earned a name: ${name}`} reduced={reduced} className="named" art={eraPic(myEra(view))}
    figure={unitPic(card.kind, card.faction)}
    kicker={card.air ? 'A name earned in the air' : 'A name earned in battle'}
    title={editing
      ? <form className="m-plate-rename" data-naming-rename onSubmit={(e) => { e.preventDefault(); save(); }}
        onKeyDown={(e) => { if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); setDraft(name); setEditing(false); } }}>
        <input autoFocus type="text" aria-label={card.air ? 'Aircraft name' : 'Unit name'} data-testid="naming-rename-input" value={draft} spellCheck={false} autoComplete="off"
          onChange={(e) => { if (unitNameDraftOk(draft, e.target.value)) setDraft(e.target.value); }} />
      </form>
      : <span data-testid="naming-name">{name}</span>}
    actions={editing
      ? <><PlateLink onClick={() => { setDraft(name); setEditing(false); }}>Cancel</PlateLink><PlateButton testId="naming-rename-save" onClick={save}>Save name</PlateButton></>
      : <><PlateLink testId="naming-rename" renameOpen onClick={() => { setDraft(name); setEditing(true); }}>Rename</PlateLink>
        <PlateButton testId="naming-continue" onClick={() => { feel.select(); dismiss(); showNamedUnit(card); }}>Continue</PlateButton></>}>
    <ul className="m-plate-rows">
      <li data-testid="naming-story">{deedStory(card.deed, card.place, card.air)}</li>
      {((card.record.battles ?? 0) > 0 || (card.record.cities ?? 0) > 0) && <li className="m-plate-tally" data-testid="naming-record"><RecordTally record={card.record} cap={12} size={16} /></li>}
      <li>Your {unitName} · level {card.level}. The name stays through every upgrade.</li>
    </ul>
  </Plate>;
}
