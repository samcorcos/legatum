import { useEffect, type ComponentProps, type ComponentType } from 'react';
import type RustMap from './RustMap';

type Loaded = { default: ComponentType<ComponentProps<typeof RustMap>> };

/** The Rust map's own chunk. If it cannot be downloaded, what comes back only asks for the ordinary map. */
export const loadRustMap = (load: () => Promise<Loaded> = () => import('./RustMap')): Promise<Loaded> =>
  load().catch((why: unknown) => {
    console.warn('The Rust map did not load:', why);
    return { default: function NoRustMap({ onFail }) { useEffect(onFail, [onFail]); return null; } };
  });
