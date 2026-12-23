import { expect, it } from 'vitest';
import { MAP_STYLES } from './style';
import { TerrainCache } from './terrain';
import { backdropView } from './WorldBackdrop';

it('the setup screens\' world has everything the land painter reads', () => {
  expect(() => new TerrainCache(backdropView(), MAP_STYLES.atlas, 1, undefined, true)).not.toThrow();
});
