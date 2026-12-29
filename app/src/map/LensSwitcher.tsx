import { coloniaRingKey, COLONIA_SITE_RULE } from '../goalCities';
import { useEffect, useId, useLayoutEffect, useRef, useState } from 'react';
import { flushSync } from 'react-dom';
import type { Hex, PlayerPublic } from '../types';
import type { SettlementScore } from '../types';
import { LENSES, LENS_NAMES, type MapLens } from './lenses';
import { OVERLAYS, OVERLAY_HINTS, OVERLAY_KEYS, OVERLAY_LEGENDS, OVERLAY_NAMES, toggleOverlay, useOverlays } from './overlays';
import { Tip, tipOpen } from '../ui/Tip';
import { SETTLE_BANDS, bandRange } from './settleAdvice';
import { YieldIcon } from '../ui/bits';
import { useCoarsePointer } from '../ui/useCoarsePointer';
import './lenses.css';

/** `collapsed`: a unit or city is selected, so a standalone dock yields height to its panel and
 * shows only the "Lens: X" toggle (as on phones) until the selection is cleared.
 * `docked`: integrated along the top edge of the bottom-left Minimap on desktop/tablet (#992 Stage 1).
 * `shell`: the phone shell's Lens medallion, a short sheet when open (styled in mobile/shell/shared.css). */
export function LensSwitcher({ hasFighters, hasCoverage, lens, onChange, sites, onInspect, settlerId, players, me, collapsed = false, docked = false, coloniaFounder = false, ringKey = coloniaRingKey(null), founderName = 'Settler', founderInHand = true, shell = false, pins }: {
  /** City pins (mapPins.ts), where this map offers them. */
  pins?: { on: boolean; count: number; toggle(): void; clear(): void };
  shell?: boolean;
  hasFighters?: boolean;
  hasCoverage?: boolean;
  lens: MapLens; onChange(lens: MapLens): void; sites: SettlementScore[]; onInspect(hex: Hex): void; settlerId: number | null; players: PlayerPublic[]; me?: number; collapsed?: boolean; docked?: boolean;
  /** Rome: the selected unit founds the Colonia Victrix on a site that counts; the legend names the gilt ring, or says what a site needs when none is in view. */
  coloniaFounder?: boolean;
  /** The gilt ring's line, which names no VP in a missions game. */
  ringKey?: string;
  /** The selected founder's name ("Spearman", "Settler"), so the legend names the unit actually selected. */
  founderName?: string;
  /** That founder is the selected unit ("this Settler"), not the first one on the map ("your Settler"). */
  founderInHand?: boolean;
}) {
  const choices = LENSES.filter((id) => id !== 'air' || hasFighters || lens === 'air');
  const overlays = useOverlays();
  const overlaysOn = OVERLAYS.filter((o) => overlays[o]);
  const panel = useRef<HTMLElement>(null);
  const toggle = useRef<HTMLButtonElement>(null);
  const legend = useRef<HTMLDivElement>(null);
  const phone = shell;
  const touch = useCoarsePointer();
  const isDocked = docked && !phone;
  const compact = phone || (!isDocked && collapsed);
  // Beside a selection's panel on a computer (standalone mode only), the Default lens with no overlay has nothing to say.
  const chip = !isDocked && collapsed && !phone && lens === 'default' && overlaysOn.length === 0;
  // Phones: the lens chooser is a small scrolling sheet, so a lens whose colours need a key keeps it on screen in one row.
  const persistentLegend = phone && lens === 'settle';
  const [open, setOpen] = useState(false);
  const contentId = useId();
  // On a phone the toggle is hidden while the sheet is open, and a hidden button can't take focus: draw it first.
  const close = () => { flushSync(() => setOpen(false)); toggle.current?.focus({ preventScroll: true }); };
  useEffect(() => {
    if (!open) return;
    const dismiss = (event: PointerEvent) => {
      if (!panel.current?.contains(event.target as Node)) setOpen(false);
    };
    // A click on Yields hands focus to the map and leaves the sheet open, so Esc closes the sheet from there too
    // (#2428). Focus stays where it is; from inside the sheet its own handler below sends focus to the toggle.
    const escape = (event: KeyboardEvent) => {
      if (event.key !== 'Escape' || event.repeat || event.isComposing || event.defaultPrevented || panel.current?.contains(event.target as Node)) return;
      if (tipOpen() || document.querySelector('dialog[open], [data-game-overlay]')) return;
      event.preventDefault();
      event.stopPropagation();
      setOpen(false);
    };
    document.addEventListener('pointerdown', dismiss);
    window.addEventListener('keydown', escape, true);
    return () => { document.removeEventListener('pointerdown', dismiss); window.removeEventListener('keydown', escape, true); };
  }, [open]);
  useEffect(() => { if (!compact) setOpen(false); }, [compact]);
  useLayoutEffect(() => {
    if (compact && open) panel.current?.querySelector<HTMLButtonElement>('[aria-checked="true"]')?.focus({ preventScroll: true });
  }, [compact, open]);
  useLayoutEffect(() => {
    if (isDocked) return;
    const el = panel.current!, game = el.closest<HTMLElement>('.game');
    if (!game) return;
    const measure = () => game.style.setProperty('--lens-height', chip ? '0px' : `${el.getBoundingClientRect().height}px`);
    measure();
    const resize = new ResizeObserver(measure);
    resize.observe(el);
    return () => { resize.disconnect(); game.style.removeProperty('--lens-height'); };
    // Re-measure in the same commit that collapses or expands the dock: the ResizeObserver only
    // fires after the next frame, so a city panel would otherwise paint (and be measured) one
    // frame too short, against the expanded dock's height.
  }, [compact, chip, isDocked]);
  useLayoutEffect(() => {
    const game = panel.current?.closest<HTMLElement>('.game'), el = legend.current;
    if (!game || !el) return;
    // Reserve a row between the phone's tools and story slot, even with the chooser closed.
    const measure = () => game.style.setProperty('--settle-legend-height', `${el.getBoundingClientRect().height + 8}px`);
    measure();
    const resize = new ResizeObserver(measure);
    resize.observe(el);
    return () => { resize.disconnect(); game.style.removeProperty('--settle-legend-height'); };
  }, [persistentLegend]);
  const best = sites.filter((s) => s.rank !== null).sort((a, b) => a.rank! - b.rank!);
  const whose = founderInHand ? 'this' : 'your';
  const coloniaBest = coloniaFounder && best.length > 0 && best.every((s) => s.colonia);
  const yieldsTooltip = isDocked ? `${OVERLAY_HINTS.yields} ${OVERLAY_LEGENDS.yields}` : OVERLAY_HINTS.yields;
  const yieldsToggle = <button type="button" role="checkbox" aria-checked={overlays.yields} aria-keyshortcuts={OVERLAY_KEYS.yields} data-overlay="yields" className="overlay-toggle" title={phone ? undefined : yieldsTooltip} onClick={() => toggleOverlay('yields')}>
    <i className="overlay-box" aria-hidden="true">{overlays.yields && <svg viewBox="0 0 10 10"><path d="M1.8 5.4 4.1 7.6 8.3 2.6" /></svg>}</i>
    {OVERLAY_NAMES.yields}{!phone && <kbd>{OVERLAY_KEYS.yields}</kbd>}
  </button>;
  const pinsToggle = pins && <button type="button" aria-pressed={pins.on} aria-keyshortcuts="N" data-testid="pins-button" className="overlay-toggle pins-toggle" title={phone ? undefined : 'Mark tiles for your next cities. Only you see your pins.'} onClick={() => { pins.toggle(); if (compact) close(); }}>
    Pins{!phone && <kbd>N</kbd>}
  </button>;
  const settleLegend = <div className="settle-legend">
    {pins?.on ? !phone && <p data-testid="pins-help">{touch ? 'Tap' : 'Click'} a green tile to pin a city, or a pin to remove it.</p> : <p><span className="settle-why-more">Better places to found a city are darker green. </span>{touch ? 'Tap' : 'Hover'} a tile for why.<span className="settle-why-more"> No tint: not a site.</span></p>}
    <div className="settle-scale" aria-label="Site quality, from poor to exceptional">{SETTLE_BANDS.map((band) => <span key={band} data-settle-band={band} title={`${band}: site quality ${bandRange(band)}. The same scale on every map.`}><i className={`settle-swatch band-${band.toLowerCase()}`} aria-hidden="true" /><em>{band}</em></span>)}</div>
    {coloniaFounder && (sites.some((s) => s.colonia)
      ? <p className="settle-colonia-key" data-testid="settle-colonia-key"><i className="settle-ring-gilt" aria-hidden="true" />{ringKey}</p>
      : <p className="settle-colonia-key none" data-testid="settle-colonia-none"><i className="settle-ring-empty" aria-hidden="true" />No site you know founds your Colonia Victrix. {COLONIA_SITE_RULE}</p>)}
  </div>;
  return <section ref={panel} className="map-lenses" data-lens={lens} data-overlays={overlaysOn.length ? 'on' : undefined} data-overlay-slot={isDocked ? undefined : 'map-tools'} data-docked={isDocked || undefined} data-compact={compact} data-chip={chip || undefined} data-open={compact && open} aria-label="Map options" onKeyDown={(e) => {
    if (compact && open && e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); close(); }
  }}>
    {compact && <button ref={toggle} type="button" className="lens-toggle" aria-label={chip ? `Lens: ${LENS_NAMES[lens]}` : undefined} aria-expanded={open} aria-controls={contentId} onClick={() => setOpen(!open)}>{chip ? 'Lens' : pins?.on ? 'Pinning' : <>Lens: {LENS_NAMES[lens]}</>}{overlaysOn.length > 0 && <span className="lens-toggle-overlays"> · {overlaysOn.map((o) => OVERLAY_NAMES[o]).join(', ')}</span>}</button>}
    <div id={contentId} className="lens-content" data-overlay-slot={phone && open ? 'map-inspector' : undefined} hidden={compact && !open} role={compact ? 'region' : undefined} aria-label={compact ? 'Choose map options' : undefined}>
    {compact && !phone && <div className="lens-sheet-head"><b>Choose map options</b><button className="btn quiet" aria-label="Close map options" onClick={close}>Close</button></div>}
    {/* A phone's Lens is a short sheet: its name and a bare close glyph, then one row of choices (the toggle hides). */}
    {phone && <div className="lens-sheet-head"><b>Map lens</b><button type="button" className="lens-sheet-close" aria-label="Close map options" onClick={close}>×</button></div>}
    <div className="lens-bar">
    <div role="radiogroup" aria-label="Map lens" className="lens-options" onKeyDown={(e) => {
      const step = ['ArrowRight', 'ArrowDown'].includes(e.key) ? 1 : ['ArrowLeft', 'ArrowUp'].includes(e.key) ? -1 : 0;
      if (!step && e.key !== 'Home' && e.key !== 'End') return;
      e.preventDefault();
      const index = e.key === 'Home' ? 0 : e.key === 'End' ? choices.length - 1 : (choices.indexOf(lens) + step + choices.length) % choices.length;
      onChange(choices[index]);
      e.currentTarget.querySelectorAll<HTMLButtonElement>('[role="radio"]')[index].focus();
    }}>
      {choices.map((id) => <button key={id} type="button" title={id === 'air' ? 'Air superiority' : undefined} role="radio" aria-checked={id === lens} tabIndex={id === lens ? 0 : -1} onClick={() => { onChange(id); if (compact) close(); }}>{LENS_NAMES[id]}</button>)}
    </div>
    {phone ? yieldsToggle : <Tip className="overlay-tip" placement="top" content={yieldsTooltip}>{yieldsToggle}</Tip>}
    {pinsToggle}
    </div>
    {/* On a phone the explanation is one plain line under the row, not a separate ⓘ to tap. With Settle chosen the
        sheet is about sites, so the line stays only as the key to icons already on the map. */}
    {phone && (overlays.yields || lens !== 'settle') && <p className="lens-note" data-testid="lens-note">{overlays.yields ? OVERLAY_LEGENDS.yields : 'Yields shows what each tile gives.'}</p>}
    {!isDocked && !phone && overlays.yields && <Tip placement="right" content={OVERLAY_HINTS.yields}><small className="lens-yield-line"><span className="lens-yield-key">{(['food', 'production', 'gold', 'science'] as const).filter((k) => (k !== 'production' || players.find((p) => p.id === me)?.faction !== 'Egypt') && (k !== 'gold' || players.find((p) => p.id === me)?.faction !== 'Inca')).map((k) => <YieldIcon key={k} k={k} size={13} />)}</span> {OVERLAY_LEGENDS.yields}</small></Tip>}
    {lens === 'air' && <div className="lens-legend" aria-live="polite">
      <p>{hasCoverage ? 'Blue shows your Fighter coverage. Deeper blue means more Fighters in reach. Each can fight once.' : 'No Fighters available for air superiority this turn.'}</p>
    </div>}
    {lens === 'settle' && <div className="lens-legend" aria-live="polite">
      <>
        {!persistentLegend && settleLegend}
        {best.length ? <><p className="settle-top-key" data-testid="settle-top-key">{settlerId === null ? 'Top three from your capital, marked on the map:' : coloniaBest ? `Top three Colonia sites for ${whose} veteran, marked on the map:` : `Top three for ${whose} ${founderName}, marked on the map:`}</p><div className="settle-recommendations" aria-label="Recommended settlement sites">{best.map((s) => <button className={`btn${s.colonia ? ' colonia' : ''}`} key={s.rank} data-settle-rank={s.rank} onClick={() => { if (compact) close(); onInspect(s.pos); }} aria-label={s.rank === 1 ? (s.colonia ? 'Inspect best Colonia site' : 'Inspect best spot') : `Inspect recommended site ${s.rank}`}>{s.rank === 1 ? (s.colonia ? 'Best Colonia site' : 'Best spot') : `#${s.rank}`}</button>)}</div></>
          // A Colonia founder is only ever pointed at Colonia sites, so ordinary spots nearby don't make this untrue.
          // Its sites are already known and ringed, so the way on is to walk toward one, not to explore.
          : <p>{coloniaFounder && sites.some((s) => s.colonia) ? 'No safe Colonia site within reach. Move closer to a gilt ring, or clear nearby threats.' : 'No safe spot within reach. Explore more or clear nearby threats.'}</p>}
        {pins?.on && pins.count > 0 && <button type="button" className="btn quiet pins-clear" onClick={pins.clear}>Remove all pins ({pins.count})</button>}
        {settlerId === null && !pins?.on && <p>Travel is counted from your capital. Train a Settler to count from where it is.</p>}
      </>
    </div>}
    </div>
    {persistentLegend && <div ref={legend} className="settle-persistent-legend" data-overlay-slot="map-tools-legend">{settleLegend}</div>}
  </section>;
}
