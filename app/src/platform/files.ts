import { checkSaveBytes, checkSaveText } from './saveLimits';

// File contents are opaque. Parsing and re-serializing engine JSON rounds its u64s.

/**
 * A phone or tablet saves through the share sheet (Save to Files, AirDrop, Mail): the iPhone app's web view ignores a
 * download link, and a phone browser drops a download where players can't find it. A desktop downloads the file.
 */
function shareFile(contents: string, name: string): File | null {
  const nav = globalThis.navigator;
  if (typeof nav?.share !== 'function' || typeof nav.canShare !== 'function' || typeof File === 'undefined') return null;
  const ios = /iPhone|iPad|iPod/.test(nav.userAgent ?? '') || (nav.platform === 'MacIntel' && (nav.maxTouchPoints ?? 0) > 1);
  const touch = globalThis.matchMedia?.('(pointer: coarse)').matches ?? false;
  if (!ios && !touch) return null;
  const file = new File([contents], name, { type: 'application/json' });
  return nav.canShare({ files: [file] }) ? file : null;
}

function download(contents: string, name: string): void {
  const blob = new Blob([contents], { type: 'application/json' });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = name;
  try {
    a.click();
  } finally {
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }
}

/**
 * Saves the game as a file. Throws at once on a save too large to write; the share sheet is opened in the same tap
 * (it needs the gesture), and a share the system refuses falls back to a download. Closing the sheet saves nothing.
 */
export function saveToFile(contents: string, turn: number): Promise<void> {
  checkSaveText(contents);
  const name = `legatum-turn-${turn}.legatum.json`;
  const file = shareFile(contents, name);
  if (file) {
    return globalThis.navigator.share({ files: [file], title: name }).catch((error: unknown) => {
      if ((error as { name?: string } | null)?.name === 'AbortError') return;
      download(contents, name);
    });
  }
  download(contents, name);
  return Promise.resolve();
}

/** Returns the exact file text, or null when the picker is cancelled. */
export async function loadFromFile(): Promise<string | null> {
  return new Promise((resolve, reject) => {
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = '.legatum,.json,application/json';
    // In the page while the picker is open: a web view inside an app (the iPhone app) opens no picker for a detached input.
    input.hidden = true;
    document.body?.appendChild(input);
    const done = () => input.remove?.();
    input.oncancel = () => { done(); resolve(null); };
    input.onchange = async () => {
      done();
      try {
        const file = input.files?.[0];
        if (!file) { resolve(null); return; }
        checkSaveBytes(file.size);
        const text = await file.text();
        checkSaveText(text);
        resolve(text);
      } catch (error) {
        reject(error);
      }
    };
    input.click();
  });
}
