import manifest from '../assets/cinematics/manifest.json';
import { inNativeApp } from '../platform/phone';

/**
 * Pin immutable film URLs with each app build; missing films go straight to their cards. The website streams them
 * from the cinematics host; the iPhone app carries every film inside it (tools/release/bundle-films.mjs puts them at
 * cinematics/<id>/<sha256>.mp4 in the build), so it plays them with no connection.
 */
export function filmUrl(id: string, native: boolean = inNativeApp()): string | null {
  const films: Record<string, { url: string }> = manifest.films;
  const url = Object.hasOwn(films, id) ? films[id]?.url ?? null : null;
  if (!url || !native) return url;
  return `${import.meta.env.BASE_URL ?? './'}cinematics${new URL(url).pathname}`;
}
