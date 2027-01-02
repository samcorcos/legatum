import { vi } from 'vitest';
import { refreshAccount, resetAccountStateForTest, setAccountsUrlForTest } from '../platform/accounts';

export const sessionKey = 'legatum.account.v1';
export const feedbackAccount = (id = 'a') => ({ id, email: id + '@example.invalid', liveFeedbackAllowed: true });

/** A session on disk is insufficient. Let the account service confirm the grant. */
export async function approveFeedback() {
  setAccountsUrlForTest('https://account.invalid');
  localStorage.setItem(sessionKey, JSON.stringify({ token: 'test-a', account: feedbackAccount() }));
  resetAccountStateForTest();
  vi.stubGlobal('fetch', async () => Response.json({ account: feedbackAccount() }));
  await refreshAccount();
}

export function forgetFeedbackAccount() {
  localStorage.removeItem(sessionKey);
  setAccountsUrlForTest(null);
  resetAccountStateForTest();
  vi.unstubAllGlobals();
}
