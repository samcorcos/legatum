// The desktop-native frame: everything a desktop window draws on the map's edges. Three fixed places, the strip, the
// console and (only when a list is asked for) the rail (docs/design/desktop-native/02-spec.md, laws 1 and 2).
import { useCallback, useEffect, useState } from 'react';
import { useEmpire } from '../map/empire';
import { closePanel, openSection, useEmpirePanel } from '../map/empirePanelShown';
import { useGame } from '../store';
import { Kbd } from '../ui/index';
import { Console } from './Console';
import { LegacyCities, LegacyEndTurn, LegacyMenu, LegacyRace, LegacyReadouts, LegacyThisTurn, LegacyTrainingLine, LegacyTurnTools } from './legacy';
import { Strip } from './Strip';

export default function DeskShell() {
  const view = useGame((s) => s.views?.[s.seat]);
  const selection = useGame((s) => s.selection);
  // The rail shows one list at a time, and only when it is asked for.
  const [rail, setRail] = useState<'turn' | 'race' | null>(null);
  // It stands where the panel of sections does, so opening one closes the other. The Empire view keeps its panel: both lists are in its Overview.
  const show = useCallback((list: 'turn' | 'race') => {
    useGame.getState().select(null);
    if (useEmpire.getState().empire) { openSection('Overview'); return; }
    closePanel();
    setRail(list);
  }, []);
  const openTurn = useCallback(() => show('turn'), [show]), showRace = useCallback(() => show('race'), [show]);
  const openRace = useCallback(() => { if (rail === 'race') setRail(null); else show('race'); }, [rail, show]);
  const inEmpire = useEmpire((s) => s.empire), panel = useEmpirePanel((s) => s.beside) || inEmpire;
  useEffect(() => { if (panel) setRail(null); }, [panel]);
  const close = useCallback(() => setRail(null), []);
  // The rail closes when something is selected: a selection's own list takes its place.
  useEffect(() => { if (selection) setRail(null); }, [selection]);
  // Esc closes the rail before the game's own Esc (deselect, then the menu) sees the key.
  useEffect(() => {
    if (!rail) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || e.defaultPrevented || document.querySelector('dialog[open], [data-game-overlay], .lr-popover')) return;
      // An inline question (a seat's Remove or Open seat) takes the key first.
      if (e.target instanceof Element && e.target.closest('[role="alertdialog"]')) return;
      e.preventDefault(); e.stopPropagation(); setRail(null);
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, [rail]);
  if (!view) return null;
  return (
    <div className="d-shell">
      <Strip view={view} menu={<><LegacyCities /><LegacyMenu openRail={(page) => page === 'turn' ? openTurn() : showRace()} /></>} extras={<LegacyReadouts view={view} />} onOpenRace={openRace} />
      {rail && <aside className="d-rail d-chrome" aria-label={rail === 'race' ? 'Victory race' : 'This Turn'} data-testid="desk-rail" data-list={rail}>
        <header><h3>{rail === 'race' ? 'Victory race' : 'This Turn'}</h3><button type="button" className="d-link" onClick={close}>Close <Kbd>Esc</Kbd></button></header>
        <div className="d-rail-body">{rail === 'race' ? <LegacyRace /> : <LegacyThisTurn onDone={close} />}</div>
      </aside>}
      <Console view={view} tools={<LegacyTurnTools />} turnExtra={<LegacyTrainingLine />} onOpenList={openTurn} />
      <LegacyEndTurn />
    </div>
  );
}
