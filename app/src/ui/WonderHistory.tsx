import { worldWonderHistory } from '../wonderHistory';
import './wonderHistory.css';

/** Shared historical reading for the reveal and the permanent rulebook entry. */
export function WonderHistory({ kind, heading = true }: { kind: string; heading?: boolean }) {
  const history = worldWonderHistory(kind);
  if (!history) return null;
  return <section className="wonder-history" aria-label={`History of ${history.title}`}>
    {heading && <h3>{history.title}</h3>}
    <p className="wonder-history-place">{history.place} · {history.period}</p>
    <p>{history.summary}</p>
    <details data-wonder-history>
      <summary>Historical sources</summary>
      <ul>{history.sources.map(source => <li key={source.url}><a href={source.url} target="_blank" rel="noreferrer">{source.label}</a></li>)}</ul>
    </details>
  </section>;
}
