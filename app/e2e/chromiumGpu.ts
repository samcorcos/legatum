import { accessSync, constants } from 'node:fs';

export const LINUX_HARDWARE_GPU_ARGS = [
  '--use-gl=angle',
  '--use-angle=vulkan',
  '--enable-features=Vulkan',
  '--enable-unsafe-webgpu',
  '--ignore-gpu-blocklist',
  '--disable-software-rasterizer',
] as const;

export function hasLinuxHardwareGpu(): boolean {
  if (process.platform !== 'linux' || process.env.LEGATUM_SOFTWARE === '1') return false;
  try {
    accessSync('/dev/dri/renderD128', constants.R_OK | constants.W_OK);
    return true;
  } catch {
    return false;
  }
}

export function mergeChromiumArgs(existing: readonly string[] | undefined, extra: readonly string[]): string[] {
  const out = [...(existing ?? [])];
  for (const arg of extra) {
    if (!out.includes(arg)) out.push(arg);
  }
  return out;
}
