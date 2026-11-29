import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const peaceTalksCss = readFileSync(fileURLToPath(new URL('./peaceTalks.css', import.meta.url)), 'utf8');
const tokensCss = readFileSync(fileURLToPath(new URL('../brand/tokens.css', import.meta.url)), 'utf8');

function tokenHex(name: string): string {
  const match = new RegExp(`${name}:\\s*(#[0-9a-fA-F]{6})\\b`).exec(tokensCss);
  if (!match) throw new Error(`Token ${name} not found in tokens.css`);
  return match[1];
}

function rgb(hex: string): [number, number, number] {
  const n = Number.parseInt(hex.slice(1), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

function mixSrgb(a: [number, number, number], aWeight: number, b: [number, number, number]): [number, number, number] {
  const bWeight = 1 - aWeight;
  return [
    Math.round(a[0] * aWeight + b[0] * bWeight),
    Math.round(a[1] * aWeight + b[1] * bWeight),
    Math.round(a[2] * aWeight + b[2] * bWeight),
  ];
}

function luminance([r, g, b]: [number, number, number]): number {
  const linear = [r, g, b].map((c) => {
    const s = c / 255;
    return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2];
}

function contrastRatio(fg: [number, number, number], bg: [number, number, number]): number {
  const [l1, l2] = [luminance(fg), luminance(bg)].sort((a, b) => b - a);
  return (l1 + 0.05) / (l2 + 0.05);
}

function rules(css: string): Array<{ selector: string; body: string; index: number }> {
  const stripped = css.replace(/\/\*[\s\S]*?\*\//g, '');
  const out: Array<{ selector: string; body: string; index: number }> = [];
  for (const match of stripped.matchAll(/([^{}@]+)\{([^{}]+)\}/g)) {
    out.push({ selector: match[1].trim(), body: match[2].trim(), index: match.index ?? 0 });
  }
  return out;
}

describe('PeaceTalks Gold-with-your-offer card contrast (issue #556)', () => {
  const parsed = rules(peaceTalksCss);

  it('never paints .deal-gold, .deal-forecast, or .order-error with cream --panel ink', () => {
    const offending = parsed.filter(
      (r) => /\.(deal-gold|deal-forecast|order-error)\b/.test(r.selector) && /color:\s*var\(--panel(?:-2)?\)/.test(r.body),
    );
    expect(offending).toEqual([]);
  });

  it('sets dark ink on .pt-add .deal-gold, its input, and .deal-forecast, and --bad on .order-error', () => {
    const card = parsed.find((r) => r.selector === '.pt-add .deal-gold');
    const input = parsed.find((r) => r.selector === '.pt-add .deal-gold input');
    const forecast = parsed.find((r) => r.selector === '.pt-add .deal-gold .deal-forecast');
    const error = parsed.find((r) => r.selector === '.pt-add .deal-gold .order-error');

    expect(card?.body).toMatch(/\bcolor:\s*var\(--ink\)/);
    expect(input?.body).toMatch(/\bcolor:\s*var\(--ink\)/);
    expect(forecast?.body).toMatch(/\bcolor:\s*var\(--ink\)/);
    expect(error?.body).toMatch(/\bcolor:\s*var\(--bad\)/);
    // .order-error must come after .deal-forecast so <p class="order-error deal-forecast"> gets --bad.
    expect(error!.index).toBeGreaterThan(forecast!.index);
  });

  it('meets WCAG AA (4.5:1) for --ink and --bad on the .deal-gold parchment card and white input', () => {
    const ink = rgb(tokenHex('--ink'));
    const bad = rgb(tokenHex('--bad'));
    const dealGoldBg = mixSrgb(rgb(tokenHex('--panel-2')), 0.45, rgb(tokenHex('--panel')));
    const whiteInputBg: [number, number, number] = [255, 255, 255];

    expect(contrastRatio(ink, dealGoldBg)).toBeGreaterThanOrEqual(4.5);
    expect(contrastRatio(ink, whiteInputBg)).toBeGreaterThanOrEqual(4.5);
    expect(contrastRatio(bad, dealGoldBg)).toBeGreaterThanOrEqual(4.5);
  });
});
