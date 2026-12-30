import './SmallScreenNotice.css';

// Keep in step with SmallScreenNotice.css, which hides the rest of the page.
const small = typeof window.matchMedia === 'function' ? window.matchMedia('(max-width: 699px), (max-height: 480px) and (pointer: coarse)') : null;

/** Registered as this module loads, before any screen adds a key handler: a key pressed over the card must not play the
 * game hidden under it. The browser's own shortcuts still work. */
window.addEventListener('keydown', (e) => { if (small?.matches) e.stopImmediatePropagation(); }, true);

/** The game is laid out for a computer or a tablet: a smaller window gets this card instead (shown by its stylesheet). */
export function SmallScreenNotice() {
  return (
    <div className="small-screen" data-testid="small-screen">
      <h1>Legatum needs a bigger screen</h1>
      <p>Play on a computer or a tablet. Make this window wider, or turn your tablet sideways.</p>
    </div>
  );
}
