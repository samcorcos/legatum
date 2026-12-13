import manifest from '../assets/cinematics/manifest.json';

/** Pin immutable film URLs with each app build; missing films go straight to their cards. */
export function filmUrl(id: string): string | null {
  const films: Record<string, { url: string }> = manifest.films;
  return Object.hasOwn(films, id) ? films[id]?.url ?? null : null;
}
