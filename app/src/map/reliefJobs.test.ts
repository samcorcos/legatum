// Relief patches arrive from a worker after the asking draw has finished. Whoever draws terrain (the game map, the title
// backdrop) must hear about a late arrival, or a range stays unpainted until something else repaints.
import { afterEach, describe, expect, it, vi } from 'vitest';

class FakeWorker {
  static last: FakeWorker | null = null;
  posted: unknown[] = [];
  private onMsg: ((ev: MessageEvent) => void) | null = null;
  constructor() { FakeWorker.last = this; }
  addEventListener(_t: string, cb: (ev: MessageEvent) => void) { this.onMsg = cb; }
  postMessage(m: unknown) { this.posted.push(m); }
  reply(data: unknown) { this.onMsg?.({ data } as MessageEvent); }
}

afterEach(() => { vi.unstubAllGlobals(); vi.resetModules(); });

describe('relief jobs', () => {
  it('reports pending work, then tells listeners when a patch lands late', async () => {
    vi.stubGlobal('Worker', FakeWorker);
    const jobs = await import('./reliefJobs');
    const heard = vi.fn();
    const off = jobs.onReliefLoad(heard);
    expect(jobs.requestRelief(4, 4, new Uint8Array(16), [5], 'sig-a')).toBeNull();
    // Asking again while it is building does not queue a second job.
    expect(jobs.requestRelief(4, 4, new Uint8Array(16), [5], 'sig-a')).toBeNull();
    expect(FakeWorker.last!.posted).toHaveLength(1);
    expect(jobs.reliefPending()).toBe(true);
    expect(jobs.takeRelief()).toEqual([]);
    const id = (FakeWorker.last!.posted[0] as { id: number }).id;
    FakeWorker.last!.reply({ id, patch: { sig: 'sig-a' } });
    expect(heard).toHaveBeenCalledTimes(1);
    expect(jobs.reliefPending()).toBe(false);
    expect(jobs.takeRelief().map((p) => p.sig)).toEqual(['sig-a']);
    off();
  });

  it('builds at once where there is no worker', async () => {
    vi.stubGlobal('Worker', undefined);
    const jobs = await import('./reliefJobs');
    const codes = new Uint8Array(16).fill(3);
    codes[5] = 9;
    const patch = jobs.requestRelief(4, 4, codes, [5], 'sig-b');
    expect(patch?.sig).toBe('sig-b');
    expect(jobs.reliefPending()).toBe(false);
  });
});
