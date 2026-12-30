// The desktop negotiating table: one frame for every deal, Peace, offer, call to arms and declaration of War. The game's
// own map stays in the middle, live, with the two leaders at its sides and the terms on a tray below. It is a modal dialog
// over the map; the rest of the game's screen steps aside while it is open (negotiation.css).
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode, type RefObject } from 'react';
import { largePortraitUrl } from '../brand/ornaments';
import { closeTips } from '../ui/Tip';
import { useMeetingMusic } from '../celebrate/meetingMusic';
import { empireMembers, empireTitle, UNKNOWN_EMPIRE, unmetTeam } from '../empires';
import { frameMap, lookAgain, mapViewport, onMapCamera, type MapViewport } from '../map/camera';
import { useTreatyMap, type CityOwners } from '../map/treatyMap';
import { HEX_SIZE } from '../map/grid';
import { worldToScreen } from '../map/view';
import { withThe } from '../resources';
import { playerInk } from '../theme';
import type { CityId, CityView, PlayerId, PlayerView, TeamId } from '../types';
import { Icon } from '../ui/bits';
import { PortraitRoundel } from '../ui/premium';
import { EmpireCrest } from '../ui/vpParts';
import { cityPoint, framePoints, nearestCity, placeArrows, placeLabels, type Arrow, type Box, type Placed } from './tableMap';
import './negotiation.css';

/** A city under discussion: its label on the map says who gets it, and a click changes that. */
export interface CityMark { city: CityView; owner: PlayerId; fate: string; ours: boolean; /** What a click does, for a screen reader; none when the terms can't be changed here. */ change?: string; onToggle?(): void }
export interface Scene {
  /** What the map is framed on when the table opens. */
  show: readonly CityView[];
  marks?: readonly CityMark[];
  /** Neighbours who could join against you. */
  joiners?: readonly TeamId[];
  /** The tray's tile under the pointer. */
  hot?: CityId | null;
}

const FOCUSABLE = 'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';
const focusables = (root: HTMLElement) => [...root.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((el) => el.getAttribute('aria-hidden') !== 'true' && !el.closest('[hidden]'));

/** Closer than this the map shows no more of a front, only bigger hexes; further out, towns are dots. */
const CLOSEST = 1.15, FURTHEST = 0.34;

export function Table({ view, team, label, testId, tone = 'deal', title, titleId, facts, notice, scene, us, them, tray, over, onClose }: {
  view: PlayerView; team: TeamId;
  /** The dialog's name. */
  label: string; testId: string; tone?: 'peace' | 'deal' | 'war';
  title: ReactNode; titleId?: string; facts?: ReactNode;
  /** Hangs under the title: who might unite against you, or an army at your last city. */
  notice?: ReactNode;
  scene: Scene; us?: ReactNode; them?: ReactNode; tray: ReactNode;
  /** Sits on the tray's top edge. */
  over?: ReactNode;
  onClose(): void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const met = !unmetTeam(view, team);
  // The map's labels are measured against the open table.
  const [open, setOpen] = useState(false);
  // Before anything on the table takes the focus: where it goes back to.
  const [opener] = useState(() => (document.activeElement instanceof HTMLElement ? document.activeElement : null));
  useLayoutEffect(() => {
    const el = dialog.current;
    if (!el) return;
    closeTips();
    if (!el.open) {
      if (typeof el.showModal === 'function') el.showModal();
      else el.setAttribute('open', '');
    }
    setOpen(true);
    return () => {
      if (typeof el.close === 'function' && el.open) el.close();
      else el.removeAttribute('open');
      if (opener?.isConnected) opener.focus({ preventScroll: true });
    };
  }, []);
  // An empire not met yet stays hidden: its people's music would name it too.
  useMeetingMusic(met ? empireMembers(view, team)[0]?.faction : undefined);
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.defaultPrevented) return;
      if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); onClose(); return; }
      const el = dialog.current;
      if (e.key !== 'Tab' || !el) return;
      const items = focusables(el), first = items[0], last = items[items.length - 1];
      if (!first || !last) { e.preventDefault(); return; }
      const at = document.activeElement;
      if (el.contains(at) && at !== (e.shiftKey ? first : last)) return;
      e.preventDefault();
      (e.shiftKey ? last : first).focus({ preventScroll: true });
    };
    window.addEventListener('keydown', key, true);
    return () => window.removeEventListener('keydown', key, true);
  }, [onClose]);
  return <dialog ref={dialog} className={`peace-talks nt ${tone}`} aria-label={label} data-testid={testId} data-game-overlay onCancel={(e) => { e.preventDefault(); onClose(); }}>
    {open && <MapMarks view={view} scene={scene} dialog={dialog} />}
    <header className="nt-top" data-nt-block>
      <div className="nt-title">
        <h1 id={titleId}>{title}</h1>
        {facts && <div className="nt-facts">{facts}</div>}
      </div>
      {notice}
    </header>
    <button type="button" className="nt-close" data-nt-block aria-label="Close" title="Close (Esc)" onClick={onClose}><Icon name="ui-cross" size={14} /></button>
    <Leader view={view} team={view.team} own>{us}</Leader>
    <Leader view={view} team={team}>{them}</Leader>
    <footer className="nt-dock" data-nt-block>
      {over}
      <div className="nt-tray">{tray}</div>
    </footer>
  </dialog>;
}

function Leader({ view, team, own = false, children }: { view: PlayerView; team: TeamId; own?: boolean; children?: ReactNode }) {
  const members = own ? view.players.filter((p) => p.id === view.me) : empireMembers(view, team);
  const lead = members[0];
  if (!lead) return null;
  const unmet = !own && unmetTeam(view, team), src = unmet ? null : largePortraitUrl(lead.faction);
  return <section className={`nt-lead ${own ? 'us' : 'them'}`} data-nt-block aria-label={own ? 'You' : unmet ? UNKNOWN_EMPIRE : empireTitle(view, team)}>
    <div className={`nt-portrait${unmet ? ' unknown' : ''}`} aria-hidden="true">{src ? <img src={src} alt="" draggable={false} /> : unmet && <span>?</span>}</div>
    <div className="nt-plate">
      <h2><EmpireCrest e={{ faction: lead.faction, ink: playerInk(lead.id), unmet }} size={30} /><span>{own ? 'You' : unmet ? 'Unknown empire' : empireTitle(view, team)}</span></h2>
      {!own && !unmet && members.length > 1 && <div className="nt-allies">{members.slice(1, 4).map((m) => <PortraitRoundel key={m.id} faction={m.faction} color={playerInk(m.id)} size={30} />)}</div>}
      {children}
    </div>
  </section>;
}

const Swap = () => <svg className="nt-swap" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M3 8h17M15 3l5 5-5 5M21 17H4M9 12l-5 5 5 5" /></svg>;

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
const NO_MARKS: readonly CityMark[] = [], NOBODY: readonly TeamId[] = [];

/** The labels and arrows on the live map, and the map's own part in the table: whose land is whose under these terms, and
 * a camera on the cities under discussion, put back when the table closes. */
function MapMarks({ view, scene: { show, marks = NO_MARKS, joiners = NOBODY, hot }, dialog }: { view: PlayerView; scene: Scene; dialog: RefObject<HTMLDialogElement | null> }) {
  const layer = useRef<HTMLDivElement>(null);
  const [places, setPlaces] = useState<{ labels: [CityId, Placed][]; arrows: Arrow[] }>({ labels: [], arrows: [] });
  const owners = useMemo<CityOwners | null>(() => (marks.length ? new Map(marks.map((m) => [m.city.id, m.owner])) : null), [marks]);
  useLayoutEffect(() => { useTreatyMap.setState({ owners }); }, [owners]);
  useEffect(() => () => useTreatyMap.setState({ owners: null }), []);

  const room = useCallback(() => {
    const el = dialog.current, v = mapViewport();
    if (!el || !v?.w) return null;
    // Where each part stands once it has slid in.
    const box = (e: HTMLElement): Box => {
      const at = { x: 0, y: 0, w: e.offsetWidth, h: e.offsetHeight };
      for (let p: HTMLElement | null = e; p && p !== el; p = p.offsetParent as HTMLElement | null) { at.x += p.offsetLeft; at.y += p.offsetTop; }
      return at;
    };
    const parts = [...el.querySelectorAll<HTMLElement>('[data-nt-block]')], blocks = parts.map(box);
    const top = box(el.querySelector<HTMLElement>('.nt-top')!).h, side = el.querySelector<HTMLElement>('.nt-lead')?.offsetWidth ?? 0;
    const bottom = Math.min(...parts.filter((p) => p.closest('.nt-dock') && !p.classList.contains('nt-picker')).map((p) => box(p).y));
    return { v, blocks, side, room: { x: 8, y: 8, w: v.w - 16, h: Math.max(60, bottom - 16) }, top, bottom };
  }, []);
  const frame = useCallback(() => {
    const r = room();
    if (!r || !shown.current.length) return;
    // Room for a label above the highest town.
    const inset = { left: r.side - 10, right: r.side - 10, top: r.top + 22, bottom: r.v.h - r.bottom + 4 };
    frameMap(framePoints(shown.current), inset, CLOSEST, FURTHEST);
  }, []);
  // The frame only ever grows: a city asked for joins it, one given up doesn't pull the map away.
  const shown = useRef<readonly CityView[]>(show);
  useLayoutEffect(() => {
    const before: MapViewport | null = mapViewport();
    const saved = before && { ...before };
    frame();
    window.addEventListener('resize', frame);
    return () => { window.removeEventListener('resize', frame); if (saved) lookAgain(saved); };
  }, [frame]);
  const wanted = show.map((c) => c.id).join();
  useLayoutEffect(() => {
    const more = show.filter((c) => !shown.current.some((s) => s.id === c.id));
    if (!more.length) return;
    shown.current = [...shown.current, ...more];
    frame();
  }, [wanted, frame]);

  const place = useCallback(() => {
    const r = room(), el = layer.current;
    if (!r || !el) return;
    const screen = (p: { x: number; y: number }) => worldToScreen(r.v, r.v.w, r.v.h, p.x, p.y);
    const labels = marks.flatMap((m) => {
      const b = el.querySelector<HTMLElement>(`[data-city="${m.city.id}"]`);
      const crest = b?.querySelector<HTMLElement>('.nt-seal-crest'), text = b?.querySelector<HTMLElement>('.nt-seal-text');
      return b && crest && text ? [{ id: m.city.id, at: screen(cityPoint(m.city)), crest: { w: crest.offsetWidth + 6, h: crest.offsetHeight + 6 }, full: { w: crest.offsetWidth + text.offsetWidth, h: Math.max(crest.offsetHeight + 6, text.offsetHeight) } }] : [];
    });
    const at = placeLabels(labels, r.room, r.blocks, HEX_SIZE * r.v.zoom);
    const middle = shown.current[0];
    const from = middle ? joiners.flatMap((team) => { const c = nearestCity(view, team, middle); return c ? [{ team, at: screen(cityPoint(c)) }] : []; }) : [];
    const taken = labels.flatMap((l) => { const p = at.get(l.id), s = p?.folded ? l.crest : l.full; return p ? [{ x: p.x - s.w / 2, y: p.y - s.h / 2, ...s }] : []; });
    const next = { labels: [...at], arrows: placeArrows(from, { x: r.side * 1.25, y: r.top + 4, w: r.v.w - 2.5 * r.side, h: r.bottom - r.top - 12 }, [...taken, ...r.blocks]) };
    setPlaces((now) => (same(now, next) ? now : next));
  }, [marks, joiners, view]);
  useLayoutEffect(() => {
    place();
    void document.fonts?.ready.then(place);
    return onMapCamera(place);
  }, [place]);

  const spots = new Map(places.labels);
  return <div ref={layer} className="nt-marks">
    {places.arrows.map((a) => <span key={a.team} className="nt-arrow" style={{ left: a.x, top: a.y }} aria-hidden="true">
      <svg width="78" height="78" viewBox="-39 -39 78 78" style={{ transform: `rotate(${a.turn}deg)` }}><path d="M20 -7h9v-7l10 14-10 14v-7h-9z" /></svg>
      <Face view={view} team={a.team} size={32} />
    </span>)}
    {marks.map((m) => {
      const p = spots.get(m.city.id);
      const inside = <><span className="nt-seal-crest"><EmpireCrest e={{ faction: view.players.find((x) => x.id === m.owner)!.faction, ink: playerInk(m.owner), unmet: false }} size={30} /></span>
        <span className="nt-seal-text"><b>{m.city.name}</b><small>{m.fate}</small>{m.onToggle && <Swap />}</span></>;
      const props = {
        className: `nt-seal ${m.ours ? 'us' : 'them'}${p?.folded ? ' folded' : ''}${hot === m.city.id ? ' hot' : ''}`, 'data-city': m.city.id,
        style: { left: p?.x ?? 0, top: p?.y ?? 0, visibility: p ? 'visible' : 'hidden', ['--ec' as string]: playerInk(m.owner) } as const,
      };
      return m.onToggle
        ? <button key={m.city.id} type="button" {...props} aria-label={`${m.city.name}. ${m.fate}. ${m.change}`} onClick={m.onToggle}>{inside}</button>
        : <span key={m.city.id} {...props}>{inside}</span>;
    })}
  </div>;
}

/** An empire's portrait in a ring of its colour, "?" for one you have not met. */
export function Face({ view, team, size }: { view: PlayerView; team: TeamId; size: number }) {
  const lead = empireMembers(view, team)[0];
  if (!lead) return null;
  return unmetTeam(view, team) ? <EmpireCrest e={{ faction: lead.faction, ink: '', unmet: true }} size={size} />
    : <PortraitRoundel faction={lead.faction} color={playerInk(lead.id)} size={size} eager />;
}

/** "the Mongols", or "an unknown empire". */
export const tableName = (view: PlayerView, team: TeamId) => (unmetTeam(view, team) ? UNKNOWN_EMPIRE : withThe(empireTitle(view, team)));
