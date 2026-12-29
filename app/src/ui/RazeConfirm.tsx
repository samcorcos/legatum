// Shared inline Raze loss confirmation (used by CityPanel's annexed Raze block and
// CityProvinces' Pending / Occupied Raze actions so every Raze path shows identical losses,
// Escape dismissal, and focused "Keep it").
import { useEffect } from 'react';
import { RULES } from '../data';
import { tombOnAfterOrders } from '../goalCities';
import { projectedPopulationForRaze, razeLossLines, razeLosses, razeWorkText } from '../razeLosses';
import { useGame } from '../store';
import type { CityView, Order, PlayerView } from '../types';

export function RazeForecast({ turns, noGold }: { turns: number; noGold: boolean }) {
  return <>
    Gone in {turns} {turns === 1 ? 'turn' : 'turns'}
    {!noGold && <> · <span className="raze-income">+{RULES.razeGoldPerPopulation} Gold a turn</span></>}
  </>;
}

interface Props {
  view: PlayerView;
  city: CityView;
  orders: readonly Order[];
  noGold: boolean;
  onCancel: () => void;
  onConfirm: () => void;
  disabled?: boolean;
}

export function RazeConfirm({ view, city, orders, noGold, onCancel, onConfirm, disabled = false }: Props) {
  const client = useGame((s) => s.client);
  // Subscribe to forecastTick so online aircraft loss counts update if they arrive after opening.
  useGame((s) => s.forecastTick);
  useEffect(() => {
    const close = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        event.stopPropagation();
        onCancel();
      }
    };
    window.addEventListener('keydown', close);
    return () => window.removeEventListener('keydown', close);
  }, [onCancel]);

  const tombOn = tombOnAfterOrders(view, orders);
  const projectedPop = projectedPopulationForRaze(city, orders, tombOn, view);
  const turns = Math.max(1, projectedPop);
  const turnLabel = turns === 1 ? '1 turn' : `${turns} turns`;
  const razeGold = projectedPop * RULES.razeGoldPerPopulation;
  const losses = razeLosses(view, city, orders, client);
  const lossLines = razeLossLines(losses);
  const razeWorks = [...losses.works, ...losses.goals].map(razeWorkText);

  return (
    <div className="raze-confirm" role="alertdialog" aria-label={`Raze ${city.name}?`} aria-modal="true" data-testid="raze-confirm">
      <p>
        <b>Raze {city.name}?</b>{' '}
        {projectedPop <= 1
          ? 'It is destroyed at the end of this turn.'
          : `Growth stops. It loses 1 population a turn and is destroyed in ${turnLabel}.`}
        {lossLines.length > 0 && ' It also destroys:'}
      </p>
      {lossLines.length > 0 && (
        <ul className="raze-loses">
          {lossLines.map((line, i) => (
            <li key={line} className={i < razeWorks.length ? 'raze-vp' : undefined}>{line}</li>
          ))}
        </ul>
      )}
      {!noGold && <p>+{razeGold} Gold in all.</p>}
      <div className="raze-buttons">
        <button type="button" className="btn" data-testid="raze-keep" autoFocus onClick={onCancel}>
          Keep it
        </button>
        <button type="button" className="btn danger" data-testid="raze-confirm-go" disabled={disabled} onClick={onConfirm}>
          Raze {city.name}
        </button>
      </div>
    </div>
  );
}
