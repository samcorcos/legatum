// Where to build (the old city panel's "Compare all N cities", ui/WhereToBuild.tsx): for one costly building, every city
// of yours as a row with its turns (progress already made counted), why one cannot build it yet, and Build here or
// Queue here. A city's name takes you to it. Opened from a build's detail (trays/BuildDetail.tsx, Compare). The turns
// and the orders are the shared ones (whereToBuild.ts): nothing here forecasts.
import { useEffect, useMemo } from 'react';
import { itemName } from '../../data';
import { feel } from '../../feel';
import { useGame } from '../../store';
import type { PlayerView, ProductionItem } from '../../types';
import { Icon } from '../../ui/index';
import { progressWord } from '../../ui/productionChoices';
import { siteOffers, turnsWord, whereNeedsTile, whereOrders, whereSummary, whereToBuild, type BuildSite } from '../../whereToBuild';
import { LineIcon } from '../kit/lineIcons';

/** "17 of 360 carried over": "360" stays with the word after it. */
const madeText = (s: BuildSite, cost: number) => `${s.stored}\u00a0of\u00a0${cost}\u00a0${progressWord(false, s.banked).replace(' ', '\u00a0')}`;

/** A site's second line, short: its turns and state, or why not. */
export function siteLine(s: BuildSite, cost: number): string {
  if (s.state === 'blocked' || s.state === 'elsewhere') return s.reason ?? 'Not here';
  if (s.short) return `${s.reason} · queued #${s.position}`;
  if (s.waits) return `Waits for the Royal Tomb${s.state === 'queued' || s.pending ? ` · queued #${s.position}` : s.stored > 0 ? ` · ${madeText(s, cost)}` : ''}`;
  const parts = [s.turns === null ? 'No output' : turnsWord(s.turns)];
  if (s.state === 'later') parts.push('once researched');
  else if (s.state === 'building') parts.push(s.pending ? 'chosen, starts at turn end' : 'building it now');
  else if (s.state === 'queued') parts.push(`queued #${s.position}`);
  else if (s.stored > 0) parts.push(madeText(s, cost));
  if (s.replaces) parts.push(`pauses ${s.replaces}`);
  else if (s.idle && s.state === 'ready') parts.push('city is idle');
  return parts.join(' · ');
}

export function WherePage({ item, here, view, onClose }: { item: ProductionItem; here: number; view: PlayerView; onClose: () => void }) {
  const orders = useGame((s) => s.orders[s.seat]);
  const editOrders = useGame((s) => s.editOrders);
  const w = useMemo(() => whereToBuild(view, item, orders ?? []), [view, item, orders]);
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const name = itemName(item, faction);
  const tile = whereNeedsTile(item);
  useEffect(() => {
    // Capture phase, ahead of the map's Escape, which would put the whole city away.
    const esc = (e: KeyboardEvent) => { if (e.key === 'Escape' && !e.defaultPrevented) { e.preventDefault(); e.stopImmediatePropagation(); onClose(); } };
    window.addEventListener('keydown', esc, true);
    return () => window.removeEventListener('keydown', esc, true);
  }, [onClose]);
  const order = (s: BuildSite, mode: 'build' | 'queue') => {
    editOrders((list, current) => whereOrders(list, current, s.cityId, item, mode), 'queue');
    feel.commit();
  };
  const goTo = (s: BuildSite) => { useGame.getState().select({ kind: 'city', id: s.cityId }, true); feel.select(); };
  const summary = whereSummary(w, here);
  return <>
    <div className="m-dim" aria-hidden="true" onClick={onClose} />
    <section className="m-fl m-sheet m-where" role="dialog" aria-label={`Where to build ${name}`} data-testid="where-page" data-game-overlay="">
      <header className="m-unit-head">
        <button type="button" className="m-x m-back" aria-label="Back" data-testid="where-back" onClick={onClose}><LineIcon name="back" size={20} /></button>
        <span className="m-unit-who">
          <h2>Where to build</h2>
          <span className="m-mut">{name}</span>
        </span>
      </header>
      <p className="m-where-sum" data-testid="where-line">{summary.text}</p>
      <div className="m-sheet-body">
        <ul className="m-rows" aria-label={`Where to build ${name}`}>
          {w.sites.map((s) => {
            const offers = siteOffers(w, s);
            const can = !view.finished && (offers.build || offers.queue);
            return <li key={s.cityId} data-testid="where-row" data-city={s.cityId} data-state={s.state}><div className={`m-row${can ? '' : ' quiet'}`}>
              <button type="button" className="m-where-city" aria-label={`Go to ${s.name}`} onClick={() => goTo(s)}>
                <span className="m-row-art m-emblem"><Icon name="city" size={18} /></span>
                <span className="m-row-text"><span className="m-row-line"><b>{s.name}</b></span><small>{siteLine(s, w.cost)}</small></span>
              </button>
              {can && (tile
                ? <button type="button" className="m-btn" aria-label={`Choose the tile in ${s.name}`} onClick={() => goTo(s)}>Tile</button>
                : <>
                  {offers.queue && <button type="button" className="m-btn" aria-label={`Queue ${name} in ${s.name}`} data-testid="where-queue" onClick={() => order(s, 'queue')}>Queue</button>}
                  {offers.build && <button type="button" className="m-btn" aria-label={`Build ${name} in ${s.name}`} data-testid="where-build" onClick={() => order(s, 'build')}>Build</button>}
                </>)}
            </div></li>;
          })}
        </ul>
      </div>
    </section>
  </>;
}
