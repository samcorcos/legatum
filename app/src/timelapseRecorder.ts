/**
 * Lightweight browser canvas recorder for AI-vs-AI timelapse videos (.webm).
 * Captures only the map `<canvas>` stream (no DOM HUD chrome), so recorded
 * timelapses stay clean even while Observer playback controls are on screen.
 */

const MIME_CANDIDATES = [
  'video/webm;codecs=vp9',
  'video/webm;codecs=vp8',
  'video/webm',
] as const;

export interface TimelapseRecorderCallbacks {
  onStop?: (filename: string, bytes: number) => void;
  onError?: (message: string) => void;
}

export interface TimelapseRecorderHandle {
  stop(endTurn?: number): void;
  isRecording(): boolean;
}

export function pickTimelapseMimeType(): string | null {
  if (typeof MediaRecorder === 'undefined') return null;
  if (typeof MediaRecorder.isTypeSupported !== 'function') return 'video/webm';
  for (const mime of MIME_CANDIDATES) {
    if (MediaRecorder.isTypeSupported(mime)) return mime;
  }
  return '';
}

export function isTimelapseRecordingSupported(): boolean {
  if (typeof MediaRecorder === 'undefined') return false;
  if (typeof HTMLCanvasElement === 'undefined') return false;
  return typeof HTMLCanvasElement.prototype.captureStream === 'function';
}

export function timelapseFilename(startTurn: number, endTurn: number): string {
  const from = Math.max(1, Math.floor(startTurn));
  const to = Math.max(from, Math.floor(endTurn));
  return `legatum-timelapse-t${from}-t${to}.webm`;
}

function downloadBlob(blob: Blob, filename: string) {
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export function startTimelapseRecording(
  canvas: HTMLCanvasElement,
  startTurn: number,
  callbacks: TimelapseRecorderCallbacks = {},
  fps = 30,
): TimelapseRecorderHandle {
  if (!isTimelapseRecordingSupported()) {
    throw new Error('This browser cannot record canvas video.');
  }
  const stream = canvas.captureStream(fps);
  const mimeType = pickTimelapseMimeType();
  const options: MediaRecorderOptions = mimeType
    ? { mimeType, videoBitsPerSecond: 6_000_000 }
    : { videoBitsPerSecond: 6_000_000 };
  const recorder = new MediaRecorder(stream, options);
  const chunks: Blob[] = [];
  let finalTurn = startTurn;
  let stopped = false;

  const stopTracks = () => {
    for (const track of stream.getTracks()) track.stop();
  };

  recorder.ondataavailable = (ev: BlobEvent) => {
    if (ev.data && ev.data.size > 0) chunks.push(ev.data);
  };
  recorder.onerror = () => {
    stopped = true;
    stopTracks();
    callbacks.onError?.('Could not record the timelapse video.');
  };
  recorder.onstop = () => {
    stopped = true;
    stopTracks();
    const blob = new Blob(chunks, { type: mimeType || 'video/webm' });
    const filename = timelapseFilename(startTurn, finalTurn);
    if (blob.size > 0) downloadBlob(blob, filename);
    callbacks.onStop?.(filename, blob.size);
  };

  recorder.start(250);

  return {
    stop(endTurn?: number) {
      if (typeof endTurn === 'number') finalTurn = endTurn;
      if (stopped || recorder.state === 'inactive') return;
      stopped = true;
      recorder.stop();
    },
    isRecording() {
      return !stopped && recorder.state !== 'inactive';
    },
  };
}
