// @vitest-environment happy-dom
import { afterEach, beforeEach, expect, it } from 'vitest';
import { installBrowserMenuGuard } from './browserMenu';

let uninstall: () => void;
beforeEach(() => { uninstall = installBrowserMenuGuard(); });
afterEach(() => { uninstall(); document.body.innerHTML = ''; });

/** Fires `type` on the first `selector` in `html`; true when the browser's own behaviour was stopped. */
function stopped(type: string, html: string, selector: string): boolean {
  document.body.innerHTML = html;
  const e = new Event(type, { bubbles: true, cancelable: true });
  document.querySelector(selector)!.dispatchEvent(e);
  return e.defaultPrevented;
}

it('stops the browser menu on panels, buttons, pictures, dialogs and sliders', () => {
  expect(stopped('contextmenu', '<aside><p>Bern</p></aside>', 'p')).toBe(true);
  expect(stopped('contextmenu', '<button><img alt=""></button>', 'img')).toBe(true);
  expect(stopped('contextmenu', '<dialog open><h2>Research</h2></dialog>', 'dialog')).toBe(true);
  expect(stopped('contextmenu', '<input type="range">', 'input')).toBe(true);
});

it('leaves the menu on typing fields and links', () => {
  expect(stopped('contextmenu', '<input>', 'input')).toBe(false);
  expect(stopped('contextmenu', '<textarea></textarea>', 'textarea')).toBe(false);
  expect(stopped('contextmenu', '<a href="https://example.com"><b>Source</b></a>', 'b')).toBe(false);
});

it('stops pictures and links from being dragged off the page', () => {
  expect(stopped('dragstart', '<img alt="">', 'img')).toBe(true);
  expect(stopped('dragstart', '<a href="https://example.com">Source</a>', 'a')).toBe(true);
  expect(stopped('dragstart', '<input>', 'input')).toBe(false);
});

it('uninstalls cleanly', () => {
  uninstall();
  expect(stopped('contextmenu', '<p>Bern</p>', 'p')).toBe(false);
  expect(stopped('dragstart', '<img alt="">', 'img')).toBe(false);
});
