// The charts during play, opened from the Rivals table: the game report's own charts and statistics, up to the last
// turn. An empire you have not met shows only its VP, as on the table.
import { useId, useMemo, useRef, useState } from 'react';
import { liveCharts } from '../postgame';
import type { PlayerId, PlayerView } from '../types';
import { GrowthTab, RaceTab, ReportTabs, StatsTab, TABS, type Tab } from './PostGameReport';
import { useModalDialog } from './useModalDialog';
import './gameOver.css';

const LIVE_TABS = TABS.filter((t) => t.id === 'race' || t.id === 'growth' || t.id === 'stats');

export function ChartsDialog({ view, neutral, onClose }: { view: PlayerView; neutral: boolean; onClose(): void }) {
  const title = useId();
  const first = useRef<HTMLButtonElement>(null);
  const pg = useMemo(() => liveCharts(view, { neutral }), [view, neutral]);
  const [tab, setTab] = useState<Tab>('race');
  const [focus, setFocus] = useState<PlayerId | null>(null);
  const { dialogProps } = useModalDialog({ onClose, initialFocus: first, restoreFocus: true, trapKeys: true, backdrop: 'pointerdown' });
  if (!pg) return null;
  const chart = { pg, view, focus, onFocus: setFocus };
  return <dialog {...dialogProps} className="modal gameover go-end go-report pg-live" data-testid="charts-dialog" data-game-overlay="" aria-labelledby={title}>
    <div className="pg">
      <header className="pg-live-head">
        <h2 id={title}>Charts</h2>
        <ReportTabs tabs={LIVE_TABS} active={tab} onPick={setTab} firstRef={first} />
        <button type="button" className="btn quiet" onClick={onClose}>Close <kbd>Esc</kbd></button>
      </header>
      <div className="pg-body">
        {tab === 'growth' ? <GrowthTab {...chart} /> : tab === 'stats' ? <StatsTab pg={pg} playTime={null} live /> : <RaceTab {...chart} />}
      </div>
    </div>
  </dialog>;
}
