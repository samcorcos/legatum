/**
 * Lightweight browser canvas recorder for AI-vs-AI timelapse videos.
 * Captures only the map `<canvas>` stream (no DOM HUD chrome), so recorded
 * timelapses stay clean even while Observer playback controls are on screen.
 */

const MIME_CANDIDATES = [
  'video/webm;codecs=vp9',
  'video/webm;codecs=vp8',
  'video/webm',
  'video/mp4',
] as const;

export interface TimelapseRecorderCallbacks {
  onStop?: (filename: string, bytes: number) => void;
  onCancel?: () => void;
  onError?: (message: string) => void;
  /** Skip triggering an automatic browser download on stop (e.g. in tests). */
  suppressDownload?: boolean;
}

export interface TimelapseRecorderHandle {
  stop(endTurn?: number): void;
  cancel(): void;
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

export function timelapseExtension(mimeType: string): string {
  const normalized = mimeType.toLowerCase().split(';')[0].trim();
  if (normalized === 'video/mp4') return 'mp4';
  if (normalized === 'video/ogg') return 'ogv';
  if (normalized === 'video/x-matroska') return 'mkv';
  return 'webm';
}

export function timelapseFilename(startTurn: number, endTurn: number, mimeType = 'video/webm'): string {
  const from = Math.max(1, Math.floor(startTurn));
  const to = Math.max(from, Math.floor(endTurn));
  return `legatum-timelapse-t${from}-t${to}.${timelapseExtension(mimeType)}`;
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
    throw new Error('This browser cannot record video.');
  }
  // Retain the original stream across mode changes, including a switch to
  // 3D while recording. The detached replay exporter has no map layers.
  const map = canvas.hasAttribute('data-game-map');
  function captureLayers(enabled: boolean) {
    if (!map) return;
    canvas.toggleAttribute('data-map-recording', enabled);
    canvas.dispatchEvent(new Event('legatum-map-recording'));
  }
  captureLayers(true);
  let stream: MediaStream;
  try {
    stream = canvas.captureStream(fps);
  } catch (err) {
    captureLayers(false);
    throw err;
  }
  const stopTracks = () => {
    captureLayers(false);
    for (const track of stream.getTracks()) track.stop();
  };

  const preferredMime = pickTimelapseMimeType();
  const options: MediaRecorderOptions = preferredMime
    ? { mimeType: preferredMime, videoBitsPerSecond: 6_000_000 }
    : { videoBitsPerSecond: 6_000_000 };

  let recorder: MediaRecorder;
  try {
    recorder = new MediaRecorder(stream, options);
  } catch (err) {
    stopTracks();
    throw err;
  }

  type RecorderPhase = 'recording' | 'finalizing' | 'cancelling' | 'done' | 'cancelled' | 'error';

  const chunks: Blob[] = [];
  let finalTurn = startTurn;
  let phase: RecorderPhase = 'recording';

  recorder.ondataavailable = (ev: BlobEvent) => {
    if ((phase === 'recording' || phase === 'finalizing') && ev.data && ev.data.size > 0) {
      chunks.push(ev.data);
    }
  };
  recorder.onerror = () => {
    if (phase === 'done' || phase === 'cancelled' || phase === 'error') return;
    const wasCancelling = phase === 'cancelling';
    phase = wasCancelling ? 'cancelled' : 'error';
    chunks.length = 0;
    stopTracks();
    if (wasCancelling) callbacks.onCancel?.();
    else callbacks.onError?.('Could not record the timelapse video.');
  };
  recorder.onstop = () => {
    if (phase === 'done' || phase === 'cancelled' || phase === 'error') return;
    if (phase === 'cancelling') {
      phase = 'cancelled';
      chunks.length = 0;
      stopTracks();
      callbacks.onCancel?.();
      return;
    }
    phase = 'done';
    stopTracks();
    const actualMime = recorder.mimeType || chunks[0]?.type || preferredMime || 'video/webm';
    const blob = new Blob(chunks, { type: actualMime });
    const filename = timelapseFilename(startTurn, finalTurn, actualMime);
    if (blob.size > 0 && !callbacks.suppressDownload) downloadBlob(blob, filename);
    callbacks.onStop?.(filename, blob.size);
  };

  try {
    recorder.start(250);
  } catch (err) {
    phase = 'error';
    stopTracks();
    throw err;
  }

  return {
    stop(endTurn?: number) {
      if (typeof endTurn === 'number') finalTurn = endTurn;
      if (phase !== 'recording' || recorder.state === 'inactive') return;
      phase = 'finalizing';
      try {
        recorder.stop();
      } catch {
        if (phase === 'finalizing') {
          phase = 'error';
          stopTracks();
          callbacks.onError?.('Could not record the timelapse video.');
        }
      }
    },
    cancel() {
      if (phase !== 'recording' && phase !== 'finalizing') return;
      const wasFinalizing = phase === 'finalizing';
      chunks.length = 0;
      if (wasFinalizing || recorder.state === 'inactive') {
        phase = 'cancelled';
        stopTracks();
        callbacks.onCancel?.();
        return;
      }
      phase = 'cancelling';
      try {
        recorder.stop();
      } catch {
        if (phase === 'cancelling') {
          phase = 'cancelled';
          stopTracks();
          callbacks.onCancel?.();
        }
      }
    },
    isRecording() {
      return phase === 'recording' && recorder.state !== 'inactive';
    },
  };
}
