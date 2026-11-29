import { filmUrl } from './filmManifest';

export type MomentFilm = 'opening' | 'victory' | 'defeat';
const played = new Set<MomentFilm>();
/** Each vignette plays once per browser session; reopening a card never replays it. */
export const momentFilm = (kind: MomentFilm) => played.has(kind) ? null : filmUrl(kind);
export const finishMomentFilm = (kind: MomentFilm) => { played.add(kind); };
/** Tests only. */
export const resetMomentFilms = () => played.clear();
