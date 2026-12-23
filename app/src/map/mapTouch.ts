// The map's open preview: a tap waiting for its second tap, and the tile card a tap or a long press opened. Both maps
// (MapCanvas and the Rust map, app/src/rustmap/) keep it here, so the touch card (MapCards.tsx) reads one place
// whichever map is drawn.
import { create } from 'zustand';
import type { Hex } from '../types';
import type { TapOrder } from './tapOrders';

/** The tile card a tap opened. `context`: a long press (the tile's actions); `placement`: which edge it sits on. */
export type TouchInfo = { hex: Hex; context: boolean; placement: 'top' | 'bottom' };

export const useMapTouch = create<{ tapPreview: TapOrder | null; touchInfo: TouchInfo | null }>(() => ({ tapPreview: null, touchInfo: null }));

export const setTapPreview = (tapPreview: TapOrder | null) => useMapTouch.setState({ tapPreview });
export const setTouchInfo = (touchInfo: TouchInfo | null) => useMapTouch.setState({ touchInfo });
/** Close the touch card and drop the waiting tap. */
export const clearTouch = () => useMapTouch.setState({ tapPreview: null, touchInfo: null });
