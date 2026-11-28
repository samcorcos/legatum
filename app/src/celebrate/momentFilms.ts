import opening from '../assets/cinematics/opening.mp4?url';
import victory from '../assets/cinematics/victory.mp4?url';
import defeat from '../assets/cinematics/defeat.mp4?url';

export type MomentFilm = 'opening' | 'victory' | 'defeat';
const urls = { opening, victory, defeat };
const played = new Set<MomentFilm>();
/** Each vignette plays once per browser session; reopening a card never replays it. */
export const momentFilm = (kind: MomentFilm) => played.has(kind) ? null : urls[kind];
export const finishMomentFilm = (kind: MomentFilm) => { played.add(kind); };
/** Tests only. */
export const resetMomentFilms = () => played.clear();
