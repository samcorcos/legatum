// Sparklines and interactive 20-turn price + volume charts for the world market (#5361).
import { useId, useState, type KeyboardEvent } from 'react';
import { empireOfPlayer } from '../empires';
import { formatMarketDelta, formatMarketPrice, marketMetrics, priceSeries, RECENT_ACTIVITY_TURNS, type PricePoint } from '../marketHistory';
import { upperFirst } from '../plural';
import { withThe } from '../resources';
import { thousands } from '../score';
import { isReadOnlyObserver, useGame } from '../store';
import type { MarketView, PlayerView } from '../types';
import { useCoarsePointer } from './useCoarsePointer';

const toneClass = (d: -1 | 0 | 1) => (d > 0 ? 'up' : d < 0 ? 'down' : 'flat');

/** Compact inline 20-turn sparkline for one row of the Trade list. */
export function MarketSparkline({ row, turn }: { row: MarketView; turn: number }) {
  const series = priceSeries(row, turn);
  const metrics = marketMetrics(row, turn, series);
  const W = 46, H = 18, padY = 2.5;
  const prices = series.map((p) => p.price);
  const all = metrics.baseBuy !== null ? [...prices, metrics.baseBuy] : prices;
  const rawMin = Math.min(...all), rawMax = Math.max(...all);
  // Keep a small minimum span so tiny 1–2% ripples read gently rather than looking like a crash.
  const mid = (rawMin + rawMax) / 2 || 100;
  const span = Math.max(rawMax - rawMin, Math.max(20, mid * 0.14));
  const lo = mid - span / 2, hi = mid + span / 2;
  const xAt = (i: number) => (series.length <= 1 ? W / 2 : 1 + (i / (series.length - 1)) * (W - 2));
  const yAt = (v: number) => padY + (1 - (v - lo) / (hi - lo)) * (H - padY * 2);
  const pts = series.map((p, i) => `${xAt(i).toFixed(1)},${yAt(p.price).toFixed(1)}`).join(' ');
  const lastPrice = series[series.length - 1]?.price ?? row.buy_price;
  const lastX = xAt(series.length - 1), lastY = yAt(lastPrice);
  const baseY = metrics.baseBuy !== null ? yAt(metrics.baseBuy) : null;
  const tone = toneClass(metrics.direction);

  return (
    <svg className={`market-spark ${tone}`} width={W} height={H} viewBox={`0 0 ${W} ${H}`} aria-hidden="true" data-testid={`market-spark-${row.kind}`}>
      {baseY !== null && <line className="market-spark-base" x1={0} x2={W} y1={baseY} y2={baseY} />}
      {series.length > 1 && <polyline className="market-spark-line" points={pts} fill="none" />}
      <circle className="market-spark-dot" cx={lastX} cy={lastY} r={1.8} />
    </svg>
  );
}

/** One turn's traders as short plain words: "Rome bought 30, Egypt sold 10". */
function tradersText(view: PlayerView, pt: PricePoint, watching: boolean): string {
  const name = (id: number | null) =>
    (id === null ? (watching ? 'An empire not met yet' : 'An empire you have not met') : id === view.me && !watching ? 'You' : upperFirst(withThe(empireOfPlayer(view, id))));
  return [...pt.trades]
    .sort((a, b) => Math.abs(b[1]) - Math.abs(a[1]))
    .map(([id, amount]) => `${name(id)} ${amount > 0 ? 'bought' : 'sold'} ${thousands(Math.abs(amount))}`)
    .join(', ');
}

/** Price strip shown inside the price history card: Buy, Sell, Normal, % vs normal and recent move. */
export function MarketPriceStrip({ row, turn }: { row: MarketView; turn: number }) {
  const m = marketMetrics(row, turn);
  const vsBaseLabel = m.vsBasePct === null ? null
    : m.vsBasePct === 0 ? 'At normal'
      : `${m.vsBasePct > 0 ? '+' : '−'}${Math.abs(m.vsBasePct)}% vs normal`;
  const vsBaseTone = m.vsBasePct === null || m.vsBasePct === 0 ? 'flat' : m.vsBasePct > 0 ? 'up' : 'down';
  const moveLabel = m.lastDelta !== 0
    ? { dir: m.lastDelta > 0 ? 'up' : 'down', text: `${m.lastDelta > 0 ? '▲' : '▼'} ${formatMarketDelta(m.lastDelta)} last turn` }
    : m.recentDelta !== 0
      ? { dir: m.recentDelta > 0 ? 'up' : 'down', text: `${m.recentDelta > 0 ? '▲' : '▼'} ${formatMarketDelta(m.recentDelta)} in ${RECENT_ACTIVITY_TURNS} turns` }
      : null;
  return (
    <div className="market-strip" data-testid="market-price-strip">
      <div className="market-strip-prices">
        <span>Buy <b>{formatMarketPrice(row.buy_price)}</b></span>
        <span>Sell <b>{formatMarketPrice(row.sell_price)}</b></span>
        {m.baseBuy !== null && <span className="market-strip-norm">Normal {formatMarketPrice(m.baseBuy)}</span>}
      </div>
      <div className="market-strip-badges">
        {vsBaseLabel && <span className={`market-pill ${vsBaseTone}`} data-testid="market-vs-base">{vsBaseLabel}</span>}
        {moveLabel && <span className={`market-pill ${moveLabel.dir}`} data-testid="market-move-badge">{moveLabel.text}</span>}
      </div>
    </div>
  );
}

/** Interactive 20-turn price and buy/sell volume chart for one material. */
export function MarketPriceChart({ view, row }: { view: PlayerView; row: MarketView }) {
  const watching = useGame(isReadOnlyObserver);
  const touch = useCoarsePointer();
  const [hovered, setHovered] = useState<number | null>(null);
  const [pinned, setPinned] = useState<number | null>(null);
  const gradId = useId();
  const series = priceSeries(row, view.turn);
  const m = marketMetrics(row, view.turn, series);
  const tone = toneClass(m.direction);

  const W = 288, H = 96, padL = 30, padR = 6, padT = 8, plotH = 58, volTop = 70, volH = 20;
  const plotW = W - padL - padR;

  const prices = series.map((p) => p.price);
  const all = m.baseBuy !== null ? [...prices, m.baseBuy] : prices;
  const rawMin = Math.min(...all), rawMax = Math.max(...all);
  const mid = (rawMin + rawMax) / 2 || 100;
  const span = Math.max(rawMax - rawMin, Math.max(40, mid * 0.2));
  const lo = Math.max(0, mid - span / 2), hi = lo + span;

  const xAt = (i: number) => (series.length <= 1 ? padL + plotW / 2 : padL + (i / (series.length - 1)) * plotW);
  const yAt = (v: number) => padT + (1 - (v - lo) / (hi - lo)) * plotH;
  const baseY = m.baseBuy !== null ? yAt(m.baseBuy) : null;
  const lastPrice = series[series.length - 1]?.price ?? row.buy_price;

  const linePoints = series.map((p, i) => `${xAt(i).toFixed(1)},${yAt(p.price).toFixed(1)}`).join(' ');
  const areaPoints = series.length > 1
    ? `${xAt(0).toFixed(1)},${(padT + plotH).toFixed(1)} ${linePoints} ${xAt(series.length - 1).toFixed(1)},${(padT + plotH).toFixed(1)}`
    : '';

  const maxVol = Math.max(1, ...series.map((p) => Math.max(p.bought, p.sold)));
  const volMid = volTop + volH / 2;
  const barW = Math.max(3, Math.min(9, plotW / Math.max(1, series.length) - 2));
  const chosen = pinned ?? hovered;
  const activeIdx = chosen !== null && chosen >= 0 && chosen < series.length ? chosen : null;
  const activePt = activeIdx !== null ? series[activeIdx]! : null;

  const onKeyDown = (e: KeyboardEvent<SVGSVGElement>) => {
    if (!series.length) return;
    if (e.key === 'ArrowLeft') {
      e.preventDefault();
      setPinned((cur) => Math.max(0, (cur ?? activeIdx ?? series.length) - 1));
    } else if (e.key === 'ArrowRight') {
      e.preventDefault();
      setPinned((cur) => (cur === null && activeIdx === null ? series.length - 1 : Math.min(series.length - 1, (cur ?? activeIdx ?? -1) + 1)));
    } else if (e.key === 'Escape' && pinned !== null) {
      e.preventDefault();
      e.stopPropagation();
      setPinned(null);
    }
  };

  const pulseSummary = () => {
    if (m.recentBought > 0 || m.recentSold > 0) {
      const parts: string[] = [];
      if (m.recentBought > 0) parts.push(`${thousands(m.recentBought)} bought`);
      if (m.recentSold > 0) parts.push(`${thousands(m.recentSold)} sold`);
      return `Last ${RECENT_ACTIVITY_TURNS} turns: ${parts.join(', ')}.`;
    }
    if (m.windowBought > 0 || m.windowSold > 0) {
      const parts: string[] = [];
      if (m.windowBought > 0) parts.push(`${thousands(m.windowBought)} bought`);
      if (m.windowSold > 0) parts.push(`${thousands(m.windowSold)} sold`);
      return `Last ${series.length} turns: ${parts.join(', ')}.`;
    }
    return 'No trades in the last 20 turns.';
  };

  const turnLabel = (t: number) => (t === view.turn - 1 ? 'Last turn' : `Turn ${t}`);

  return (
    <section className="market-chart" aria-label={`${row.kind} price history`} data-testid="market-chart">
      <div className="market-chart-head">
        <h4>Price history ({series.length} turns)</h4>
        <span className="market-chart-legend"><i className="up" />Bought <i className="down" />Sold</span>
      </div>

      <MarketPriceStrip row={row} turn={view.turn} />

      <svg
        className={`market-svg ${tone}`}
        viewBox={`0 0 ${W} ${H}`}
        role="img"
        tabIndex={0}
        aria-label={`${row.kind} buy price over the last ${series.length} turns: currently ${formatMarketPrice(lastPrice)} Gold`}
        onPointerLeave={(e) => { if (e.pointerType === 'mouse' || !e.pointerType) setHovered(null); }}
        onKeyDown={onKeyDown}
      >
        <defs>
          <linearGradient id={gradId} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" className="market-area-top" />
            <stop offset="100%" className="market-area-bottom" />
          </linearGradient>
        </defs>

        {/* Price range labels and subtle grid */}
        <line className="market-grid" x1={padL} x2={W - padR} y1={padT} y2={padT} />
        <line className="market-grid" x1={padL} x2={W - padR} y1={padT + plotH} y2={padT + plotH} />
        <text className="market-axis" x={padL - 4} y={padT + 4} textAnchor="end">{formatMarketPrice(hi)}</text>
        <text className="market-axis" x={padL - 4} y={padT + plotH} textAnchor="end">{formatMarketPrice(lo)}</text>

        {/* Normal starting price reference line */}
        {baseY !== null && <line className="market-base-line" x1={padL} x2={W - padR} y1={baseY} y2={baseY} />}

        {/* Shaded area and price curve */}
        {areaPoints && <polygon points={areaPoints} fill={`url(#${gradId})`} />}
        {series.length > 1 && <polyline className="market-line" points={linePoints} fill="none" />}

        {/* Volume baseline and buy (green up) / sell (red down) bars */}
        <line className="market-vol-zero" x1={padL} x2={W - padR} y1={volMid} y2={volMid} />
        {series.map((pt, i) => {
          const cx = xAt(i);
          const bH = pt.bought > 0 ? Math.max(2, (pt.bought / maxVol) * (volH / 2)) : 0;
          const sH = pt.sold > 0 ? Math.max(2, (pt.sold / maxVol) * (volH / 2)) : 0;
          return (
            <g key={pt.turn}>
              {bH > 0 && <rect className="market-vol-buy" x={cx - barW / 2} y={volMid - bH} width={barW} height={bH} rx={1} />}
              {sH > 0 && <rect className="market-vol-sell" x={cx - barW / 2} y={volMid} width={barW} height={sH} rx={1} />}
            </g>
          );
        })}

        {/* Active hover crosshair or latest point dot */}
        {activePt !== null && activeIdx !== null ? (
          <>
            <line className="market-crosshair" x1={xAt(activeIdx)} x2={xAt(activeIdx)} y1={padT} y2={volTop + volH} />
            <circle className="market-dot" cx={xAt(activeIdx)} cy={yAt(activePt.price)} r={3.2} />
          </>
        ) : (
          <circle className="market-dot" cx={xAt(series.length - 1)} cy={yAt(lastPrice)} r={2.6} />
        )}

        {/* Interactive turn columns */}
        {series.map((pt, i) => {
          const step = series.length > 1 ? plotW / (series.length - 1) : plotW;
          const x = Math.max(padL, xAt(i) - step / 2);
          const w = Math.min(W - padR - x, i === 0 || i === series.length - 1 ? step / 2 + 2 : step);
          return (
            <rect
              key={pt.turn}
              className="market-hit"
              x={x}
              y={padT}
              width={Math.max(4, w)}
              height={H - padT}
              onPointerEnter={(e) => { if (e.pointerType === 'mouse') setHovered(i); }}
              onClick={() => setPinned((cur) => (cur === i ? null : i))}
            />
          );
        })}
      </svg>

      <p className="market-chart-foot" data-testid="market-chart-foot" aria-live="polite">
        {activePt ? (
          <>
            <b>{turnLabel(activePt.turn)}</b>: {formatMarketPrice(activePt.price)} Gold
            {activePt.price !== activePt.from && (
              <span className={`market-delta ${activePt.price > activePt.from ? 'up' : 'down'}`}>
                {' '}({formatMarketDelta(activePt.price - activePt.from)})
              </span>
            )}
            {activePt.trades.length > 0 ? ` · ${tradersText(view, activePt, watching)}` : ' · No trades'}
          </>
        ) : (
          <>
            {pulseSummary()}
            {m.windowBought > 0 || m.windowSold > 0 ? <span className="market-chart-hint"> {touch ? 'Tap chart for turns.' : 'Hover chart for turns.'}</span> : null}
          </>
        )}
      </p>
    </section>
  );
}
