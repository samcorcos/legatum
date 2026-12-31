// The desktop negotiating table: one frame for every deal, Peace, offer, call to arms and declaration of War. The two
// leaders stand at the sides; the light board between them holds the deal and, under each side of it, a tray of what that
// side could still put in.
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { largePortraitUrl } from '../brand/ornaments';
import { closeTips } from '../ui/Tip';
import { useMeetingMusic } from '../celebrate/meetingMusic';
import { empireMembers, empireTitle, UNKNOWN_EMPIRE, unmetTeam } from '../empires';
import { withThe } from '../resources';
import { playerInk } from '../theme';
import type { PlayerView, TeamId } from '../types';
import { Icon } from '../ui/bits';
import { PortraitRoundel } from '../ui/premium';
import { EmpireCrest } from '../ui/vpParts';
import { useTableGuard } from './guard';
import './negotiation.css';

const FOCUSABLE = 'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';
const focusables = (root: HTMLElement) => [...root.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((el) => el.getAttribute('aria-hidden') !== 'true' && !el.closest('[hidden]'));

export function Table({ view, team, label, testId, tone = 'deal', title, titleId, facts, us, them, children, onClose }: {
  view: PlayerView; team: TeamId;
  /** The dialog's name. */
  label: string; testId: string; tone?: 'peace' | 'deal' | 'war';
  title: ReactNode; titleId?: string; facts?: ReactNode;
  /** The figures under each leader. */
  us: ReactNode; them: ReactNode;
  /** The board under its title: what is in the deal, their answer and the next step. */
  children: ReactNode;
  onClose(): void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const met = !unmetTeam(view, team);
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
    return () => {
      if (typeof el.close === 'function' && el.open) el.close();
      else el.removeAttribute('open');
      if (opener?.isConnected) opener.focus({ preventScroll: true });
    };
  }, []);
  // Once it is open and laid out.
  useTableGuard(dialog);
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
    <button type="button" className="nt-close" aria-label="Close" title="Close (Esc)" onClick={onClose}><Icon name="ui-cross" size={14} /></button>
    <Leader view={view} team={view.team} own>{us}</Leader>
    <main className="nt-board">
      <header className="nt-title">
        <h1 id={titleId}>{title}</h1>
        {facts && <div className="nt-facts">{facts}</div>}
      </header>
      {children}
    </main>
    <Leader view={view} team={team}>{them}</Leader>
  </dialog>;
}

function Leader({ view, team, own = false, children }: { view: PlayerView; team: TeamId; own?: boolean; children?: ReactNode }) {
  const members = own ? view.players.filter((p) => p.id === view.me) : empireMembers(view, team);
  const lead = members[0];
  if (!lead) return null;
  const unmet = !own && unmetTeam(view, team), src = unmet ? null : largePortraitUrl(lead.faction);
  return <section className={`nt-lead ${own ? 'us' : 'them'}`} style={src ? { ['--nt-face' as string]: `url("${src}")` } : undefined} aria-label={own ? 'You' : unmet ? UNKNOWN_EMPIRE : empireTitle(view, team)}>
    <div className={`nt-portrait${unmet ? ' unknown' : ''}`} aria-hidden="true">{src ? <img src={src} alt="" draggable={false} /> : unmet && <span>?</span>}</div>
    <div className="nt-plate">
      <h2><EmpireCrest e={{ faction: lead.faction, ink: playerInk(lead.id), unmet }} size={32} /><span>{own ? 'You' : unmet ? 'Unknown empire' : empireTitle(view, team)}</span></h2>
      {!own && !unmet && members.length > 1 && <div className="nt-allies">{members.slice(1, 4).map((m) => <PortraitRoundel key={m.id} faction={m.faction} color={playerInk(m.id)} size={30} />)}</div>}
      {children}
    </div>
  </section>;
}

/** One side of the deal: what it holds, and under it, in the same rows, what that side could still put in. A tray with nothing in it has no name. */
export const Half = ({ title, tray, testId, children, stock }: { title: string; tray: string; testId?: string; children: ReactNode; stock: ReactNode }) => {
  const none = stock === null || (Array.isArray(stock) && !stock.length);
  return <section className="nt-side" aria-label={title} data-testid={testId}>
    <div className="nt-in"><h2>{title}</h2>{children}</div>
    {none ? <div className="nt-tray"><div className="nt-stocks" /></div>
      : <div className="nt-tray" role="group" aria-label={tray}><h3>{tray}</h3><div className="nt-stocks">{stock}</div></div>}
  </section>;
};

/** An empire's portrait in a ring of its colour, "?" for one you have not met. */
export function Face({ view, team, size }: { view: PlayerView; team: TeamId; size: number }) {
  const lead = empireMembers(view, team)[0];
  if (!lead) return null;
  return unmetTeam(view, team) ? <EmpireCrest e={{ faction: lead.faction, ink: '', unmet: true }} size={size} />
    : <PortraitRoundel faction={lead.faction} color={playerInk(lead.id)} size={size} eager />;
}

/** "the Mongols", or "an unknown empire". */
export const tableName = (view: PlayerView, team: TeamId) => (unmetTeam(view, team) ? UNKNOWN_EMPIRE : withThe(empireTitle(view, team)));
