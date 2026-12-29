import { useEffect } from 'react';
import type { ProductionFacts } from '../productionAdvice';
import { useAdvisor } from '../advisorModel';
import { AskLink, cityInDanger } from './AskLink';
import { useAsk } from './askState';

/** The city's way into the command bar's questions. It lends them the panel's own forecast while the panel is open. */
export function AskCity(facts: ProductionFacts) {
  useEffect(() => { useAsk.setState({ production: facts }); });
  useEffect(() => () => useAsk.setState({ production: null }), []);
  const tips = useAdvisor((s) => s.enabled);
  const city = facts.view.cities.find((c) => c.id === facts.cityId);
  return <div className="ask-city"><AskLink id={tips && city && cityInDanger(facts.view, city) ? 'defend' : 'production'} city={city} /></div>;
}
