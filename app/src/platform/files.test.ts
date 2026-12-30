import { gunzipSync, gzipSync } from 'node:zlib';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { DAMAGED_SAVE_MESSAGE, SaveFileError } from '../saveErrors';
import { loadFromFile, saveToFile } from './files';
import { MAX_SAVE_BYTES } from './saveLimits';

// A parse/stringify round trip would silently round these integers and change whitespace.
const contents = '{\n  "seed": 18446744073709551615, "bits": [9007199254740993], "name": "Étoile"\n}\n';
const utf8 = (s: string) => new TextEncoder().encode(s);
const fakeFile = (bytes: Uint8Array<ArrayBuffer>) => ({
  size: bytes.byteLength,
  arrayBuffer: async () => bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength),
});

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

describe('browser download/upload', () => {
  const anchor = { href: '', download: '', click: vi.fn() };
  const input = {
    type: '', accept: '', click: vi.fn(),
    files: [] as { size: number; arrayBuffer: () => Promise<ArrayBuffer> }[],
    onchange: null as (() => Promise<void>) | null,
    oncancel: null as (() => void) | null,
  };

  beforeEach(() => {
    anchor.click.mockClear();
    input.click.mockClear();
    input.files = [];
    vi.stubGlobal('document', {
      createElement: vi.fn((tag: string) => {
        if (tag === 'a') return anchor;
        if (tag === 'input') return input;
        throw new Error(`Unexpected element: ${tag}`);
      }),
    });
  });

  it('downloads gzipped bytes as .legatum and releases the blob URL', async () => {
    vi.useFakeTimers();
    const createUrl = vi.spyOn(URL, 'createObjectURL').mockReturnValue('blob:save');
    const revokeUrl = vi.spyOn(URL, 'revokeObjectURL').mockImplementation(() => {});
    await saveToFile(contents, 7);
    const blob = createUrl.mock.calls[0][0] as Blob;
    const raw = new Uint8Array(await blob.arrayBuffer());
    expect(raw[0]).toBe(0x1f);
    expect(raw[1]).toBe(0x8b);
    expect(gunzipSync(raw).toString('utf8')).toBe(contents);
    expect(blob.type).toBe('application/gzip');
    expect(anchor.href).toBe('blob:save');
    expect(anchor.download).toBe('legatum-turn-7.legatum');
    expect(anchor.click).toHaveBeenCalledOnce();
    expect(revokeUrl).not.toHaveBeenCalled();
    vi.runAllTimers();
    expect(revokeUrl).toHaveBeenCalledExactlyOnceWith('blob:save');
  });

  it('falls back to plain .legatum.json when CompressionStream is unavailable', async () => {
    vi.stubGlobal('CompressionStream', undefined);
    const createUrl = vi.spyOn(URL, 'createObjectURL').mockReturnValue('blob:plain');
    vi.spyOn(URL, 'revokeObjectURL').mockImplementation(() => {});
    await saveToFile(contents, 7);
    const blob = createUrl.mock.calls[0][0] as Blob;
    expect(await blob.text()).toBe(contents);
    expect(blob.type).toBe('application/json');
    expect(anchor.download).toBe('legatum-turn-7.legatum.json');
    expect(anchor.click).toHaveBeenCalledOnce();
  });

  describe('phone share sheet', () => {
    const IPHONE = 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148';
    const nav = (userAgent: string, share: (data: ShareData) => Promise<void>, canShare = true) =>
      vi.stubGlobal('navigator', { userAgent, platform: 'iPhone', maxTouchPoints: 5, share: vi.fn(share), canShare: vi.fn(() => canShare) });

    beforeEach(() => anchor.click.mockClear());

    it('shares gzipped bytes as a .legatum file on an iPhone, with no download', async () => {
      nav(IPHONE, async () => {});
      await saveToFile(contents, 7);
      const share = (navigator.share as unknown as ReturnType<typeof vi.fn>).mock.calls[0][0] as ShareData;
      const file = share.files![0];
      expect(file.name).toBe('legatum-turn-7.legatum');
      expect(file.type).toBe('application/gzip');
      expect(gunzipSync(new Uint8Array(await file.arrayBuffer())).toString('utf8')).toBe(contents);
      expect(anchor.click).not.toHaveBeenCalled();
    });

    it('saves nothing when the player closes the sheet', async () => {
      nav(IPHONE, async () => { throw Object.assign(new Error('closed'), { name: 'AbortError' }); });
      await saveToFile(contents, 7);
      expect(anchor.click).not.toHaveBeenCalled();
    });

    it('falls back to a download when the system refuses the share', async () => {
      vi.spyOn(URL, 'createObjectURL').mockReturnValue('blob:save');
      vi.spyOn(URL, 'revokeObjectURL').mockImplementation(() => {});
      nav(IPHONE, async () => { throw Object.assign(new Error('no'), { name: 'NotAllowedError' }); });
      await saveToFile(contents, 7);
      expect(anchor.click).toHaveBeenCalledOnce();
    });

    it('downloads when the device cannot share files', async () => {
      vi.spyOn(URL, 'createObjectURL').mockReturnValue('blob:save');
      vi.spyOn(URL, 'revokeObjectURL').mockImplementation(() => {});
      nav(IPHONE, async () => {}, false);
      await saveToFile(contents, 7);
      expect(navigator.share).not.toHaveBeenCalled();
      expect(anchor.click).toHaveBeenCalledOnce();
    });

    it('downloads on a desktop browser that can share', async () => {
      vi.spyOn(URL, 'createObjectURL').mockReturnValue('blob:save');
      vi.spyOn(URL, 'revokeObjectURL').mockImplementation(() => {});
      vi.stubGlobal('navigator', { userAgent: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Chrome/131', platform: 'MacIntel', maxTouchPoints: 0, share: vi.fn(), canShare: vi.fn(() => true) });
      await saveToFile(contents, 7);
      expect(navigator.share).not.toHaveBeenCalled();
      expect(anchor.click).toHaveBeenCalledOnce();
    });

    it('throws at once on a save too large to write', () => {
      nav(IPHONE, async () => {});
      expect(() => saveToFile('x'.repeat(MAX_SAVE_BYTES + 1), 7)).toThrow('64 MiB limit');
      expect(navigator.share).not.toHaveBeenCalled();
    });
  });

  it('clicks the upload input immediately and returns unchanged plain JSON text', async () => {
    const result = loadFromFile();
    expect(input.click).toHaveBeenCalledOnce();
    expect(input.type).toBe('file');
    expect(input.accept).toBe('.legatum,.json,application/json,application/gzip,application/x-gzip');
    input.files = [fakeFile(utf8(contents))];
    await input.onchange!();
    await expect(result).resolves.toBe(contents);
  });

  it('round-trips gzipped .legatum saves back to exact unchanged text', async () => {
    const createUrl = vi.spyOn(URL, 'createObjectURL').mockReturnValue('blob:save');
    vi.spyOn(URL, 'revokeObjectURL').mockImplementation(() => {});
    await saveToFile(contents, 7);
    const saved = new Uint8Array(await (createUrl.mock.calls[0][0] as Blob).arrayBuffer());

    const result = loadFromFile();
    input.files = [fakeFile(saved)];
    await input.onchange!();
    await expect(result).resolves.toBe(contents);
  });

  it('reports corrupt gzip saves with the damaged-save error', async () => {
    const result = loadFromFile();
    const failure = expect(result).rejects.toThrow(DAMAGED_SAVE_MESSAGE);
    input.files = [fakeFile(new Uint8Array([0x1f, 0x8b, 0x08, 0x00, 0xde, 0xad, 0xbe, 0xef]))];
    await input.onchange!();
    await failure;
    await expect(result).rejects.toBeInstanceOf(SaveFileError);
  });

  it('rejects a compressed save whose unpacked size exceeds 64 MiB', async () => {
    const bomb = Uint8Array.from(gzipSync(Buffer.alloc(MAX_SAVE_BYTES + 1024, 0x20)));
    expect(bomb.byteLength).toBeLessThan(1024 * 1024);
    const result = loadFromFile();
    const failure = expect(result).rejects.toThrow('64 MiB limit');
    input.files = [fakeFile(bomb)];
    await input.onchange!();
    await failure;
  });

  it('reports a clear error for compressed saves when DecompressionStream is unavailable', async () => {
    vi.stubGlobal('DecompressionStream', undefined);
    const compressed = Uint8Array.from(gzipSync(Buffer.from(contents, 'utf8')));
    const result = loadFromFile();
    const failure = expect(result).rejects.toThrow("This browser can't open this save file. Your save file is kept; update your browser, then try again.");
    input.files = [fakeFile(compressed)];
    await input.onchange!();
    await failure;
    await expect(result).rejects.toBeInstanceOf(SaveFileError);
  });

  it('puts the picker in the page while it is open (an app web view ignores a detached one)', async () => {
    const appendChild = vi.fn();
    const remove = vi.fn();
    vi.stubGlobal('document', { createElement: vi.fn(() => Object.assign(input, { remove })), body: { appendChild } });
    const result = loadFromFile();
    expect(appendChild).toHaveBeenCalledExactlyOnceWith(input);
    input.oncancel!();
    await expect(result).resolves.toBeNull();
    expect(remove).toHaveBeenCalledOnce();
  });

  it('returns null for an upload cancellation or an empty selection', async () => {
    const cancelled = loadFromFile();
    input.oncancel!();
    await expect(cancelled).resolves.toBeNull();
    const empty = loadFromFile();
    await input.onchange!();
    await expect(empty).resolves.toBeNull();
  });

  it('propagates upload read errors', async () => {
    const result = loadFromFile();
    const failure = expect(result).rejects.toThrow('Unreadable file');
    input.files = [{ size: 1, arrayBuffer: async () => { throw new Error('Unreadable file'); } }];
    await input.onchange!();
    await failure;
  });

  it('rejects an oversized browser upload before reading it', async () => {
    const result = loadFromFile();
    const arrayBuffer = vi.fn(async () => utf8(contents).buffer);
    input.files = [{ size: MAX_SAVE_BYTES + 1, arrayBuffer }];
    await input.onchange!();
    await expect(result).rejects.toThrow('64 MiB limit');
    expect(arrayBuffer).not.toHaveBeenCalled();
  });
});
