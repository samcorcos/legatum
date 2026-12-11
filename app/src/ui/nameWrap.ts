/**
 * An empire's name in a heading or a narrow row: "Switzerland · AI 5" may break after the dot, never inside "AI 5",
 * so a title never ends on a lone "5" or "2?" (UI review, 2026-12-11).
 */
export function keepNameTogether(name: string): string {
  return name.replace(/ · (\S+) (\d+)/g, ' · $1 $2');
}
