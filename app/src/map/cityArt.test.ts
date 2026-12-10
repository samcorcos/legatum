import { describe, expect, it, vi } from 'vitest';
import { fileURLToPath } from 'node:url';
import { alphaOf } from '../test/pngAlpha';
import { CITY_CANVAS, CITY_ERAS, CITY_GROUND, CITY_TIERS, CITY_WORLD, WALLED_TOWN_SCALE, WALL_RING_DEPTH, baseCityStem, cityArtArrivals, cityArtEpoch, cityBannerRise, cityDrawDrop, cityDrawScale, cityImage, cityPlacement, cityRing, cityStem, cityTier, cityUrl, markStem, missingCityArt, placeCity, resolveWallRing, ringEraOf, spriteSize, traceCityArt, wallDrawScale, wallImage, wallRingDepth, wallStem, wallTierOf } from './cityArt';
import cityScaleData from './cityScale.json';
import { HEX_SIZE, HEX_W } from './grid';

const only = (...stems: string[]) => (stem: string, size: 64 | 128 | 512) => size === 512 && stems.includes(stem);

describe('city art', () => {
  it('normalizes representative house height while footprints grow by tier', () => {
    expect(cityDrawScale(markStem('hamlet'))).toBe(1);
    const bounds = [[0.61, 0.72], [0.81, 0.91], [1.07, 1.19], [1.37, 1.51]];
    for (const era of CITY_ERAS) for (const [index, tier] of CITY_TIERS.entries()) {
      const stem = `${era}-${tier}` as keyof typeof cityScaleData.sprites;
      const { houseHeightPx, scale } = cityScaleData.sprites[stem];
      expect(cityDrawScale(stem)).toBe(scale * cityScaleData.globalScaleFactor);
      expect(houseHeightPx * cityDrawScale(stem), stem).toBeCloseTo(cityScaleData.targetHouseHeightPx * cityScaleData.globalScaleFactor, 1);
      const width = (CITY_GROUND.x1 - CITY_GROUND.x0) * CITY_WORLD / 512 * cityDrawScale(stem) / HEX_W;
      expect(width, stem).toBeGreaterThanOrEqual(bounds[index][0]);
      expect(width, stem).toBeLessThanOrEqual(bounds[index][1]);
      // Walled cities and metropolises keep 100% of their unwalled architectural house scale (#893).
      expect(wallDrawScale(cityDrawScale(stem)) * WALLED_TOWN_SCALE, stem).toBeCloseTo(cityDrawScale(stem));
      // A conservative high roof (master y=60) ends below the banner's lower edge.
      const roofY = cityDrawDrop() - (CITY_GROUND.middle - 60) * CITY_WORLD / 512 * cityDrawScale(stem);
      expect(roofY, stem).toBeGreaterThan(-cityBannerRise(cityDrawScale(stem)));
      expect(cityDrawDrop(), `${stem} ground centre`).toBe(0);
    }
  });
  it('measures opaque sprite widths at map scale, including the hamlet floor and hamlet-to-town separation', () => {
    const widths = (tier: string) => CITY_ERAS.map((era) => {
      const stem = `${era}-${tier}`;
      const png = alphaOf(fileURLToPath(new URL(`../assets/cities/${stem}.png`, import.meta.url)));
      let left = png.width, right = -1, top = png.height;
      for (let y = 0; y < png.height; y++) for (let x = 0; x < png.width; x++) {
        if (png.alpha[y * png.width + x] < 128) continue;
        left = Math.min(left, x); right = Math.max(right, x); top = Math.min(top, y);
      }
      const scale = cityDrawScale(stem);
      const roofTop = cityDrawDrop() + (top - CITY_GROUND.middle) * CITY_WORLD / png.height * scale;
      expect(roofTop, `${stem} roof and banner`).toBeGreaterThan(-cityBannerRise(scale));
      return (right - left + 1) * CITY_WORLD / png.width * scale / HEX_W;
    }).sort((a, b) => a - b);
    const hamlets = widths('hamlet');
    const towns = widths('town');
    expect(widths('metropolis')[4]).toBeCloseTo(1.46, 1);
    expect(hamlets[0]).toBeGreaterThanOrEqual(0.60);
    expect(towns[0] - hamlets[hamlets.length - 1]).toBeGreaterThanOrEqual(0.10);
  });
  it('preserves full architectural scale on walled tiers and lets metropolises sprawl past cities cleanly', () => {
    const widthOf = (path: URL) => {
      const png = alphaOf(fileURLToPath(path));
      let left = png.width, right = -1;
      for (let y = 0; y < png.height; y++) for (let x = 0; x < png.width; x++) {
        if (png.alpha[y * png.width + x] < 128) continue;
        left = Math.min(left, x); right = Math.max(right, x);
      }
      return (right - left + 1) / png.width;
    };
    const townWidths = new Map(CITY_ERAS.flatMap((era) => CITY_TIERS.map((tier) => {
      const stem = `${era}-${tier}`;
      return [stem, widthOf(new URL(`../assets/cities/${stem}.png`, import.meta.url))] as const;
    })));
    const ringWidths = new Map<string, number>();
    for (const era of CITY_ERAS.keys()) for (const tier of CITY_TIERS) {
      const ring = resolveWallRing(era, false, false, false, tier)!;
      if (!ringWidths.has(ring)) ringWidths.set(ring, widthOf(new URL(`../assets/cities/${ring}.png`, import.meta.url)));
      for (const townEra of CITY_ERAS) {
        const stem = `${townEra}-${tier}`;
        const scale = wallDrawScale(cityDrawScale(stem));
        const footprint = Math.max(ringWidths.get(ring)!, townWidths.get(stem)! * WALLED_TOWN_SCALE) * CITY_WORLD * scale;
        expect(footprint / HEX_W, `${ring} around ${stem}`).toBeLessThanOrEqual(2.05);
      }
    }
    // Walled metropolises must sprawl strictly wider than walled cities of the same era.
    for (const era of CITY_ERAS) {
      expect(wallDrawScale(cityDrawScale(`${era}-metropolis`)), era).toBeGreaterThan(wallDrawScale(cityDrawScale(`${era}-city`)) * 1.15);
    }
  });

  it('nudges sprawling cities away from blocked neighbours while keeping townScale and ringScale equal to inland values everywhere', () => {
    // Small settlements that fit inside the hex stay centered even beside water/mountains.
    expect(cityPlacement(0.65, false, [0, 1])).toMatchObject({ dx: 0, dy: 0, fits: true });
    expect(cityPlacement(0.72, false, [0])).toMatchObject({ dx: 0, dy: 0, fits: true });
    // Sprawling metropolis with water/mountains to the East shifts gently West toward open land.
    const eastBlocked = cityPlacement(1.37, false, [0]);
    expect(eastBlocked.dx).toBeLessThan(-5);
    expect(eastBlocked.dx).toBeGreaterThanOrEqual(-14);
    expect(eastBlocked.dy).toBeCloseTo(0);
    // Opposing barriers (isthmus / 1-hex island) cancel cleanly to (0, 0).
    expect(cityPlacement(1.37, false, [0, 3])).toMatchObject({ dx: 0, dy: 0 });
    expect(cityPlacement(1.37, false, [0, 1, 2, 3, 4, 5])).toMatchObject({ dx: 0, dy: 0 });

    // One world scale: townScale and ringScale NEVER shrink below inland values for any blocked-neighbour set.
    const baseScale = cityDrawScale('medieval-metropolis');
    const inlandWalled = cityPlacement(baseScale, true, []);
    const inlandUnwalled = cityPlacement(baseScale, false, []);
    const blockedSets: { label: string; dirs: number[] }[] = [
      { label: 'single Coast', dirs: [0] },
      { label: 'three Coast', dirs: [0, 1, 5] },
      { label: 'isthmus', dirs: [0, 3] },
      { label: '1-hex island', dirs: [0, 1, 2, 3, 4, 5] },
    ];
    for (const { label, dirs } of blockedSets) {
      const walled = cityPlacement(baseScale, true, dirs);
      expect(walled.townScale, `walled ${label} townScale`).toBe(inlandWalled.townScale);
      expect(walled.ringScale, `walled ${label} ringScale`).toBe(inlandWalled.ringScale);
      const unwalled = cityPlacement(baseScale, false, dirs);
      expect(unwalled.townScale, `unwalled ${label} townScale`).toBe(inlandUnwalled.townScale);
      expect(unwalled.ringScale, `unwalled ${label} ringScale`).toBe(inlandUnwalled.ringScale);
    }
  });
  it('sizes follow the art bands: 1-3, 4-7, 8-12, 13+', () => {
    expect([1, 3, 4, 7, 8, 12, 13, 30].map(cityTier)).toEqual(['hamlet', 'hamlet', 'town', 'town', 'city', 'city', 'metropolis', 'metropolis']);
  });

  it('every era and size has a painted sprite in the bundle, and the far marks and walls exist', () => {
    expect(missingCityArt()).toEqual([]);
    CITY_ERAS.forEach((era, index) => {
      for (const tier of CITY_TIERS) {
        expect(cityStem(index, tier)).toBe(`${era}-${tier}`);
        expect(cityUrl(`${era}-${tier}`, 128)).toBeTruthy();
      }
    });
    for (const tier of CITY_TIERS) expect(cityUrl(markStem(tier), 64)).toBeTruthy();
  });

  it('a missing sprite falls back to the nearest finished era, then the nearest size, never to nothing', () => {
    const none = only('ancient-town', 'medieval-city');
    expect(cityStem(0, 'town', none)).toBe('ancient-town');
    // Renaissance (3) has no city: Medieval (2) is the nearest era that has one.
    expect(cityStem(3, 'city', none)).toBe('medieval-city');
    // Equidistant eras: the earlier look wins.
    expect(cityStem(1, 'town', only('ancient-town', 'medieval-town'))).toBe('ancient-town');
    // No sprite of this size anywhere in this era or any other of the same size: nearest size.
    expect(cityStem(2, 'metropolis', only('medieval-city', 'ancient-hamlet'))).toBe('medieval-city');
    expect(cityStem(2, 'hamlet', only())).toBeNull();
  });

  it('out-of-range eras clamp and a legacy game without eras shows Ancient', () => {
    expect(cityStem(-3, 'hamlet')).toBe('ancient-hamlet');
    expect(cityStem(99, 'metropolis')).toBe('future-metropolis');
    expect(cityStem(Number.NaN, 'town')).toBe('ancient-town');
  });

  it('selects painted variants deterministically by cityId, falls back cleanly, and preserves scale and geometry', () => {
    expect(baseCityStem('ancient-town-v2')).toBe('ancient-town');
    expect(baseCityStem('renaissance-metropolis-v3')).toBe('renaissance-metropolis');
    expect(baseCityStem('medieval-city')).toBe('medieval-city');

    // Batch 1 (ancient..renaissance) + industrial × town..metropolis each have 3 variants (base, -v2, -v3).
    // Late eras (modern, contemporary, future) use repainted bold single-layout silhouettes (#1335).
    const variantEras = [0, 1, 2, 3, 4];
    const variantTiers = ['town', 'city', 'metropolis'] as const;
    for (const eraIdx of variantEras) {
      const era = CITY_ERAS[eraIdx];
      for (const tier of variantTiers) {
        const base = `${era}-${tier}`;
        const picked = [0, 1, 2, 3, 4, 5].map((id) => cityStem(eraIdx, tier, id));
        expect(picked).toEqual([base, `${base}-v2`, `${base}-v3`, base, `${base}-v2`, `${base}-v3`]);
        expect(cityStem(eraIdx, tier, -1)).toBe(`${base}-v3`);
        expect(cityStem(eraIdx, tier, Number.NaN)).toBe(base);
        for (const v of [`${base}-v2`, `${base}-v3`]) {
          expect(cityDrawScale(v), v).toBe(cityDrawScale(base));
          expect(cityUrl(v, 512), `${v} 512`).toBeTruthy();
          expect(cityUrl(v, 128), `${v} 128`).toBeTruthy();
          expect(cityUrl(v, 64), `${v} 64`).toBeTruthy();
          // Verify transparent corners and roof clearance below the city banner.
          const png = alphaOf(fileURLToPath(new URL(`../assets/cities/${v}.png`, import.meta.url)));
          expect(png.width).toBe(512);
          expect(png.height).toBe(512);
          expect(png.alpha[0], `${v} top-left corner`).toBe(0);
          expect(png.alpha[png.width - 1], `${v} top-right corner`).toBe(0);
          expect(png.alpha[(png.height - 1) * png.width], `${v} bottom-left corner`).toBe(0);
          expect(png.alpha[png.height * png.width - 1], `${v} bottom-right corner`).toBe(0);
          let left = png.width, right = -1, top = png.height;
          for (let y = 0; y < png.height; y++) for (let x = 0; x < png.width; x++) {
            if (png.alpha[y * png.width + x] < 128) continue;
            left = Math.min(left, x); right = Math.max(right, x); top = Math.min(top, y);
          }
          const scale = cityDrawScale(v);
          const roofTop = cityDrawDrop() + (top - CITY_GROUND.middle) * CITY_WORLD / png.height * scale;
          expect(roofTop, `${v} roof and banner`).toBeGreaterThan(-cityBannerRise(scale));
          const walledW = ((right - left + 1) / png.width) * WALLED_TOWN_SCALE * CITY_WORLD * wallDrawScale(scale);
          expect(walledW / HEX_W, `${v} walled width`).toBeLessThanOrEqual(2.05);
        }
      }
    }

    // Tiers/eras without variants fall back cleanly to the base stem for any cityId, and future variants inherit base scale.
    expect([0, 1, 2].map((id) => cityStem(0, 'hamlet', id))).toEqual(['ancient-hamlet', 'ancient-hamlet', 'ancient-hamlet']);
    expect([0, 1, 2].map((id) => cityStem(5, 'city', id))).toEqual(['machine-city', 'machine-city', 'machine-city']);
    expect(cityDrawScale('machine-city-v2')).toBe(cityDrawScale('machine-city'));

    // Injectable exists: works cleanly with partial variant sets.
    const two = only('industrial-town', 'industrial-town-v2');
    expect([0, 1, 2, 3].map((id) => cityStem(4, 'town', id, two))).toEqual([
      'industrial-town', 'industrial-town-v2', 'industrial-town', 'industrial-town-v2',
    ]);
  });

  it('wall overlays: each era owns its art, with a star fort for the Alpine Redoubt', () => {
    expect(wallStem(2, false)).toBe('medieval-walls');
    // The ring follows the Walls level, not the owner's era: I Ancient .. IX Future.
    expect([1, 2, 4, 9].map((level) => wallStem(ringEraOf(level), false))).toEqual(['ancient-walls', 'classical-walls', 'renaissance-walls', 'future-walls']);
    expect(ringEraOf(0)).toBe(0);
    for (const era of [5, 6, 7, 8]) expect(wallStem(era, false)).toBe(`${CITY_ERAS[era]}-walls`);
    expect(wallStem(0, true)).toBe('renaissance-walls');
    expect(wallStem(3, false, only('ancient-walls'))).toBe('ancient-walls');
    expect(wallStem(3, false, only())).toBeNull();
  });

  it('uses size-specific rings in every era and keeps specialized ring and footings fallbacks', () => {
    for (const [eraIdx, era] of CITY_ERAS.entries()) {
      const rings = CITY_TIERS.map((tier) => resolveWallRing(eraIdx, false, false, false, tier));
      expect(rings, era).toEqual([`${era}-walls`, `${era}-walls-town`, `${era}-walls-city`, `${era}-walls-metropolis`]);
      for (const ring of rings.slice(1)) {
        const master = cityUrl(ring!);
        expect(master, `${ring} master`).toBeTruthy();
        for (const size of [64, 128] as const) {
          const derivative = cityUrl(ring!, size);
          expect(derivative, `${ring} at ${size}`).toBeTruthy();
          expect(derivative, `${ring} at ${size} should not fall back to the master`).not.toBe(master);
        }
      }
    }
    expect(resolveWallRing(2, false, false, true, 'city')).toBe('medieval-walls-footings');
    expect(resolveWallRing(2, true, false, false, 'city')).toBe('renaissance-walls-city');
    expect(resolveWallRing(2, true, false, false, 'metropolis')).toBe('renaissance-walls-metropolis');
    expect(resolveWallRing(2, false, true, false, 'hamlet')).toBe('constantinople-walls');
    expect(resolveWallRing(2, false, true, false, 'town')).toBe('constantinople-walls');
    expect(resolveWallRing(2, false, true, false, 'city')).toBe('constantinople-walls');
    expect(resolveWallRing(2, false, true, false, 'metropolis')).toBe('constantinople-walls-metropolis');
    const constMetroMaster = cityUrl('constantinople-walls-metropolis');
    expect(constMetroMaster, 'constantinople-walls-metropolis master').toBeTruthy();
    for (const size of [64, 128] as const) {
      const derivative = cityUrl('constantinople-walls-metropolis', size);
      expect(derivative, `constantinople-walls-metropolis at ${size}`).toBeTruthy();
      expect(derivative, `constantinople-walls-metropolis at ${size} should not fall back to the master`).not.toBe(constMetroMaster);
    }
  });

  it.each([64, 128, 512] as const)('projects all shallow sized wall rings at %ipx about the front edge', (size) => {
    class Image {
      complete = true;
      naturalWidth = size;
    }
    const drawImage = vi.fn();
    const projected = { width: 0, height: 0, getContext: () => ({ drawImage }) };
    vi.stubGlobal('Image', Image);
    vi.stubGlobal('document', { createElement: () => projected });
    try {
      const shallowStems = Object.keys(WALL_RING_DEPTH);
      for (const stem of shallowStems) {
        expect(wallImage(stem, size)).toBeNull(); // Requests the original through the sprite loader.
        const original = cityImage(stem, size);
        expect(wallImage(stem, size)).toBe(projected);
        expect(wallImage(stem, size)).toBe(projected);
        const [source, x, y, width, height] = drawImage.mock.lastCall!;
        const front = CITY_GROUND.bottom / CITY_CANVAS;
        expect(source).toBe(original);
        expect(x).toBe(0);
        expect(width).toBe(size);
        expect(height).toBeCloseTo(size * wallRingDepth(stem));
        expect(y + height * front).toBeCloseTo(size * front);
        expect(projected.width).toBe(size);
        expect(projected.height).toBe(size);
      }
      expect(drawImage).toHaveBeenCalledTimes(shallowStems.length);
      for (const stem of ['ancient-walls', 'classical-walls-metropolis', 'medieval-walls-metropolis', 'renaissance-walls-city', 'medieval-walls-footings', 'constantinople-walls', 'constantinople-walls-metropolis']) {
        expect(wallImage(stem, size)).toBeNull();
        const original = cityImage(stem, size);
        expect(wallImage(stem, size)).toBe(original);
      }
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it('keeps every wall ring and footing across all eras and tiers aligned with the city ground plane after depth projection', () => {
    const targets: { stem: string; url: URL }[] = [];
    const seen = new Set<string>();
    const addRing = (stem: string) => {
      if (seen.has(stem)) return;
      seen.add(stem);
      targets.push({ stem, url: new URL(`../assets/cities/${stem}.png`, import.meta.url) });
    };
    addRing('constantinople-walls');
    addRing('constantinople-walls-metropolis');
    for (const era of CITY_ERAS.keys()) {
      for (const tier of CITY_TIERS) {
        const ring = resolveWallRing(era, false, false, false, tier);
        if (ring) addRing(ring);
      }
      const eraName = CITY_ERAS[era];
      targets.push({
        stem: `${eraName}-walls-footings`,
        url: new URL(`../assets/construction/${eraName}-walls-stage1.png`, import.meta.url),
      });
    }
    targets.push({
      stem: 'constantinople-walls-footings',
      url: new URL('../assets/construction/constantinople-walls-stage1.png', import.meta.url),
    });
    for (const { stem, url } of targets) {
      const png = alphaOf(fileURLToPath(url));
      const { width: w, height: h, alpha } = png;
      const cx = Math.round((CITY_GROUND.x0 + CITY_GROUND.x1) / 2);
      const cy = CITY_GROUND.middle;
      expect(alpha[cy * w + cx], `${stem} court centre should be transparent`).toBeLessThan(40);
      const visited = new Uint8Array(w * h);
      const stack = [cy * w + cx];
      visited[cy * w + cx] = 1;
      let courtTop = h;
      while (stack.length) {
        const i = stack.pop()!;
        const y = Math.floor(i / w), x = i % w;
        if (y < courtTop) courtTop = y;
        for (const j of [i - w, i + w, x > 0 ? i - 1 : -1, x + 1 < w ? i + 1 : -1]) {
          if (j >= 0 && j < w * h && !visited[j] && alpha[j] < 40) {
            visited[j] = 1;
            stack.push(j);
          }
        }
      }
      const depth = wallRingDepth(stem);
      const projectedCourtTop = CITY_GROUND.bottom - (CITY_GROUND.bottom - courtTop) * depth;
      // Rear courtyard edge must sit high enough behind the settlement so buildings do not spill over the back wall,
      // and never push so high that it opens a wide empty gap behind the town.
      expect(projectedCourtTop, `${stem} (raw courtTop=${courtTop}, depth=${depth})`).toBeLessThanOrEqual(238);
      expect(projectedCourtTop, `${stem} (raw courtTop=${courtTop}, depth=${depth})`).toBeGreaterThanOrEqual(185);
    }
  });

  it('picks the 512 master only when the sprite is drawn large', () => {
    expect([40, 80, 81, 200, 201, 400].map(spriteSize)).toEqual([64, 64, 128, 128, 512, 512]);
  });

  it('traces the sprites a drawing found still decoding, and reports their arrival, so only the chunks that waited for one repaint; a sprite with no file is not a wait', () => {
    class Decoding {
      static all: Decoding[] = [];
      complete = false; naturalWidth = 0; onload: (() => void) | null = null; src = '';
      constructor() { Decoding.all.push(this); }
    }
    vi.stubGlobal('Image', Decoding);
    try {
      const before = cityArtEpoch();
      const waiting = traceCityArt(() => {
        expect(cityImage('ancient-hamlet', 128)).toBeNull(); // starts the load
        expect(cityImage('ancient-hamlet', 128)).toBeNull(); // still decoding
        expect(cityImage('no-such-town', 128)).toBeNull();
      });
      expect([...waiting]).toEqual(['ancient-hamlet-128']);
      expect([...traceCityArt(() => { cityImage('ancient-town', 128); })]).toEqual(['ancient-town-128']);
      expect(cityArtArrivals(before)).toEqual([]);
      Decoding.all[0].onload?.();
      expect(cityArtEpoch()).toBe(before + 1);
      expect(cityArtArrivals(before)).toEqual(['ancient-hamlet-128']);
    } finally {
      vi.unstubAllGlobals();
    }
  });
});

it('gives the banner the visible Walls level, and nothing out of sight', () => {
  const c = (o: object) => ({ visible: true, walls: true, ...o });
  expect(wallTierOf(c({ walls: false }))).toBe(0);
  expect(wallTierOf(c({}))).toBe(1);
  expect(wallTierOf(c({ walls_level: 2 }))).toBe(2);
  expect(wallTierOf(c({ walls_level: 9 }))).toBe(9);
  expect(wallTierOf(c({ visible: false, walls_level: 3 }))).toBe(0);
});

it('uses the dedicated Theodosian double-wall ring and footings for Walls of Constantinople', () => {
  const baseView = {
    width: 4,
    height: 4,
    me: 0,
    players: [{ id: 0, faction: 'Byzantium' }],
    cities: [] as unknown[],
    tiles: [],
  };
  const finishedCity = { id: 1, owner: 0, pos: { q: 0, r: 0 }, visible: true, walls: true, walls_level: 3, population: 8, constantinople_walls: true };
  expect(cityRing({ ...baseView, cities: [finishedCity] } as never, finishedCity as never)).toBe('constantinople-walls');
  const finishedMetro = { id: 3, owner: 0, pos: { q: 2, r: 0 }, visible: true, walls: true, walls_level: 3, population: 13, constantinople_walls: true };
  expect(cityRing({ ...baseView, cities: [finishedMetro] } as never, finishedMetro as never)).toBe('constantinople-walls-metropolis');
  const building = { id: 2, owner: 0, pos: { q: 1, r: 0 }, visible: true, walls: false, constantinople_walls_stage: 1 };
  expect(cityRing({ ...baseView, cities: [building] } as never, building as never)).toBe('constantinople-walls-footings');
});

it('keeps painted walled-metropolis alpha off blocked Coast/Mountain neighbors by stepping down tier at 100% one-world house scale', () => {
  const apothem = (HEX_SIZE * Math.sqrt(3)) / 2;
  const targetWorldHouse = cityScaleData.targetHouseHeightPx * cityScaleData.globalScaleFactor;
  const cases: { label: string; blocked: number[] }[] = [
    { label: 'east coast', blocked: [0] },
    { label: 'southeast coast', blocked: [1] },
    { label: 'three coast peninsula', blocked: [0, 1, 5] },
    { label: 'northwest mountain', blocked: [4] },
    { label: 'isthmus', blocked: [0, 3] },
    { label: '1-hex island', blocked: [0, 1, 2, 3, 4, 5] },
  ];
  for (const era of ['ancient', 'medieval', 'renaissance', 'industrial', 'future'] as const) {
    const eraIdx = CITY_ERAS.indexOf(era);
    const baseScale = cityDrawScale(`${era}-metropolis`);
    const inland = placeCity(eraIdx, 'metropolis', true, []);
    expect(inland.tier).toBe('metropolis');
    expect(inland.dx).toBe(0);
    expect(inland.dy).toBe(0);
    expect(inland.townScale).toBeCloseTo(baseScale);
    expect(inland.ringScale).toBeCloseTo(wallDrawScale(baseScale));

    for (const { label, blocked } of cases) {
      const p = placeCity(eraIdx, 'metropolis', true, blocked);
      const displayStem = `${era}-${p.tier}` as keyof typeof cityScaleData.sprites;
      const { houseHeightPx } = cityScaleData.sprites[displayStem];
      // Every coastal/peninsula/isthmus/island site keeps 100% exact inland one-world house scale (never shrunk).
      expect(p.townScale, `${era} ${label} townScale`).toBe(cityDrawScale(displayStem));
      expect(p.ringScale, `${era} ${label} ringScale`).toBe(wallDrawScale(p.townScale));
      expect(houseHeightPx * p.townScale, `${era} ${label} world house height`).toBeCloseTo(targetWorldHouse, 1);

      const ringStem = resolveWallRing(eraIdx, false, false, false, p.tier)!;
      const png = alphaOf(fileURLToPath(new URL(`../assets/cities/${ringStem}.png`, import.meta.url)));
      const drawSize = CITY_WORLD * p.ringScale;
      const drop = cityDrawDrop();
      for (const dir of blocked) {
        const a = (dir * Math.PI) / 3;
        const nx = Math.cos(a);
        const ny = Math.sin(a);
        let maxProj = -Infinity;
        for (let py = 0; py < png.height; py += 2) {
          for (let px = 0; px < png.width; px += 2) {
            if (png.alpha[py * png.width + px] < 128) continue;
            const wx = p.dx + ((px - 256) / 512) * drawSize;
            const wy = p.dy + drop + ((py - CITY_GROUND.middle) / 512) * drawSize;
            const proj = wx * nx + wy * ny;
            if (proj > maxProj) maxProj = proj;
          }
        }
        // Dense painted masonry stays within the city's hex edge (allow <= 2.5 world px for anti-aliased corner bevels).
        expect(maxProj, `${era} ${label} (${ringStem}) dir=${dir}`).toBeLessThanOrEqual(apothem + 2.5);
      }
    }
  }
});

it('keeps painted unwalled city variants (including industrial-metropolis-v3 beside NE coast) off blocked neighbours at 100% one-world house scale', () => {
  const apothem = (HEX_SIZE * Math.sqrt(3)) / 2;
  const targetWorldHouse = cityScaleData.targetHouseHeightPx * cityScaleData.globalScaleFactor;
  const gx = (CITY_GROUND.x0 + CITY_GROUND.x1) / 2;
  const cases: { label: string; blocked: number[] }[] = [
    { label: 'east coast', blocked: [0] },
    { label: 'southeast coast', blocked: [1] },
    { label: 'northwest mountain', blocked: [4] },
    { label: 'northeast coast', blocked: [5] },
    { label: 'three coast peninsula', blocked: [0, 1, 5] },
    { label: 'isthmus', blocked: [0, 3] },
    { label: '1-hex island', blocked: [0, 1, 2, 3, 4, 5] },
  ];
  for (const era of ['medieval', 'industrial', 'modern', 'future'] as const) {
    const eraIdx = CITY_ERAS.indexOf(era);
    for (const cityId of [0, 1, 2]) {
      for (const { label, blocked } of cases) {
        const p = placeCity(eraIdx, 'metropolis', false, blocked, cityId);
        const stem = cityStem(eraIdx, p.tier, cityId)!;
        const base = baseCityStem(stem) as keyof typeof cityScaleData.sprites;
        const { houseHeightPx } = cityScaleData.sprites[base];
        expect(p.townScale, `${stem} ${label} townScale`).toBe(cityDrawScale(stem));
        expect(houseHeightPx * p.townScale, `${stem} ${label} world house height`).toBeCloseTo(targetWorldHouse, 1);

        const png = alphaOf(fileURLToPath(new URL(`../assets/cities/${stem}.png`, import.meta.url)));
        const drawSize = CITY_WORLD * p.townScale;
        const drop = cityDrawDrop();
        for (const dir of blocked) {
          const a = (dir * Math.PI) / 3;
          const nx = Math.cos(a);
          const ny = Math.sin(a);
          let maxProj = -Infinity;
          for (let py = 0; py < png.height; py += 2) {
            for (let px = 0; px < png.width; px += 2) {
              if (png.alpha[py * png.width + px] < 128) continue;
              const wx = p.dx + ((px - gx) / 512) * drawSize;
              const wy = p.dy + drop + ((py - CITY_GROUND.middle) / 512) * drawSize;
              const proj = wx * nx + wy * ny;
              if (proj > maxProj) maxProj = proj;
            }
          }
          expect(maxProj, `${stem} ${label} dir=${dir}`).toBeLessThanOrEqual(apothem + 2.5);
        }
      }
    }
  }
});
