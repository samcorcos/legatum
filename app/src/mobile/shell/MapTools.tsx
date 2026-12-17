// The map tools on the right edge above the Next plaque (02-spec.md, section 5, "Map tools"): the world map medallion,
// and Ping beside it only when a human teammate shares the game. The Lens medallion stands above them (the map's own
// LensSwitcher, styled in legacy.css). The world map opens as a sheet the width of the screen; a tap on it moves the
// map there and puts the sheet away. Its drawing is the minimap's own (map/Minimap.tsx::MinimapCanvas).
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { CrestMedallion } from '../../brand/ornaments';
import { feel } from '../../feel';
import { centerOnWorld } from '../../map/camera';
import { MinimapCanvas, MinimapLegend } from '../../map/Minimap';
import { useGame } from '../../store';
import { pingsFor } from '../../teamPing';
import { playerColor } from '../../theme';
import type { PlayerView } from '../../types';
import { Icon } from '../../ui/index';
import { LineIcon } from '../kit/lineIcons';

function WorldMap({ view, onClose }: { view: PlayerView; onClose: () => void }) {
  // Edge to edge, and no taller than leaves the top row and a strip of the map above the sheet.
  const [size, setSize] = useState({ w: 390, h: 300 });
  const later = useRef(0);
  useEffect(() => () => clearTimeout(later.current), []);
  useLayoutEffect(() => {
    const fit = () => setSize({ w: innerWidth, h: Math.max(160, innerHeight - 260) });
    fit();
    addEventListener('resize', fit);
    return () => removeEventListener('resize', fit);
  }, []);
  useEffect(() => {
    const close = (e: KeyboardEvent) => { if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); onClose(); } };
    window.addEventListener('keydown', close, true);
    return () => window.removeEventListener('keydown', close, true);
  }, [onClose]);
  return <>
    <div className="m-dim" aria-hidden="true" onClick={onClose} />
    <section className="m-fl m-sheet m-world" role="dialog" aria-label="World map" data-testid="world-map" data-game-overlay="">
      <header className="m-sh">
        <h2>World map</h2>
        <span className="m-mut">Tap to go there</span>
        <span className="m-grow" />
        <button type="button" className="m-x" aria-label="Close" data-testid="world-map-close" onClick={() => { feel.select(); onClose(); }}><Icon name="ui-cross" size={16} /></button>
      </header>
      {/* The sheet goes on the tap's click, not its pointerup: gone any earlier, the click lands on whatever was under
          it (the world map medallion, which would open it again). A drag sends no click, so it goes a moment after. */}
      <div className="m-world-map" onClick={() => { if (later.current) { clearTimeout(later.current); later.current = 0; onClose(); } }}>
        <MinimapCanvas view={view} maxW={size.w} maxH={size.h} label="Map of the known world. Tap to move the map there."
          onPick={(x, y, done, smooth) => {
            centerOnWorld(x, y, smooth);
            if (!done) return;
            feel.select();
            clearTimeout(later.current);
            later.current = window.setTimeout(() => { later.current = 0; onClose(); }, 400);
          }} />
      </div>
      <MinimapLegend />
    </section>
  </>;
}

function Ping({ view }: { view: PlayerView }) {
  const available = useGame((s) => s.canPing());
  const mode = useGame((s) => s.pingMode);
  const pings = useGame((s) => s.pings);
  if (!available) return null;
  const theirs = pingsFor(view, pings).filter((p) => p.from !== view.me);
  return <>
    <button type="button" className={`m-fl m-med m-ping${mode ? ' on' : ''}`} aria-pressed={mode} data-testid="ping-button"
      aria-label={mode ? 'Cancel ping' : 'Ping: mark a tile for your teammate'} onClick={() => { feel.select(); useGame.getState().setPingMode(!mode); }}>
      <LineIcon name="ping" size={20} />
    </button>
    {/* A teammate's live ping: their crest, one tap goes to it. */}
    {theirs.map((p) => {
      const from = view.players.find((x) => x.id === p.from);
      const name = from?.name ?? 'your teammate';
      return <button key={p.from} type="button" className="m-fl m-med m-ping-go" data-testid="ping-go" aria-label={`Go to ${name}'s ping`}
        onClick={() => { feel.select(); useGame.getState().jumpTo(p.hex); }}>
        {from ? <CrestMedallion faction={from.faction} color={playerColor(from.id)} size={30} /> : <LineIcon name="ping" size={20} />}
      </button>;
    })}
  </>;
}

export function MapTools({ view }: { view: PlayerView }) {
  const [open, setOpen] = useState(false);
  const close = useCallback(() => setOpen(false), []);
  return <>
    <div className="m-tools" data-testid="map-tools">
      <button type="button" className="m-fl m-med m-map" aria-label="World map" aria-haspopup="dialog" aria-expanded={open} data-overlay-slot="map-overview" data-testid="world-map-button"
        onClick={() => { feel.select(); setOpen(true); }}>
        <LineIcon name="map" size={20} />
      </button>
      <Ping view={view} />
    </div>
    {open && <WorldMap view={view} onClose={close} />}
  </>;
}
