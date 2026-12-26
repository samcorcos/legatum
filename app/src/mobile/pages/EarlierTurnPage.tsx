// Load an earlier turn on a phone (the menu's row; local games only): a page of the kept turns, newest first. The
// chosen turn is marked in ink, the dock says which turns are played again and that what was done in them (and any
// orders given this turn) is lost,
// and its one filled button goes back. The rules are the desktop dialog's (earlierTurns.ts).
import { useEffect, useState } from 'react';
import { calendarLabel } from '../../data';
import { earlierTurnForecast, earlierTurns, leavingTurn, NO_EARLIER_TURN, openEarlierTurn, ordersGiven, savedAgo, type AutosaveTurn } from '../../earlierTurns';
import { feel } from '../../feel';
import { currentCampaign, useGame } from '../../store';
import { Icon } from '../../ui/index';
import { Page } from '../kit/Page';
import './turnPages.css';

export function EarlierTurnPage({ current, onClose }: { /** The turn being left: the turns shown are earlier. */ current: number; onClose: () => void }) {
  const leaving = useGame((s) => leavingTurn(s.views?.[s.seat], current));
  const orders = useGame(ordersGiven);
  const [campaign] = useState(currentCampaign);
  const [turns, setTurns] = useState<AutosaveTurn[] | null>(null);
  const [chosen, setChosen] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [opening, setOpening] = useState(false);
  useEffect(() => {
    let live = true;
    void earlierTurns(campaign, current).then((list) => {
      if (!live) return;
      setTurns(list);
      setChosen(list[0]?.id ?? null);
    });
    return () => { live = false; };
  }, [campaign, current]);
  const pick = turns?.find((t) => t.id === chosen) ?? null;
  const goBack = async () => {
    if (!pick) return;
    setOpening(true);
    setProblem(null);
    feel.commit();
    const { ok, problem: why } = await openEarlierTurn(campaign, pick);
    if (ok) { onClose(); return; }
    setOpening(false);
    setProblem(why);
  };
  const dock = pick ? <>
    <p className="m-dock-note" data-testid="earlier-forecast">{earlierTurnForecast(pick.turn, current, orders)}</p>
    {problem && <p className="m-dock-note bad" role="alert">{problem}</p>}
    <button type="button" className="m-go" data-primary-action disabled={opening} onClick={() => void goBack()}>{opening ? 'Opening…' : `Go back to turn ${pick.turn}`}</button>
  </> : undefined;
  return (
    <Page modal title="Load an earlier turn" backLabel="Keep playing" onBack={() => { if (!opening) onClose(); }} dock={dock} className="m-earlier" testid="earlier-turn-page">
      {turns === null ? <p className="m-hint">Looking for saved turns…</p>
        : !turns.length ? <p className="m-empty" data-testid="earlier-none">{NO_EARLIER_TURN}</p>
        : <>
          <p className="m-hint">{leaving}</p>
          <ul className="m-rows" role="radiogroup" aria-label="Saved turns">
            {turns.map((t) => {
              const on = t.id === chosen;
              return <li key={t.id}>
                <button type="button" role="radio" aria-checked={on} className={`m-row m-pick${on ? ' on' : ''}`} disabled={opening}
                  onClick={() => { setChosen(t.id); setProblem(null); feel.select(); }}>
                  <span className="m-row-text"><span className="m-row-line"><b>Turn {t.turn}</b></span><small>{[calendarLabel(t.turn), savedAgo(t.savedAt)].filter(Boolean).join(' · ')}</small></span>
                  <span className="m-pick-mark" aria-hidden="true">{on && <Icon name="ui-check" size={14} />}</span>
                </button>
              </li>;
            })}
          </ul>
        </>}
    </Page>
  );
}
