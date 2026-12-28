// What a film's caption says (desktop and phone): the event in plain words, never only a name. No JSX.
import type { Moment } from './moments';

export const ERA_FILM_KICKER = 'Your empire has advanced';

/** First contact, a world wonder you built or a natural wonder: "You met Rome", "You built / Suez Canal". */
export function filmCaption(moment: Moment): { kicker?: string; title: string; note?: string } {
  if (moment.meeting) return { kicker: 'First contact', title: moment.title.replace(/^You meet /, 'You met ') };
  if (moment.eliminated) return { kicker: moment.kicker, title: moment.title, note: moment.effect };
  if (moment.wonder) return { kicker: 'You built', title: moment.title };
  // An ally's find reached your map too: only your own is "you".
  if (moment.naturalWonder && !moment.partner) return { kicker: 'You discovered', title: moment.title };
  return { kicker: moment.kicker, title: moment.title };
}
