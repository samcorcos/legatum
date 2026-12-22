// The art the Rust map paints with, under the names crates/render looks for: an art folder laid out as
// tools/release/app-dist.sh lays one out for the installed apps. Loaded only behind the dev flag.
import { WONDER_INFO } from '../wonders';

const bundled = import.meta.glob<string>([
  '../assets/cities/**/*.png',
  '../assets/construction/*-walls-stage1*.png',
  '../assets/construction/building-*.png',
  '../assets/{improvements,map-features,landmarks}/*.png',
  '../assets/resources/*-{32,64,256}.png',
  '../assets/unlocks/building-*.png',
  '../assets/units/*-256.png',
  '../assets/units/*-roundel.svg',
  '../assets/icons/*.svg',
  '../assets/heraldry/glyph-*.svg',
], { eager: true, query: '?url', import: 'default' });

const urls = new Map(Object.entries(bundled).map(([path, url]) => [path.replace('../assets/', 'terrain/'), url]));

/** The files in folders the renderer looks through by name. The others it asks for outright. */
export const listedArt: string[] = [
  ...urls.keys(),
  ...Object.values(WONDER_INFO).flatMap(({ slug }) => [128, 512].map((size) => `terrain/../wonders/${slug}-b-${size}.png`)),
];

/** Where a file is: a bundled one at its built address, any other in the site's public folder (`root`). */
export const artUrl = (path: string, root: string): string => new URL(urls.get(path) ?? path, root).href;
