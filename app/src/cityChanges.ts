import type { Event } from './types';

type Transfer = Extract<Event, { type: 'CityCaptured' | 'CityLiberated' }>;

// A held shot can end a capture before movement ends. The captor never keeps
// that gain, but the prior holder still loses the city if a third empire gets it.
export function cityReturn(e: Transfer, events: readonly Event[]) {
  return e.type === 'CityLiberated' ? e : events.find((x): x is Extract<Event, { type: 'CityLiberated' }> =>
    x.type === 'CityLiberated' && x.city === e.city);
}

export function cityChangedHands(e: Event, events: readonly Event[], side: 'from' | 'to' = 'from'): e is Transfer {
  if (e.type !== 'CityCaptured') return e.type === 'CityLiberated';
  const returned = cityReturn(e, events);
  return !returned || (side === 'from' && returned.to !== e.from);
}
