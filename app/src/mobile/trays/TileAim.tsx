// The aim tray (docs/design/phone-native/02-spec.md, section 8, Tile choices): while a tile is chosen on the map for one
// of your cities (a tile to buy, a world wonder's site) the city tray steps back to this one short tray. The map prices
// the tiles; a tap previews one, and this tray names it with its price and what it adds or gives up. A second tap on
// the tile, or the one filled button, orders it (map/tilePickers.ts::pickerClick). The advisor's ring stays on its tile.
import { useEffect } from 'react';
import { pickerClick } from '../../map/tilePickers';
import { useGame } from '../../store';
import type { CityView, PlayerView } from '../../types';
import { Amounts } from '../../ui/Amounts';
import { Icon, YieldIcon } from '../../ui/index';
import { tileAim } from './tileAimText';

const cancel = () => useGame.getState().set({ place: null });

export function TileAim({ city, view }: { city: CityView; view: PlayerView }) {
  const place = useGame((s) => s.place)!;
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const errors = useGame((s) => s.errors[s.seat]) ?? [];
  useEffect(() => {
    const esc = (e: KeyboardEvent) => { if (e.key === 'Escape' && !e.defaultPrevented) { e.preventDefault(); cancel(); } };
    window.addEventListener('keydown', esc, true);
    return () => window.removeEventListener('keydown', esc, true);
  }, []);
  const aim = tileAim(view, city, place, orders, errors);
  const confirm = () => {
    const at = useGame.getState().place?.preview;
    if (at) pickerClick(at, true);
  };
  return (
    <section className="m-fl m-tray m-aim-tray" data-testid="city-placement" data-previewed={aim.confirm ? '' : undefined} aria-label={aim.title}>
      <div className="m-aim">
        <p>
          <span className="m-aim-title" data-testid="aim-title"><span>{aim.title}</span>
            {aim.price !== null && <b className="m-aim-price" data-testid="aim-price"><YieldIcon k="gold" size={14} />{aim.price.toLocaleString('en-US')}</b>}</span>
          <small className={aim.short ? 'm-neg' : undefined} data-testid="aim-sub"><Amounts text={aim.sub} /></small>
        </p>
        {aim.confirm ? <>
          <button type="button" className="m-btn pri" data-testid="aim-confirm" disabled={!aim.ready} onClick={confirm}>{aim.confirm}</button>
          <button type="button" className="m-x" aria-label="Cancel" data-testid="city-placement-cancel" onClick={cancel}><Icon name="ui-cross" size={16} /></button>
        </> : <button type="button" className="m-btn" data-testid="city-placement-cancel" onClick={cancel}>Cancel</button>}
      </div>
    </section>
  );
}
