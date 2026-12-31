import type { ReactNode } from 'react';
import { worldWonderHistory, type HistoryReading } from '../wonderHistory';
import { useGuide } from './guideState';
import './wonderHistory.css';

/** One history article: what it was, `children` for what it does in the game, then its sources. */
export function HistoryArticle({ article, icon, heading = true, children }: { article: HistoryReading; icon?: ReactNode; heading?: boolean; children?: ReactNode }) {
  return <section className="wonder-history" aria-label={article.title.startsWith('History of ') ? article.title : `History of ${article.title}`}>
    {heading && <h3>{icon}{article.title}</h3>}
    <p className="wonder-history-place">{article.place} · {article.period}</p>
    <p>{article.summary}</p>
    {children}
    <details data-wonder-history>
      <summary>Historical sources</summary>
      <ul>{article.sources.map(source => <li key={source.url}><a href={source.url} target="_blank" rel="noreferrer">{source.label}</a></li>)}</ul>
    </details>
  </section>;
}

/** One click from a card to its article in How to Play; nothing while there is no article. */
export function HistoryLink({ article }: { article?: HistoryReading }) {
  return article ? <button type="button" className="ask-link" onClick={() => useGuide.getState().show('history', article.title)}>{article.title}</button> : null;
}

/** A world wonder's article, for its reveal and the permanent rulebook entry. */
export function WonderHistory({ kind, heading }: { kind: string; heading?: boolean }) {
  const article = worldWonderHistory(kind);
  return article ? <HistoryArticle article={article} heading={heading} /> : null;
}
