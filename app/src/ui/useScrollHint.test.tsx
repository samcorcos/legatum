// @vitest-environment happy-dom
import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, expect, test, vi } from 'vitest';
import { useScrollHint } from './useScrollHint';

const HINT = 25.84;
let content = 0;
let room = 0;

/** happy-dom has no layout: the box gets the panel's `room`, less the hint while it shows. */
function layout() {
  const hint = () => (document.querySelector('.unit-scroll-hint') ? HINT : 0);
  vi.spyOn(HTMLElement.prototype, 'clientHeight', 'get').mockImplementation(() => Math.round(Math.max(0, room - hint())));
  vi.spyOn(HTMLElement.prototype, 'scrollHeight', 'get').mockImplementation(() => Math.round(Math.max(content, room - hint())));
  vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) { return new DOMRect(0, 0, 0, this.matches('.unit-scroll-hint') ? HINT : Math.max(0, room - hint())); });
}
vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} });

function Panel({ n }: { n: number }) {
  const { scroll, overflow } = useScrollHint();
  return <div><div ref={scroll}>{n}</div>{overflow && <div className="unit-scroll-hint">Scroll for more</div>}</div>;
}
afterEach(() => { cleanup(); vi.restoreAllMocks(); });

test('the hint goes once the content fits without it, and stays while it does not', () => {
  layout();
  room = 388.2; content = 420;
  const { rerender } = render(<Panel n={0} />);
  expect(screen.queryByText('Scroll for more')).not.toBeNull();
  // Fits the panel, but not the panel less the hint's own height (the real 1000x600 numbers).
  content = 389;
  rerender(<Panel n={1} />);
  expect(screen.queryByText('Scroll for more')).toBeNull();
  content = 400;
  rerender(<Panel n={2} />);
  expect(screen.queryByText('Scroll for more')).not.toBeNull();
});
