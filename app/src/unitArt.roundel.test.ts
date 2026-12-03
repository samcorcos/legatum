import { afterEach, expect, it, vi } from 'vitest';

afterEach(() => vi.unstubAllGlobals());

it('loads far-zoom roundels from data: URLs, which the site CSP (img-src self data:) allows', async () => {
  const srcs: string[] = [];
  vi.stubGlobal('Image', class { complete = false; naturalWidth = 0; onload: (() => void) | null = null; set src(v: string) { srcs.push(v); } });
  const { roundelImage } = await import('./unitArt');
  roundelImage('Spearman', undefined, '#a33');
  expect(srcs).toHaveLength(1);
  expect(srcs[0]).toMatch(/^data:image\/svg\+xml;charset=utf-8,/);
  expect(decodeURIComponent(srcs[0])).toContain('#a33');
  expect(decodeURIComponent(srcs[0])).not.toContain('currentColor');
});
