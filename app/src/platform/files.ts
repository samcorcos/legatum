import { DAMAGED_SAVE_MESSAGE, SaveFileError } from '../saveErrors';
import { checkSaveBytes, checkSaveText, MAX_SAVE_BYTES } from './saveLimits';

// File contents are opaque. Parsing and re-serializing engine JSON rounds its u64s.

const GZIP_MAGIC_0 = 0x1f;
const GZIP_MAGIC_1 = 0x8b;
const GUNZIP_CHUNK_BYTES = 64 * 1024;
const UNSUPPORTED_COMPRESSED_SAVE_MESSAGE =
  "This browser can't open this save file. Your save file is kept; update your browser, then try again.";

const isGzip = (bytes: Uint8Array): boolean =>
  bytes.byteLength >= 2 && bytes[0] === GZIP_MAGIC_0 && bytes[1] === GZIP_MAGIC_1;

async function gzipText(text: string): Promise<ArrayBuffer | null> {
  if (typeof CompressionStream === 'undefined') return null;
  try {
    const stream = new Blob([text]).stream().pipeThrough(new CompressionStream('gzip'));
    return await new Response(stream).arrayBuffer();
  } catch {
    return null;
  }
}

async function gunzipCapped(bytes: Uint8Array<ArrayBuffer>): Promise<Uint8Array<ArrayBuffer>> {
  if (typeof DecompressionStream === 'undefined') {
    throw new SaveFileError(UNSUPPORTED_COMPRESSED_SAVE_MESSAGE, 'DecompressionStream is unavailable');
  }
  let pos = 0;
  const input = new ReadableStream<BufferSource>({
    pull(controller) {
      if (pos >= bytes.byteLength) { controller.close(); return; }
      controller.enqueue(bytes.subarray(pos, pos + GUNZIP_CHUNK_BYTES));
      pos += GUNZIP_CHUNK_BYTES;
    },
  });
  const reader = input.pipeThrough(new DecompressionStream('gzip')).getReader();
  const chunks: Uint8Array[] = [];
  let total = 0;
  let tooLarge = false;
  try {
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      total += value.byteLength;
      if (total > MAX_SAVE_BYTES) {
        tooLarge = true;
        await reader.cancel().catch(() => {});
        break;
      }
      chunks.push(value);
    }
  } catch (error) {
    await reader.cancel().catch(() => {});
    throw new SaveFileError(DAMAGED_SAVE_MESSAGE, `compressed save could not be unpacked: ${String(error)}`);
  }
  if (tooLarge) checkSaveBytes(total);
  const out = new Uint8Array(total);
  let offset = 0;
  for (const chunk of chunks) {
    out.set(chunk, offset);
    offset += chunk.byteLength;
  }
  return out;
}

/**
 * A phone or tablet saves through the share sheet (Save to Files, AirDrop, Mail): the iPhone app's web view ignores a
 * download link, and a phone browser drops a download where players can't find it. A desktop downloads the file.
 */
function shareFile(payload: BlobPart, name: string, type: string): File | null {
  const nav = globalThis.navigator;
  if (typeof nav?.share !== 'function' || typeof nav.canShare !== 'function' || typeof File === 'undefined') return null;
  const ios = /iPhone|iPad|iPod/.test(nav.userAgent ?? '') || (nav.platform === 'MacIntel' && (nav.maxTouchPoints ?? 0) > 1);
  const touch = globalThis.matchMedia?.('(pointer: coarse)').matches ?? false;
  if (!ios && !touch) return null;
  const file = new File([payload], name, { type });
  return nav.canShare({ files: [file] }) ? file : null;
}

function download(payload: BlobPart, name: string, type: string): void {
  const blob = new Blob([payload], { type });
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

async function writeSaveFile(contents: string, turn: number): Promise<void> {
  const gz = await gzipText(contents);
  const payload: BlobPart = gz ?? contents;
  const name = gz ? `legatum-turn-${turn}.legatum` : `legatum-turn-${turn}.legatum.json`;
  const type = gz ? 'application/gzip' : 'application/json';
  const file = shareFile(payload, name, type);
  if (file) {
    return globalThis.navigator.share({ files: [file], title: name }).catch((error: unknown) => {
      if ((error as { name?: string } | null)?.name === 'AbortError') return;
      download(payload, name, type);
    });
  }
  download(payload, name, type);
}

/**
 * Saves the game as a compressed `.legatum` file (falling back to plain `.legatum.json` if gzip is unavailable).
 * Throws at once on a save too large to write; a phone or tablet uses the share sheet and falls back to a download
 * if the system refuses the share. Closing the sheet saves nothing.
 */
export function saveToFile(contents: string, turn: number): Promise<void> {
  checkSaveText(contents);
  return writeSaveFile(contents, turn);
}

/** Decodes raw save-file bytes, transparently unpacking gzipped `.legatum` saves and enforcing the 64 MiB cap. */
async function decodeSaveBytes(bytes: Uint8Array<ArrayBuffer>): Promise<string> {
  const compressed = isGzip(bytes);
  const plain = compressed ? await gunzipCapped(bytes) : bytes;
  checkSaveBytes(plain.byteLength);
  let text: string;
  try {
    text = new TextDecoder('utf-8', { fatal: compressed }).decode(plain);
  } catch (error) {
    throw new SaveFileError(DAMAGED_SAVE_MESSAGE, `compressed save is not valid UTF-8: ${String(error)}`);
  }
  checkSaveText(text);
  return text;
}

/** Returns the exact save text (unpacking gzipped `.legatum` files automatically), or null when the picker is cancelled. */
export async function loadFromFile(): Promise<string | null> {
  return new Promise((resolve, reject) => {
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = '.legatum,.json,application/json,application/gzip,application/x-gzip';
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
        const bytes = new Uint8Array(await file.arrayBuffer());
        resolve(await decodeSaveBytes(bytes));
      } catch (error) {
        reject(error);
      }
    };
    input.click();
  });
}
