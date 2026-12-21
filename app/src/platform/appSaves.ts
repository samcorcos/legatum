// The iPhone app keeps a copy of each autosave the classic screens write, so its native game screens can continue a
// game played here (plans/native-client.md, Phase 2a PR 6). The app registers the `legatumAutosave` message handler on
// its web view (mobile/ios/App/LegatumEngine/Sources/LegatumEngine/NativeSaves.swift); everywhere else (the website,
// the desktop app, Safari) there is no such handler and nothing is sent.

import type { AutosaveDraft } from './autosaveStore';

interface MessageHandler { postMessage(message: unknown): void }
type WebKitWindow = Window & { webkit?: { messageHandlers?: Record<string, MessageHandler | undefined> } };

/** Send this autosave to the iPhone app, if the page is in it. Never throws: the game's own autosave is what counts. */
export function mirrorAutosaveToApp(draft: AutosaveDraft): void {
  try {
    const handler = (globalThis.window as WebKitWindow | undefined)?.webkit?.messageHandlers?.legatumAutosave;
    handler?.postMessage({ ...draft });
  } catch {
    // The app's copy is a convenience for its other screens; a failure here costs the player nothing.
  }
}
