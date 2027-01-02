// The page's part of the Empire map (`empire.ts`), an experiment: the two buttons, which never move, and the side panel, which
// slides in last. The panel follows the zoom itself, so it is moved by the map's own frame and not by a clock.
// The same panel stands beside the close and the 2D map, where the player opens and closes it (`empirePanelShown.ts`).
import { useEffect, useRef } from 'react';
import { empireLockText, useEmpireOpen } from '../empireUnlock';
import { useCombatFx } from '../feel';
import { isGodView, isReadOnlyObserver, useGame } from '../store';
import { decisionHex } from '../turnFlow';
import { useEmpireNew, useIntroducing } from '../ui/empireIntro';
import { Tip } from '../ui/Tip';
import { useCoarsePointer } from '../ui/useCoarsePointer';
import { followShare, goTo, PANEL_W, panelWidth, setPanelWidth, useEmpire, WIDE_W } from './empire';
import { EmpirePanel } from './EmpirePanel';
import { closePanel, handOver, openSection, resetPanel, sectionsNow, slide, takeKeys, useEmpirePanel, useWideFits, watchTheMap } from './empirePanelShown';
import { stage, STAGES } from './empireStages';
import './empire.css';

/** The two map buttons stand beside the panel as far as it is out (`k`), and where the close map has them once it is gone, however wide it was. */
const placeButtons = (game: HTMLElement, k: number) => game.style.setProperty('--ep-beside', `${Math.round(PANEL_W + (panelWidth() - PANEL_W) * k)}px`);

export function EmpireView() {
  const { ready, empire } = useEmpire();
  const shown = useEmpirePanel((s) => s.shown);
  const view = useGame((s) => s.views?.[s.seat] ?? null), watching = useGame(isReadOnlyObserver);
  const panel = useRef<HTMLElement>(null), drawn = useRef(0);
  const draw = useRef<() => void>(() => {});
  useEffect(() => {
    let share = 0;
    const paint = () => {
      const node = panel.current, game = node?.closest<HTMLElement>('.game');
      if (!node || !game) return;
      const k = Math.max(stage(share, ...STAGES.panel), slide.k);
      node.style.transform = `translate3d(${((1 - k) * (panelWidth() + 16)).toFixed(2)}px, 0, 0)`;
      node.style.visibility = k ? 'visible' : 'hidden';
      drawn.current = k;
      placeButtons(game, k);
      if (useEmpirePanel.getState().shown !== k > 0) useEmpirePanel.setState({ shown: k > 0 });
      // What only the map needs makes room: the small map, the race under which the panel comes in, and This Turn, which is part of the panel.
      const less = 1 - Math.max(stage(share, 0.5, STAGES.panel[0]), slide.k);
      for (const part of game.querySelectorAll<HTMLElement>('.minimap, .right-sidebar .vp, .right-sidebar .turn-details')) {
        part.style.opacity = share || slide.k ? String(less) : '';
        part.style.visibility = less ? '' : 'hidden';
      }
      // `shown`: This Turn has just been drawn again beside the turn button.
    };
    draw.current = paint;
    return followShare((e) => {
      share = e;
      if (e === 1 && useEmpirePanel.getState().beside) handOver();
      paint();
    });
  }, [ready, shown, !!view]);
  // Beside a map it comes in and goes by itself.
  const beside = useEmpirePanel((s) => s.beside);
  useEffect(() => {
    const from = slide.k, to = beside ? 1 : 0, began = performance.now(), still = matchMedia('(prefers-reduced-motion: reduce)').matches;
    let frame = 0;
    const step = (t: number) => {
      const k = still ? 1 : Math.max(0, Math.min(1, (t - began) / 180));
      slide.k = from + (to - from) * k * k * (3 - 2 * k);
      draw.current();
      if (k < 1) frame = requestAnimationFrame(step);
    };
    if (from !== to) step(began); else draw.current();
    return () => cancelAnimationFrame(frame);
  }, [beside]);
  useEffect(() => { if (shown && beside) takeKeys(); }, [shown, beside]);
  useEffect(watchTheMap, []);
  // Another game starts with the panel as it first was.
  const client = useGame((s) => s.client);
  useEffect(() => () => { resetPanel(); setPanelWidth(PANEL_W); }, [client]);
  // Every column of Cities, Army, or the Diplomacy Relations table takes a wider panel. The map makes room as it grows, in the same frame.
  const god = useGame(isGodView), fits = useWideFits(), diploTeam = useGame((s) => s.diplomacyTeam);
  const wide = useEmpirePanel((s) => s.wide && (s.section === 'Cities' || s.section === 'Army' || (s.section === 'Diplomacy' && !!s.relations && diploTeam === null))) && fits && !god;
  useEffect(() => {
    const from = panelWidth(), to = wide ? WIDE_W : PANEL_W, began = performance.now(), still = !shown || matchMedia('(prefers-reduced-motion: reduce)').matches;
    let frame = 0;
    const step = (t: number) => {
      const k = still ? 1 : Math.max(0, Math.min(1, (t - began) / 240)), w = Math.round(from + (to - from) * k * k * (3 - 2 * k));
      setPanelWidth(w);
      const game = panel.current?.closest<HTMLElement>('.game');
      game?.style.setProperty('--ep-w', `${w}px`);
      if (game) placeButtons(game, drawn.current);
      if (k < 1) frame = requestAnimationFrame(step);
    };
    if (from !== to) step(began);
    else panel.current?.closest<HTMLElement>('.game')?.style.setProperty('--ep-w', `${to}px`);
    return () => cancelAnimationFrame(frame);
  }, [wide, shown]);
  // The turn button keeps its place over the panel's foot, however tall it is.
  useEffect(() => {
    const dock = panel.current?.closest('.game')?.querySelector<HTMLElement>('.turn-action-dock');
    if (!shown || !dock) return;
    const watch = new ResizeObserver(() => panel.current?.style.setProperty('--ep-dock', `${dock.offsetHeight}px`));
    watch.observe(dock);
    return () => watch.disconnect();
  }, [shown]);
  // A tile is picked on the close map: placing a wonder, buying a tile, aiming a unit or an aircraft.
  const picking = useGame((s) => !!s.place || !!s.air.what || s.mode !== 'normal');
  useEffect(() => {
    const s = useGame.getState(), at = decisionHex(s.views?.[s.seat], s.selection);
    if (picking && empire && at) s.jumpTo(at);
  }, [picking]); // eslint-disable-line react-hooks/exhaustive-deps
  const touch = useCoarsePointer(), open = useEmpireOpen(), fresh = useEmpireNew(), introducing = useIntroducing(), moves = useCombatFx((s) => s.enabled);
  // A game gone back to an earlier Age has no Overview beside its map.
  const gone = beside && !open && useEmpirePanel.getState().section === 'Overview';
  useEffect(() => { if (gone) closePanel(); }, [gone]);
  // From one empire's cities or army to God view, which has neither.
  useEffect(() => { if (god && !sectionsNow('Overview', true, true).includes(useEmpirePanel.getState().section)) openSection('Overview'); }, [god]);
  const ask = useEmpirePanel((s) => s.ask);
  useEffect(() => {
    if (!ask) return;
    const done = () => useEmpirePanel.setState({ ask: undefined });
    if (!god) { done(); return; }
    const timer = setTimeout(done, 4000);
    return () => clearTimeout(timer);
  }, [ask, god]);
  if (!view) return null;
  return (
    <>
      {ask && god && <div className="toast pick-empire" role="status" data-testid="pick-an-empire">{ask}</div>}
      {ready && <div className="empire-switch" role="group" aria-label="Map view" data-tip-avoid>
        <button type="button" aria-pressed={!empire} aria-keyshortcuts={empire ? 'M' : undefined} title={empire && !touch ? 'Back to the close view (M)' : undefined} onClick={() => goTo(false)}>Tactical</button>
        {open ? <button type="button" data-testid="empire-view-button" aria-pressed={empire} aria-keyshortcuts={empire ? undefined : 'M'} title={!empire && !touch ? 'All the land you have explored, and your whole empire (M)' : undefined} data-new={fresh || introducing ? moves ? 'moves' : 'still' : undefined} onClick={() => goTo(true)}>Empire</button>
          : <Tip className="empire-locked" placement="top" content={empireLockText(view)}>
            <svg width="11" height="11" viewBox="0 0 12 12" aria-hidden="true"><path d="M3.5 5V3.5a2.5 2.5 0 0 1 5 0V5" fill="none" stroke="currentColor" strokeWidth="1.3" /><rect x="2" y="5" width="8" height="6" rx="0.8" fill="currentColor" /></svg>
            Empire<span className="sr-only">, locked</span>
          </Tip>}
      </div>}
      <aside ref={panel} className="empire-panel" aria-label={watching ? 'Empire' : 'Your empire'} aria-hidden={!empire && !beside} data-beside={beside || undefined} data-dismissible={beside ? 'panel' : undefined}>
        {shown && <EmpirePanel view={view} only={(section) => sectionsNow(section, open, god)} onClose={beside ? closePanel : undefined} />}
      </aside>
    </>
  );
}
