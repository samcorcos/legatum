// Sound for the videos: mixes a storyboard's music and effects, sets the loudness, and finds the hits to cut on.
//   node docs/media/src/sound.mjs hits <track.m4a> [from] [to]     prints the track's strongest hits, to choose cuts by
// Only CC0 sound is allowed (it needs no credit on the video): every file is looked up in app/public/audio/manifest.json.
import { readFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
const root = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");
const audio = join(root, "app/public/audio");
export const FFMPEG = process.env.FFMPEG ?? "ffmpeg";
export function ffmpeg(args, opts = {}) {
  const r = spawnSync(FFMPEG, ["-hide_banner", "-nostdin", "-y", ...args], { maxBuffer: 1 << 30, ...opts });
  if (r.error) throw r.error;
  if (r.status !== 0) throw new Error(`ffmpeg failed:\n${r.stderr.toString().slice(-2500)}`);
  return r;
}

export function cc0(file) {
  const entry = JSON.parse(readFileSync(join(audio, "manifest.json"), "utf8")).find((e) => e.file === file);
  if (entry?.license !== "CC0-1.0") throw new Error(`${file}: the videos may only use CC0 sound, and the audio manifest says ${entry?.license ?? "nothing"}`);
  return { ...entry, path: join(audio, file) };
}

// music.parts are cuts of a track, [from, to] in seconds, joined end to end (cut on the same beat of the bar).
// sfx: { file, at, gain (dB), from, for }, times in seconds of the finished video.
export function mix(board, total, out, lufs = -14) {
  const inputs = [], graph = [], JOIN = 0.03;
  const { parts, fadeIn = 0.02, fadeOut = 1.5 } = board.music;
  parts.forEach((p, i) => {
    const lead = i ? JOIN : 0; // each part starts slightly early, under the end of the one before it
    inputs.push("-i", cc0(p.file).path);
    graph.push(`[${i}:a]atrim=${p.from - lead}:${p.to},asetpts=PTS-STARTPTS,aresample=48000,aformat=channel_layouts=stereo[m${i}]`);
  });
  let last = "m0";
  for (let i = 1; i < parts.length; i++) { graph.push(`[${last}][m${i}]acrossfade=d=${JOIN}:c1=qsin:c2=qsin[j${i}]`); last = `j${i}`; }
  graph.push(`[${last}]afade=t=in:d=${fadeIn},afade=t=out:st=${total - fadeOut}:d=${fadeOut}:curve=qsin[music]`);
  const layers = ["[music]"];
  (board.sfx ?? []).forEach((s, i) => {
    const d = s.for ?? 2.5, ms = Math.round(s.at * 1000);
    inputs.push("-i", cc0(s.file).path);
    graph.push(`[${parts.length + i}:a]atrim=${s.from ?? 0}:${(s.from ?? 0) + d},asetpts=PTS-STARTPTS,aresample=48000,aformat=channel_layouts=stereo,afade=t=in:d=${s.fadeIn ?? 0.01},afade=t=out:st=${d - (s.fadeOut ?? 0.3)}:d=${s.fadeOut ?? 0.3},volume=${s.gain ?? 0}dB,adelay=${ms}|${ms}[f${i}]`);
    layers.push(`[f${i}]`);
  });
  graph.push(`${layers.join("")}amix=inputs=${layers.length}:normalize=0:duration=longest,apad,atrim=0:${total}[mix]`);
  const render = (tail) => ffmpeg([...inputs, "-filter_complex", `${graph.join(";")};[mix]${tail}[out]`, "-map", "[out]", "-c:a", "pcm_s24le", out]);
  render("anull");
  // A limiter takes a little loudness away, so set the gain, measure, and correct once.
  const raw = loudness(out).lufs;
  const set = (gain) => { render(`volume=${gain}dB,alimiter=limit=-2dB:level=false:attack=5:release=80`); return loudness(out); };
  const first = set(lufs - raw);
  return Math.abs(first.lufs - lufs) > 0.3 ? set(lufs - raw + (lufs - first.lufs)) : first;
}

export function loudness(file) {
  const s = ffmpeg(["-i", file, "-map", "0:a", "-af", "ebur128=peak=true", "-f", "null", "-"]).stderr.toString().split("Summary:")[1];
  return { lufs: Number(/I:\s+(-?[\d.]+)/.exec(s)[1]), peak: Number(/Peak:\s+(-?[\d.]+)/.exec(s)[1]) };
}

// The hits: where the drums and basses (below 160 Hz) suddenly get louder. Returns [{ t, strength }], 1 = the strongest.
export function hits(file, from = 0, to = 1e6) {
  const sr = 4000, w = 240, hop = 20; // compares the 60 ms after a moment with the 60 ms before it, every 5 ms
  const pcm = ffmpeg(["-loglevel", "error", "-ss", String(from), "-t", String(to - from), "-i", file, "-map", "0:a", "-ac", "1", "-af", "lowpass=f=160:p=2", "-ar", String(sr), "-f", "f32le", "-"]).stdout;
  const x = new Float32Array(pcm.buffer.slice(pcm.byteOffset, pcm.byteOffset + (pcm.length & ~3)));
  const power = new Float64Array(x.length + 1);
  x.forEach((v, i) => { power[i + 1] = power[i] + v * v; });
  const level = (i) => Math.sqrt(Math.max(0, power[Math.min(x.length, Math.max(0, i + w))] - power[Math.max(0, i)]) / w);
  const rise = [];
  for (let i = 0; i < x.length; i += hop) rise.push(Math.max(0, level(i) - level(i - w)));
  const top = rise.reduce((a, b) => Math.max(a, b), 0), reach = 40; // one hit per 0.2 s each way
  return rise.flatMap((v, i) => (v > 0.12 * top && v === Math.max(...rise.slice(Math.max(0, i - reach), i + reach + 1)) ? [{ t: from + (i * hop) / sr, strength: v / top }] : []));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [cmd, file, from, to] = process.argv.slice(2);
  if (cmd !== "hits" || !file) { console.error("usage: sound.mjs hits <track> [from] [to]"); process.exit(2); }
  for (const h of hits(file, Number(from ?? 0), Number(to ?? 1e6))) console.log(`${h.t.toFixed(2)}  ${"#".repeat(Math.round(h.strength * 40))}`);
}
