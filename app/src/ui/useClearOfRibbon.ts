import { useLayoutEffect, type RefObject } from 'react';
import { laneDrop } from '../celebrate/laneDrop';

/**
 * A wide leader ribbon reaches over the middle of the map: a notice there sits under it, never on a portrait. Measures
 * how far down that is and sets it on `.game` as `property`, for the notice's stylesheet and whatever stands under the
 * notice. `key` is what the notice says. `height` names a second property for the notice's own height.
 */
export function useClearOfRibbon(box: RefObject<HTMLElement | null>, property: `--${string}`, key: unknown, height?: `--${string}`) {
  useLayoutEffect(() => {
    const el = box.current, game = el?.closest<HTMLElement>('.game'), ribbon = game?.querySelector('.leader-ribbon');
    if (!el || !game || !ribbon) return;
    let drop = 0;
    const measure = () => {
      drop = laneDrop(el.getBoundingClientRect(), ribbon.getBoundingClientRect(), drop);
      game.style.setProperty(property, `${drop}px`);
      if (height) game.style.setProperty(height, `${el.offsetHeight}px`);
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    observer.observe(ribbon);
    window.addEventListener('resize', measure);
    return () => { observer.disconnect(); window.removeEventListener('resize', measure); game.style.removeProperty(property); if (height) game.style.removeProperty(height); };
  }, [box, property, key, height]);
}
