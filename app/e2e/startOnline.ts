import type { Page } from '@playwright/test';
import { expect } from './fixtures';
import { listedGameName } from './listedName';
import { setMapSeed } from './mapSeed';

/** Host a small game from one page, seat the other as Alice, and start it: both are on turn 1. Needs the relay fixture. `query` goes on both addresses. */
export async function startOnline(host: Page, guest: Page, turnTimer?: string, query = '') {
  await host.goto('/?client=wasm' + query);
  await host.getByRole('button', { name: /^Multiplayer/ }).click();
  await host.getByLabel('Your name', { exact: true }).fill('Ada');
  await host.getByRole('button', { name: /^Host Game/ }).click();
  await expect(host.getByRole('heading', { name: 'Game room', exact: true })).toBeVisible();
  const small = host.getByRole('radiogroup', { name: 'Map size', exact: true }).getByRole('radio', { name: /^Small/ });
  await small.click();
  await expect(small).toBeChecked();
  await setMapSeed(host, '9001');
  if (turnTimer) await host.getByLabel('Turn timer', { exact: true }).selectOption(turnTimer);

  await guest.goto('/?client=wasm' + query);
  await guest.getByRole('button', { name: /^Multiplayer/ }).click();
  await guest.getByRole('button', { name: /^Join Game/ }).click();
  const row = guest.locator('.online-room').filter({ hasText: await listedGameName(host) });
  await expect(row).toHaveCount(1, { timeout: 20_000 });
  await row.getByRole('button', { name: /^Join/ }).click();
  await guest.getByLabel('Your name', { exact: true }).fill('Alice');
  await guest.getByRole('button', { name: /^Ready Lock/ }).click();

  const start = host.getByRole('button', { name: /^Start game/ });
  await expect(start).toBeEnabled();
  await start.click();
  for (const page of [host, guest]) {
    await expect(page.getByTestId('turn-number')).toHaveText('1');
    const gotIt = page.getByRole('button', { name: 'Got it', exact: true });
    if (await gotIt.count()) await gotIt.click();
  }
}
