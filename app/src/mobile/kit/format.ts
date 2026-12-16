/** A figure for a narrow plaque: grouped ("1,234"), then "12k" from 10,000. The exact number is in the tap slip. */
export function compactNumber(n: number): string {
  return Math.abs(n) >= 10_000 ? `${Math.round(n / 1000)}k` : n.toLocaleString('en-US');
}

/** The same at the 320 px floor: "1.2k" from 1,000 (rounded down, so 9,999 reads "9.9k"). */
export function tinyNumber(n: number): string {
  if (Math.abs(n) < 1000 || Math.abs(n) >= 10_000) return compactNumber(n);
  return `${Math.trunc(n / 100) / 10}k`;
}
