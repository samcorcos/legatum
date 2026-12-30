import type { Event } from './types';

// A held shot can undo a capture before movement ends. Only the return is final.
export function cityChangedHands(e: Event, events: readonly Event[]): e is Extract<Event, { type: 'CityCaptured' | 'CityLiberated' }> {
  return e.type === 'CityLiberated' || (e.type === 'CityCaptured'
    && !events.some((x) => x.type === 'CityLiberated' && x.city === e.city));
}
