// @vitest-environment happy-dom
// A refusal links the material it is short of to its top-bar chip: "10 Iron" keeps its number and painted icon inside the link.
import { renderToStaticMarkup } from 'react-dom/server';
import { expect, it } from 'vitest';
import { ResourceReason } from './ResourceReason';

const render = (text: string) => {
  const host = document.createElement('div');
  host.innerHTML = renderToStaticMarkup(<ResourceReason text={text} resource="Iron" inButton />);
  return host;
};

it('links the whole amount, icon and all, and leaves the rest as text', () => {
  const host = render('Needs 10 Iron: you have 4. +2 a turn, ready in 3 turns.');
  const link = host.querySelector('.resource-reason-link')!;
  expect(link.textContent).toBe('10 Iron');
  expect(link.querySelector('.amt-iron .amt-icon')).not.toBeNull();
  expect(host.textContent).toBe('Needs 10 Iron: you have 4. +2 a turn, ready in 3 turns.');
});

it('links nothing in a refusal about something else', () => {
  expect(render('Research Gunpowder first.').querySelector('.resource-reason-link')).toBeNull();
});
