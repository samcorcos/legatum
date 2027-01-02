import type { ReactNode } from 'react';
import { worldWonderHistory, type HistoryReading } from '../wonderHistory';
import { useGuide } from './guideState';
import './wonderHistory.css';

/** One history article: what it was, `children` for what it does in the game, then its sources. */
export function HistoryArticle({ article, icon, heading = true, children }: { article: HistoryReading; icon?: ReactNode; heading?: boolean; children?: ReactNode }) {
  return <section className="wonder-history" aria-label={article.title.startsWith('History of ') ? article.title : `History of ${article.title}`}>
    {heading && <h3 tabIndex={-1}>{icon}{article.title}</h3>}
    <p className="wonder-history-place">{article.place} · {article.period}</p>
    <p>{article.summary}</p>
    {children}
    {heading && (article.more || article.related) && <div data-history-extra>
      {article.more && <details>
        <summary>Read more</summary>
        {article.more.map((paragraph) => <p key={paragraph}>{paragraph}</p>)}
      </details>}
      {article.related && <div className="history-related">
        <span>See also</span>
        {article.related.map((title) => <button key={title} className="ask-link" onClick={({ currentTarget }) => {
          const page = currentTarget.closest('.guide-page');
          const source = currentTarget.closest('section')?.querySelector('h3');
          useGuide.getState().visit({ section: 'history', heading: title }, {
            scrollTop: page ? page.scrollTop : undefined,
            offset: page && source ? source.getBoundingClientRect().top - page.getBoundingClientRect().top : undefined,
          });
        }}>{title}</button>)}
      </div>}
    </div>}
    <details data-wonder-history>
      <summary>Historical sources</summary>
      <ul>{article.sources.map(source => <li key={source.url}><a href={source.url} target="_blank" rel="noreferrer">{source.label}</a></li>)}</ul>
    </details>
  </section>;
}

/** One click from a card to its article in How to Play; nothing while there is no article. */
export function HistoryLink({ article }: { article?: HistoryReading }) {
  return article ? <button type="button" className="ask-link" onClick={({ currentTarget }) => {
    const page = currentTarget.closest('.guide-page');
    if (page) {
      useGuide.getState().visit({ section: 'history', heading: article.title }, { scrollTop: page.scrollTop });
    } else {
      useGuide.getState().show('history', article.title);
    }
  }}>{article.title}</button> : null;
}

/** A world wonder's article, for its reveal and the permanent rulebook entry. */
export function WonderHistory({ kind, heading }: { kind: string; heading?: boolean }) {
  const article = worldWonderHistory(kind);
  return article ? <HistoryArticle article={article} heading={heading} /> : null;
}
