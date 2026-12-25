// The camera, painted counters and 3D roster use one eased clock. At
// progress 1 the counter is at the far end of the final edge.
export function glideSegment(length: number, progress: number) {
  const position = progress * (length - 1);
  const index = Math.min(length - 2, Math.floor(position));
  return {index, fraction: position - index};
}
