import { expect, it } from 'vitest';
import { inviteLink } from './invite';

it('encodes room ids safely in the invite link without allowing parameter or fragment injection', () => {
  const normal = new URL(inviteLink('room12345678'));
  expect(normal.searchParams.get('join')).toBe('room12345678');

  const injected = new URL(inviteLink('evil&menu=solo&open=save#frag'));
  expect(injected.searchParams.get('join')).toBe('evil&menu=solo&open=save#frag');
  expect(injected.searchParams.get('menu')).toBeNull();
  expect(injected.searchParams.get('open')).toBeNull();
  expect(injected.hash).toBe('');
});
