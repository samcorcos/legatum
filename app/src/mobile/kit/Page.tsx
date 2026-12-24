// Page, Switch and Slider: the kit parts for full-screen phone pages (docs/design/phone-native/02-spec.md, section 3).
// A page is full-screen paper: a 52 px nav row (back chevron, serif title), a body that scrolls, and an optional dock
// that holds the page's one filled button. Over a game or the title it is a modal <dialog> (the top layer, Escape goes
// back); a page before the map is the screen itself.
import { useLayoutEffect, useRef, type CSSProperties, type ReactNode } from 'react';
import { touchHaptic } from '../../feel/haptics';
import { Icon } from '../../ui/index';
import './mobile.css';
import './page.css';

interface PageProps {
  title: ReactNode;
  onBack: () => void;
  /** What Back is called for a screen reader ("Back", "Close settings"). */
  backLabel?: string;
  /** Quiet text at the right of the nav row (who you are, a count). */
  side?: ReactNode;
  /** The foot: the page's one filled button, and what blocks it. */
  dock?: ReactNode;
  children: ReactNode;
  /** Over a game or the title: a modal dialog, so what is behind it is inert. */
  modal?: boolean;
  className?: string;
  testid?: string;
  /** The body scrolls (most pages); a page that must fit one screen says false. */
  scroll?: boolean;
  /** Art across the top of the page, under the nav row (a people's painting). */
  hero?: ReactNode;
  /** A sheet over the whole page, dock included (outside the scrolling body, so it never scrolls away). */
  over?: ReactNode;
}

export function Page({ title, onBack, backLabel = 'Back', side, dock, children, modal = false, className, testid, scroll = true, hero, over }: PageProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  // The control last focused on the page: a forced close drops the focus, and showing the page again gives it to Back.
  const focused = useRef<HTMLElement | null>(null);
  useLayoutEffect(() => {
    const el = dialog.current;
    if (!modal || !el) return;
    if (!el.open) el.showModal();
    return () => el.close();
  }, [modal]);
  const back = () => { touchHaptic('select'); onBack(); };
  const inner = <>
    <header className="m-nav">
      <button type="button" className="m-back" aria-label={backLabel} onClick={back} data-testid="page-back">
        <Icon name="ui-chevron-down" size={20} className="m-chev-l" />
      </button>
      <h1>{title}</h1>
      {side != null && <span className="m-nav-side">{side}</span>}
    </header>
    {hero}
    <div className={`m-page-body${scroll ? ' scroll' : ''}`}>{children}</div>
    {dock && <footer className="m-dock">{dock}</footer>}
    {over}
  </>;
  const cls = `m-page${className ? ` ${className}` : ''}`;
  if (modal) {
    return (
      <dialog ref={dialog} className={cls} data-testid={testid} data-game-overlay="" aria-label={typeof title === 'string' ? title : undefined}
        onCancel={(e) => { e.preventDefault(); onBack(); }}
        // A second Escape (likely Android Back too; not tried on a device) closes the dialog without asking: show it again, and let Back decide.
        onClose={(e) => {
          if (e.currentTarget.open) return;
          const had = focused.current;
          e.currentTarget.showModal();
          // A control that is off by now can't take it: then nothing has it, as before, and the page puts it where it belongs (useFocusAfterWait).
          (document.activeElement as HTMLElement | null)?.blur();
          had?.focus({ preventScroll: true });
          focused.current = had; // not Back, which the browser focused in between
          onBack();
        }}
        onFocus={(e) => { focused.current = e.target; }}>
        {inner}
      </dialog>
    );
  }
  return <main className={cls} data-testid={testid}>{inner}</main>;
}

/** A row that is a switch: the label, an optional second line, and the crafted switch at the right. The whole row is the target. */
export function SwitchRow({ label, sub, on, onChange, disabled, testid }: { label: ReactNode; sub?: ReactNode; on: boolean; onChange: (on: boolean) => void; disabled?: boolean; testid?: string }) {
  return (
    <button type="button" role="switch" aria-checked={on} disabled={disabled} className="m-row m-switch-row" data-testid={testid}
      onClick={() => { touchHaptic('select'); onChange(!on); }}>
      <span className="m-row-text"><span className="m-row-line">{label}</span>{sub && <small>{sub}</small>}</span>
      <span className={`m-switch${on ? ' on' : ''}`} aria-hidden="true" />
    </button>
  );
}

/** A row with a crafted slider: the label, then the track at the right. 0 to 100 in steps of 5. */
export function SliderRow({ label, value, onChange, onRelease, disabled, ariaLabel, testid }: { label: ReactNode; value: number; onChange: (v: number) => void; onRelease?: () => void; disabled?: boolean; ariaLabel: string; testid?: string }) {
  return (
    <div className={`m-row m-slider-row${disabled ? ' off' : ''}`}>
      <span className="m-row-text"><span className="m-row-line">{label}</span></span>
      <span className="m-slider" style={{ '--v': `${value}%` } as CSSProperties}>
        <input type="range" min={0} max={100} step={5} value={value} disabled={disabled} aria-label={ariaLabel} data-testid={testid}
          onChange={(e) => onChange(Number(e.target.value))} onPointerUp={onRelease} />
      </span>
    </div>
  );
}

/** A people's round portrait, or the dashed `?` of a random one. Eager: a lazy picture in a control on screen from the
 * first frame can stay blank in iOS WebKit. */
export function Portrait({ url, large, size, className }: { url: string | null; large?: string | null; size: number; className?: string }) {
  // The size is a CSS variable, not a width, so a page's stylesheet can still shrink it on a small screen.
  if (!url) return <span className={`m-portrait m-q${className ? ` ${className}` : ''}`} style={{ '--s': `${size}px` } as CSSProperties} aria-hidden="true">?</span>;
  return <img className={`m-portrait${className ? ` ${className}` : ''}`} src={url} srcSet={large && large !== url ? `${url} 112w, ${large} 360w` : undefined} sizes={`${size}px`}
    width={size} height={size} alt="" loading="eager" draggable={false} />;
}
