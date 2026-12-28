import { describe, expect, it } from 'vitest';
import { hasLinuxHardwareGpu, LINUX_HARDWARE_GPU_ARGS, mergeChromiumArgs } from '../../e2e/chromiumGpu';

describe('chromiumGpu helper', () => {
  it('merges extra launch args without duplicating existing flags', () => {
    const merged = mergeChromiumArgs(
      ['--ignore-gpu-blocklist', '--no-sandbox'],
      LINUX_HARDWARE_GPU_ARGS,
    );
    expect(merged).toContain('--no-sandbox');
    expect(merged).toContain('--use-angle=vulkan');
    expect(merged).toContain('--disable-software-rasterizer');
    expect(merged.filter((a) => a === '--ignore-gpu-blocklist')).toHaveLength(1);
  });

  it('respects LEGATUM_SOFTWARE=1 opt-out', () => {
    const prev = process.env.LEGATUM_SOFTWARE;
    process.env.LEGATUM_SOFTWARE = '1';
    try {
      expect(hasLinuxHardwareGpu()).toBe(false);
    } finally {
      if (prev === undefined) delete process.env.LEGATUM_SOFTWARE;
      else process.env.LEGATUM_SOFTWARE = prev;
    }
  });
});
