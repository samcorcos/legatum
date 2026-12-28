import { useEffect } from 'react';
import type { ProductionFacts } from '../productionAdvice';
import { openAsk, useAsk } from './askState';

/** The city's way into the command bar's questions. It lends them the panel's own forecast while the panel is open. */
export function AskCity(facts: ProductionFacts) {
  useEffect(() => { useAsk.setState({ production: facts }); });
  useEffect(() => () => useAsk.setState({ production: null }), []);
  return <button type="button" className="btn ask-city" onClick={openAsk}>Ask a question</button>;
}
