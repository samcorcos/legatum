// @vitest-environment happy-dom
// The Guide on the 3D map: only in a build that has it, and never on a phone, whose map stays 2D.
import { renderToStaticMarkup } from 'react-dom/server';
import { afterEach, expect, it, vi } from 'vitest';
import { GuideContent } from './GuideContent';

const build = vi.hoisted(() => ({ has3d: false }));
vi.mock('../platform/mapDisplay', async (original) => Object.defineProperty({ ...await original<object>() }, 'previewEnabled', { get: () => build.has3d }));

function controls(build3d: boolean, phone = false, touch = false) {
  build.has3d = build3d;
  vi.stubGlobal('matchMedia', () => ({ matches: touch, addEventListener: () => {}, removeEventListener: () => {} }));
  return renderToStaticMarkup(<GuideContent section="controls" phone={phone} />).replace(/<[^>]*>/g, '');
}
afterEach(() => vi.unstubAllGlobals());

it('says where the 3D map is, how to move it and what happens if it stops', () => {
  const text = controls(true);
  expect(text).toContain('choose 3D beside Map view in Settings');
  expect(text).toMatch(/Hold (Option|Alt) and drag to turn or tilt the map/);
  expect(text).toContain('click Reset view');
  expect(text).toContain('the map goes back to 2D and says so');
  expect(text).toMatch(/(Option|Alt)\+dragTurn and tilt the 3D map/);
});

it('names no key on a touch screen, which has only the buttons', () => {
  const text = controls(true, false, true);
  expect(text).toContain('The buttons under the minimap turn the map and tilt it');
  expect(text).toContain('tap Reset view');
  expect(text).not.toMatch(/Hold (Option|Alt)|(Option|Alt)\+drag/);
});

it('says nothing of it in a build without 3D, or on a phone', () => {
  expect(controls(false)).not.toMatch(/3D|Reset view/);
  expect(controls(true, true)).not.toMatch(/3D|Reset view/);
});
