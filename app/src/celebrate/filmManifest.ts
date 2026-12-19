import manifest from '../assets/cinematics/manifest.json';
import { inPackagedApp } from '../platform/app';

/**
 * Pin immutable film URLs with each app build; missing films go straight to their cards. The website streams them
 * from the cinematics host; the installed apps (iPhone and desktop) carry every film inside them
 * (tools/release/bundle-films.mjs puts them at cinematics/<id>/<sha256>.mp4 in the build), so they play with no connection.
 */
export function filmUrl(id: string, native: boolean = inPackagedApp()): string | null {
  const films: Record<string, { url: string }> = manifest.films;
  const url = Object.hasOwn(films, id) ? films[id]?.url ?? null : null;
  if (!url || !native) return url;
  return `${import.meta.env.BASE_URL ?? './'}cinematics${new URL(url).pathname}`;
}
