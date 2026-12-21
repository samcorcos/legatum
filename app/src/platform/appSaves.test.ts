import { afterEach, describe, expect, it, vi } from 'vitest';
import { mirrorAutosaveToApp } from './appSaves';

const draft = { campaign: 'c1', turn: 4, savedAt: '2026-12-21T00:00:00.000Z', label: 'Player 1', faction: 'Rome', text: '{"format":"legatum-save"}' };

describe('mirrorAutosaveToApp', () => {
  afterEach(() => { vi.unstubAllGlobals(); });

  it('posts the autosave record to the iPhone app when its handler is there', () => {
    const postMessage = vi.fn();
    vi.stubGlobal('window', { webkit: { messageHandlers: { legatumAutosave: { postMessage } } } });
    mirrorAutosaveToApp(draft);
    expect(postMessage).toHaveBeenCalledWith(draft);
  });

  it('does nothing outside the app, and never throws', () => {
    expect(() => mirrorAutosaveToApp(draft)).not.toThrow();
    vi.stubGlobal('window', {});
    expect(() => mirrorAutosaveToApp(draft)).not.toThrow();
    vi.stubGlobal('window', { webkit: { messageHandlers: { legatumAutosave: { postMessage: () => { throw new Error('gone'); } } } } });
    expect(() => mirrorAutosaveToApp(draft)).not.toThrow();
  });
});
