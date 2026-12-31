// Shared inline Raze loss confirmation: every Raze path shows the same losses, closes on Escape and
// starts with "Keep it" focused.
import { useEffect } from 'react';
import { RULES } from '../data';
import { backlashText, isOccupied, razeBacklash, razeCutShort } from '../limitedWars';
import { tombOnAfterOrders } from '../goalCities';
import { effectiveRazing, projectedPopulationForRaze, razeLossLines, razeLosses } from '../razeLosses';
import { useGame } from '../store';
import type { CityView, Order, PlayerView } from '../types';

export function RazeForecast({ turns, reward, occupied = false, burns }: { turns: number; reward: 'Gold' | 'Food' | null; occupied?: boolean; burns?: number }) {
  return <>
    {burns === undefined ? `Gone in ${turns} ${turns === 1 ? 'turn' : 'turns'}` : `Loses ${burns} population before Peace`}
    {reward && <> · <span className="raze-income">+{RULES.razeGoldPerPopulation} {reward} a turn</span></>}
    {occupied && burns === undefined && ' · counts as a conquest'}
  </>;
}

/** The Inca, with no city that can take the Food. */
const NO_FOOD_CITY = 'You gain no Food: no other city of yours can take it.';

interface Props {
  view: PlayerView;
  city: CityView;
  orders: readonly Order[];
  reward: 'Gold' | 'Food' | null;
  onCancel: () => void;
  onConfirm: () => void;
  disabled?: boolean;
}

export function RazeConfirm({ view, city, orders, reward, onCancel, onConfirm, disabled = false }: Props) {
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
  const cut = razeCutShort(view, city, turns);
  const razeGold = (cut ? cut.burns : projectedPop) * RULES.razeGoldPerPopulation;
  const losses = razeLosses(view, city, orders, client);
  const lossLines = razeLossLines(losses);
  const occupied = isOccupied(city);
  const burning = view.cities.filter((c) => c.id !== city.id && c.owner === view.me && isOccupied(c) && effectiveRazing(c, orders)
    && !razeCutShort(view, c, c.population));
  const conquest = cut ? null : razeBacklash(view, city, turns, burning.map((c) => ({ turns: c.population, from: c.occupied_from! })));

  return (
    <div className="raze-confirm" role="alertdialog" aria-label={`Raze ${city.name}?`} aria-modal="true" data-testid="raze-confirm">
      <p>
        <b>Raze {city.name}?</b>{' '}
        {cut ? `${cut.peace}, before the city is gone. It loses ${cut.burns} population.`
          : projectedPop <= 1
          ? 'It is destroyed at the end of this turn.'
          : `${occupied ? '' : 'Growth stops. '}It loses 1 population a turn and is destroyed in ${turnLabel}.`}
        {!cut && lossLines.length > 0 && ' It also destroys:'}
      </p>
      {!cut && lossLines.length > 0 && (
        <ul className="raze-loses">
          {lossLines.map((line, i) => (
            <li key={line} className={i < losses.works.length ? 'raze-vp' : undefined}>{line}</li>
          ))}
        </ul>
      )}
      {occupied && <p>{cut ? 'Your army must hold it until then.' : 'Your army must hold it until then. If you lose it or sign Peace first, the razing stops.'} You gain no land and no VP.</p>}
      {conquest && <p data-testid="raze-conquest"><b>Neighbours count it as a conquest.</b> {backlashText(view, conquest)}</p>}
      <p>{reward ? `+${razeGold} ${reward} in all${reward === 'Food' ? ', sent to your nearest city that is not occupied or being razed' : ''}.` : NO_FOOD_CITY}</p>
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
