// The desktop-native frame: everything a desktop window draws on the map's edges. Three fixed places, the strip, the
// console and (only when a list is asked for) the rail (docs/design/desktop-native/02-spec.md, laws 1 and 2).
import { useCallback, useEffect, useState } from 'react';
import { useGame } from '../store';
import { Kbd } from '../ui/index';
import { Console } from './Console';
import { LegacyEndTurn, LegacyMenu, LegacyReadouts, LegacyThisTurn, LegacyTrainingLine, LegacyTurnTools } from './legacy';
import { Strip } from './Strip';
import './desktop.css';
import './legacy.css';

export default function DeskShell() {
  const view = useGame((s) => s.views?.[s.seat]);
  const selection = useGame((s) => s.selection);
  const [list, setList] = useState(false);
  const openList = useCallback(() => { useGame.getState().select(null); setList(true); }, []);
  const closeList = useCallback(() => setList(false), []);
  // The rail closes when something is selected: a selection's own list takes its place.
  useEffect(() => { if (selection) setList(false); }, [selection]);
  // Esc closes the rail before the game's own Esc (deselect, then the menu) sees the key.
  useEffect(() => {
    if (!list) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || e.defaultPrevented || document.querySelector('dialog[open], [data-game-overlay]')) return;
      e.preventDefault(); e.stopPropagation(); setList(false);
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, [list]);
  if (!view) return null;
  return (
    <div className="d-shell">
      <Strip view={view} menu={<LegacyMenu />} extras={<LegacyReadouts view={view} />} />
      {list && <aside className="d-rail d-chrome" aria-label="This turn" data-testid="desk-rail">
        <header><h3>This turn</h3><button type="button" className="d-link" onClick={closeList}>Close <Kbd>Esc</Kbd></button></header>
        <div className="d-rail-body"><LegacyThisTurn view={view} onDone={closeList} /></div>
      </aside>}
      <Console view={view} tools={<LegacyTurnTools />} turnExtra={<LegacyTrainingLine />} onOpenList={openList} />
      <LegacyEndTurn />
    </div>
  );
}
