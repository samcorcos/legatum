// @vitest-environment happy-dom
import { render, screen } from '@testing-library/react';
import { act } from 'react';
import { expect, it, vi } from 'vitest';
import { useEmpire } from './empire';
import type { MapLens } from './lenses';
import { MapLensBar } from './MapLensBar';

vi.mock('./Minimap', () => ({ Minimap: ({ lenses }: { lenses?: React.ReactNode }) => <div className="minimap">{lenses}</div> }));

const bar = (lens: MapLens) => <MapLensBar view={null} ownSel={null} desk={false} onInspect={() => {}}
  lens={{ key: 'a', pins: [], pinning: false, lens, lensTiles: [], sites: [], settleUnit: null, setLens() {} } as unknown as Parameters<typeof MapLensBar>[0]['lens']} />;
const placed = () => { const at = document.querySelector('.map-lenses'); return at && (at.closest('.minimap') ? 'on the small map' : 'by itself'); };

it('on the Empire map the bar of a lens that is on leaves the small map, which is put away, and offers only the lenses', () => {
  const { rerender } = render(bar('settle'));
  expect(placed()).toBe('on the small map');
  act(() => useEmpire.setState({ empire: true }));
  expect(placed()).toBe('by itself');
  expect(document.querySelector('.settle-legend')).not.toBeNull();
  expect(screen.getByRole('radio', { name: 'Default' })).toBeTruthy();
  expect(document.querySelector('.overlay-toggle')).toBeNull();
  rerender(bar('default'));
  expect(placed()).toBe('on the small map');
  rerender(bar('settle'));
  act(() => useEmpire.setState({ empire: false }));
  expect(placed()).toBe('on the small map');
});
