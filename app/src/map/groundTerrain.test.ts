import { afterEach, expect, it, vi } from 'vitest';

afterEach(() => { vi.unstubAllGlobals(); vi.resetModules(); });

function pictures(fails = false) {
  const asked: string[] = [];
  vi.stubGlobal('Image', class {
    onload?: () => void; onerror?: () => void;
    set src(url: string) { asked.push(url); queueMicrotask(() => (fails ? this.onerror : this.onload)?.()); }
  });
  return asked;
}

it('loads the open ground at the start, and Tundra once, when a map first asks for it, and asks for a redraw at each', async () => {
  const asked = pictures(), { loadGroundArt, onGroundArtLoad, openGround, GROUND_KINDS } = await import('./groundTerrain');
  const redraw = vi.fn();
  onGroundArtLoad(redraw);
  await loadGroundArt();
  expect(redraw).toHaveBeenCalledTimes(3);
  expect(asked).toHaveLength(3);
  for (const kind of GROUND_KINDS) expect(openGround(kind)).toBeDefined();
  expect(openGround('Tundra')).toBeUndefined();
  expect(openGround('Tundra')).toBeUndefined();
  expect(asked.slice(3)).toEqual(['/terrain/ground/tundra/texture-1024.webp']);
  await vi.waitFor(() => expect(redraw).toHaveBeenCalledTimes(4));
  expect(openGround('Tundra')).toBeDefined();
});

it('leaves the land its plain colour when a picture fails, and does not ask again', async () => {
  const asked = pictures(true), { loadGroundArt, onGroundArtLoad, openGround } = await import('./groundTerrain');
  const redraw = vi.fn();
  onGroundArtLoad(redraw);
  await loadGroundArt();
  expect(openGround('Plains')).toBeUndefined();
  openGround('Tundra');
  await vi.waitFor(() => expect(redraw).toHaveBeenCalledTimes(4));
  expect(openGround('Tundra')).toBeUndefined();
  expect(asked).toHaveLength(4);
});
