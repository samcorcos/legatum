// Cuts the videos from the recorded masters. One storyboard per video, in boards/<name>.json:
//   node docs/media/src/video.mjs trailer                       build every size of one video, and its poster if it has one
//   node docs/media/src/video.mjs all                           build all of them
//   node docs/media/src/video.mjs trailer --only trailer-1080p  build one size
//   node docs/media/src/video.mjs trailer --draft               quick look: half the width, height and frames, in <out>/draft
//   node docs/media/src/video.mjs trailer --sheet               also write a contact sheet: the frames around every cut and caption
// --masters DIR (default ~/LegatumData/media-masters/masters), --out DIR (default ../videos beside the masters).
// Needs ffmpeg (FFMPEG=/path if it is not on PATH), the app's npm packages and Playwright's Chromium. Each shot is encoded
// once, straight from its master, and kept in <out>/.cache, so a change rebuilds only the shots it touches. The shots are then
// joined without encoding them again. Delete .cache when the videos are done.
//
// A storyboard:
//   outputs   name, w, h, crf, maxMB (above that size it is encoded again at a lower quality, to fit)
//   music     parts of CC0 tracks; sfx: CC0 effects (sound.mjs)
//   shots     at (second it starts; it lasts until the next one), clip (a master, or "film:<id>" for one of the game's painted
//             films), from (second of the clip), speed (whole number: anything else makes 60 fps motion step unevenly),
//             zoom ([start, end], 1 = whole frame) towards focus ([x, y], 0 to 1), x (centre of the vertical crop, 0 to 1),
//             fade (seconds of dissolve, starting at `at`)
//   captions  text, at, for
//   end       at, for: when the end card arrives and how long it stays. Its picture and words are in boards/end-card.json.
//   poster    clip, t, zoom, focus: the still that links to the video
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, readdirSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { spawn } from "node:child_process";
import { homedir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { FFMPEG, ffmpeg, hits, loudness, mix } from "./sound.mjs";
import { drawPlates } from "./plates.mjs";

const here = dirname(fileURLToPath(import.meta.url)), root = resolve(here, "../../.."), boards = join(here, "boards");
const args = process.argv.slice(2);
const option = (name, d) => { const i = args.indexOf(`--${name}`); return i < 0 ? d : args.splice(i, 2)[1]; };
const flag = (name) => { const i = args.indexOf(`--${name}`); if (i >= 0) args.splice(i, 1); return i >= 0; };
const masters = resolve(option("masters", join(homedir(), "LegatumData/media-masters/masters")));
const draft = flag("draft"), sheet = flag("sheet"), only = option("only");
const outDir = join(resolve(option("out", join(masters, "../videos"))), draft ? "draft" : "");
const name = args[0];
const names = readdirSync(boards).filter((f) => f !== "end-card.json").map((f) => f.replace(".json", ""));
if (!name || (name !== "all" && !names.includes(name))) { console.error(`usage: video.mjs all|${names.join("|")} [--only OUTPUT] [--draft] [--sheet] [--masters DIR] [--out DIR]`); process.exit(2); }

// A draft has half the frames too.
const FPS = draft ? 30 : 60, SCALE = draft ? "bilinear" : "lanczos", cache = join(outDir, ".cache");
mkdirSync(cache, { recursive: true });
const endCard = JSON.parse(readFileSync(join(boards, "end-card.json"), "utf8"));
const fr = (t) => Math.round(t * FPS);
const COLOUR = ["-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709", "-color_range", "tv"];
// A still picture as video: put in the video's colours once, then repeated. One frame more than asked for, because overlay
// drops a layer on that layer's last frame.
const still = (n, chain, format) => `${chain}scale=out_color_matrix=bt709:out_range=tv,setsar=1,format=${format},loop=-1:1,trim=end_frame=${n + 1},settb=1/${FPS},setpts=N,fps=${FPS}`;
const digest = (f) => createHash("sha256").update(readFileSync(f)).digest("hex");
const run = (a) => new Promise((ok, no) => {
  const p = spawn(FFMPEG, ["-hide_banner", "-nostdin", "-y", "-loglevel", "error", ...a], { stdio: ["ignore", "ignore", "pipe"] });
  let err = "";
  p.stderr.on("data", (d) => { err += d; });
  p.on("error", no).on("close", (c) => (c === 0 ? ok() : no(new Error(`ffmpeg failed:\n${err.slice(-2500)}`))));
});
// Runs `make(partial)` once per distinct key and keeps the file.
async function cached(key, ext, make) {
  const file = join(cache, `${createHash("sha256").update(JSON.stringify(key)).digest("hex").slice(0, 20)}.${ext}`);
  if (!existsSync(file)) { const part = file.replace(`.${ext}`, `.${process.pid}.part.${ext}`); await make(part); renameSync(part, file); }
  return file;
}
const seconds = (file) => { const [, h, m, s] = /Duration: (\d+):(\d+):([\d.]+)/.exec(ffmpeg(["-i", file, "-t", "0", "-f", "null", "-"]).stderr.toString()); return h * 3600 + m * 60 + Number(s); };

const clips = new Map();
function clip(id) {
  if (!clips.has(id)) clips.set(id, (async () => {
    let file = join(masters, `${id}.mp4`);
    if (id.startsWith("film:")) {
      const film = id.slice(5).split("/").reduce((o, k) => o?.[k], JSON.parse(readFileSync(join(root, "app/src/assets/cinematics/manifest.json"), "utf8")).films);
      if (!film) throw new Error(`no film "${id.slice(5)}" in the cinematics manifest`);
      file = await cached(film.url, "mp4", async (part) => {
        const data = Buffer.from(await (await fetch(film.url, { headers: { "user-agent": "Mozilla/5.0" } })).arrayBuffer());
        if (createHash("sha256").update(data).digest("hex") !== /([0-9a-f]{64})\.mp4$/.exec(film.url)[1]) throw new Error(`${film.url}: the download does not match its checksum`);
        writeFileSync(part, data);
      });
    }
    if (!existsSync(file)) throw new Error(`missing master: ${file}`);
    return { file, length: seconds(file), stamp: statSync(file).mtimeMs };
  })());
  return clips.get(id);
}

// The camera move: `zoom` goes evenly from its first to its last value over `total` frames. perspective moves by fractions
// of a pixel, so a slow push does not shiver the way zoompan and scale do.
function push({ zoom = [1, 1], focus = [0.5, 0.5] }, total, first = 0) {
  if (zoom[0] === 1 && zoom[1] === 1) return "null";
  const z = `(${zoom[0]}+${zoom[1] - zoom[0]}*(on+${first})/${total})`;
  const l = `W*${focus[0]}*(1-1/${z})`, t = `H*${focus[1]}*(1-1/${z})`, r = `(${l}+W/${z})`, b = `(${t}+H/${z})`;
  return `perspective=x0='${l}':y0='${t}':x1='${r}':y1='${t}':x2='${l}':y2='${b}':x3='${r}':y3='${b}':interpolation=${draft ? "linear" : "cubic"}:eval=frame`;
}

// `n` frames of a shot, starting `first` frames into it. `total` is the shot's whole length with the dissolve after it.
async function shotInput(shot, first, n, total, size) {
  const c = await clip(shot.clip), speed = shot.speed ?? 1, from = shot.from + (first / FPS) * speed;
  if (!Number.isInteger(speed)) throw new Error(`${shot.clip}: speed ${speed} is not a whole number`);
  const need = shot.from + (total / FPS) * speed;
  if (need > c.length + 0.02) throw new Error(`${shot.clip}: the shot at ${shot.at} s needs ${need.toFixed(2)} s of a ${c.length.toFixed(2)} s clip`);
  const tall = size.h > size.w;
  const crop = tall ? `crop=ih*9/16:ih:(iw-ow)*${shot.x ?? 0.5}:0,` : "";
  return {
    key: [c.file, c.stamp, from, n, first, total, shot.zoom, shot.focus, speed, shot.x, size.w, size.h],
    input: ["-ss", from.toFixed(4), "-t", ((n / FPS) * speed + 0.1).toFixed(4), "-i", c.file],
    chain: `setpts=(PTS-STARTPTS)/${speed},fps=${FPS},${crop}scale=${size.w}:${size.h}:force_original_aspect_ratio=increase:flags=${SCALE},crop=${size.w}:${size.h},${push(shot, total, first)},setsar=1,format=yuv420p,tpad=stop=-1:stop_mode=clone,trim=end_frame=${n},setpts=N/${FPS}/TB`,
  };
}

// The filter chain and inputs of one shot, with the end of the shot before it when this one dissolves in.
async function shotGraph(board, i, size) {
  const s = board.shots[i], next = board.shots[i + 1];
  const start = fr(s.at), n = fr(next?.at ?? board.end.at) - start, f = i ? fr(s.fade ?? 0) : 0;
  const a = await shotInput(s, 0, n, n + fr(next?.fade ?? 0), size); // the next shot dissolves over the frames after this one's end
  if (!f) return { start, n, inputs: [a.input], graph: [`[0:v]${a.chain}[pic]`], key: [a.key] };
  const p = board.shots[i - 1], before = start - fr(p.at), b = await shotInput(p, before, f, before + f, size);
  return { start, n, key: [a.key, b.key, f], inputs: [a.input, b.input], graph: [`[0:v]${a.chain}[a];[1:v]${b.chain}[b];[b][a]xfade=fade:duration=${f / FPS}:offset=0[pic]`] };
}

function endGraph(board, size, plates) {
  const { art: name, focus } = endCard[size.h > size.w ? "tall" : "wide"];
  const art = [join(root, name), join(masters, "..", name)].find(existsSync);
  if (!art) throw new Error(`end card painting not found in the repository or beside the masters: ${name}`);
  const n = fr(board.end.for), len = board.end.for;
  // The words arrive one after another on the ring-out of the last drum, and the picture goes dark with the music.
  const words = [["end-scrim", 0, 0], ["end-logo", 0.1, 0.5], ["end-tagline", 0.9, 0.6], ["end-foot", 1.7, 0.6]].map(([f, at, d]) => ({ file: join(plates, `${f}.png`), at: Math.min(at, len / 3), d }));
  const graph = [`[0:v]${still(n, `scale=${size.w}:${size.h}:force_original_aspect_ratio=increase:flags=lanczos,crop=${size.w}:${size.h}:(iw-ow)*${focus[0]}:(ih-oh)*${focus[1]},`, "yuv420p")},${push({ zoom: endCard.zoom, focus }, n)}[b0]`];
  words.forEach((w, i) => graph.push(`[${i + 1}:v]${still(n, "", "yuva420p")}${w.d ? `,fade=t=in:st=${w.at}:d=${w.d}:alpha=1` : ""}[w${i}];[b${i}][w${i}]overlay[b${i + 1}]`));
  graph.push(`[b${words.length}]fade=t=out:st=${len - 0.6}:d=0.6[pic]`);
  return { start: fr(board.end.at), n, inputs: [["-i", art], ...words.map((w) => ["-i", w.file])], graph, key: [digest(art), words.map((w) => digest(w.file))] };
}

// Lays the captions over a shot. A caption may run across a cut: each shot draws its own part of it.
function addCaptions(piece, board, plates) {
  let last = "pic";
  (board.captions ?? []).forEach((c, i) => {
    const from = fr(c.at), len = fr(c.for), skip = Math.max(0, piece.start - from), n = Math.min(from + len, piece.start + piece.n) - Math.max(from, piece.start);
    if (n <= 0) return;
    const file = join(plates, `caption-${i}.png`), k = piece.inputs.length;
    piece.inputs.push(["-i", file]);
    // The words drift very slightly forward, so they never look pasted on.
    piece.graph.push(`[${k}:v]${still(n, "", "yuva420p")},${push({ zoom: [1, 1.02], focus: [0.5, 0.8] }, len, skip)},setpts=PTS+${skip / FPS}/TB,fade=t=in:st=0:d=0.3:alpha=1,fade=t=out:st=${c.for - 0.35}:d=0.35:alpha=1,setpts=PTS+${(from - piece.start) / FPS}/TB[c${i}];[${last}][c${i}]overlay=eof_action=pass[v${i}]`);
    piece.key.push(digest(file));
    last = `v${i}`;
  });
  return last;
}

async function encodePiece(piece, last, o) {
  const graph = `${piece.graph.join(";")};[${last}]scale=${o.w}:${o.h}:flags=lanczos,format=yuv420p,setparams=range=tv:color_primaries=bt709:color_trc=bt709:colorspace=bt709[out]`;
  const code = ["-c:v", "libx264", "-profile:v", "high", "-preset", draft ? "ultrafast" : "medium", "-crf", String(draft ? 20 : o.crf), "-g", String(FPS * 2), "-threads", "4", ...COLOUR];
  return cached([piece.key, graph, code, piece.n], "mp4", (out) =>
    run(["-filter_complex_threads", "2", ...piece.inputs.flatMap((x) => ["-threads", "2", ...x]), "-filter_complex", graph, "-map", "[out]", "-frames:v", String(piece.n), ...code, "-video_track_timescale", "15360", out]));
}

async function build(boardName) {
  const board = JSON.parse(readFileSync(join(boards, `${boardName}.json`), "utf8"));
  const total = board.end.at + board.end.for;
  const outputs = board.outputs.filter((o) => !only || o.name === only).map((o) => (draft ? { ...o, w: o.w / 2, h: o.h / 2 } : o));
  if (!outputs.length) return;
  const sound = join(cache, `${boardName}.wav`), level = mix(board, total, sound);
  console.log(`\n${boardName}: ${total} s, sound ${level.lufs} LUFS, peak ${level.peak} dBFS`);
  const beats = hits(sound);
  for (const cut of [...board.shots.slice(1), { ...board.end, clip: "end card" }]) {
    const near = beats.filter((h) => Math.abs(h.t - cut.at) < 0.1).sort((a, b) => b.strength - a.strength)[0];
    console.log(`  ${cut.at.toFixed(2).padStart(6)}  ${cut.clip.padEnd(18)} ${near ? `drum ${Math.round((near.t - cut.at) * 1000)} ms away, strength ${near.strength.toFixed(2)}` : "no drum"}`);
  }
  for (const o of outputs) {
    // Drawn at the masters' size or the video's, whichever is larger, and scaled down last. A draft is drawn small.
    const tall = o.h > o.w, size = !draft && !tall && o.w < 2560 ? { w: 2560, h: 1440 } : { w: o.w, h: o.h };
    const plates = join(cache, `${boardName}-${size.w}-plates`);
    mkdirSync(plates, { recursive: true });
    await drawPlates({ captions: board.captions ?? [], end: { ...endCard, ...endCard[tall ? "tall" : "wide"] }, size, dir: plates });
    const pieces = [...await Promise.all(board.shots.map((_, i) => shotGraph(board, i, size))), endGraph(board, size, plates)];
    const last = pieces.map((p) => addCaptions(p, board, plates));
    const file = join(outDir, `${o.name}.mp4`), list = join(cache, `${o.name}.txt`);
    for (let crf = o.crf; ; ) {
      const files = [], queue = pieces.map((_, i) => i);
      await Promise.all([1, 2, 3, 4].map(async () => { for (let i; (i = queue.shift()) !== undefined; ) files[i] = await encodePiece(pieces[i], last[i], { ...o, crf }); }));
      writeFileSync(list, files.map((f) => `file '${f}'\n`).join(""));
      await run(["-f", "concat", "-safe", "0", "-i", list, "-i", sound, "-map", "0:v", "-map", "1:a", "-c:v", "copy", "-c:a", "aac", "-b:a", "256k", "-ar", "48000", "-t", String(total), "-movflags", "+faststart", file]);
      const over = statSync(file).size / ((o.maxMB ?? 1e9) * 1e6);
      if (over <= 1 || draft) break;
      crf += Math.max(1, Math.ceil(6 * Math.log2(over))); // six steps of crf halve the size
      console.log(`  ${o.name} is ${(over * o.maxMB).toFixed(0)} MB, over its ${o.maxMB} MB: encoding again at crf ${crf}`);
    }
    // Every frame must be there: pictures read at the wrong rate or a short clip would show up here.
    const frames = Number(ffmpeg(["-i", file, "-map", "0:v", "-c", "copy", "-f", "null", "-"]).stderr.toString().match(/frame=\s*\d+/g).at(-1).slice(6));
    if (frames !== fr(total)) throw new Error(`${o.name} has ${frames} frames, not ${fr(total)}`);
    const v = seconds(file), l = loudness(file);
    console.log(`  wrote ${file}: ${o.w}x${o.h}, ${v} s, ${(statSync(file).size / 1e6).toFixed(1)} MB, ${((statSync(file).size * 8) / v / 1e6).toFixed(1)} Mbit/s, ${l.lufs} LUFS`);
    if (sheet) contactSheet(board, file, join(outDir, `${o.name}-sheet.jpg`), tall);
  }
  if (board.poster && !only) await poster(board.poster, join(outDir, `${boardName}-poster.jpg`));
}

async function poster(p, out) {
  const c = await clip(p.clip);
  await run(["-ss", String(p.t), "-i", c.file, "-i", join(here, "play-mark.png"), "-filter_complex", `[0:v]scale=2560:1440:flags=lanczos,${push({ zoom: [p.zoom ?? 1, p.zoom ?? 1], focus: p.focus }, 1)},scale=1920:1080:flags=lanczos,format=yuv420p[a];[1:v]${still(1, "", "yuva420p")}[b];[a][b]overlay,scale=out_range=pc,format=yuvj420p`, "-frames:v", "1", "-q:v", "2", out]);
  console.log(`  wrote ${out}`);
}

// Every cut (last frame before, first after, and half a second later) and the middle of every caption, in rows of four.
function contactSheet(board, file, out, tall) {
  const cuts = [...board.shots.slice(1), board.end].flatMap((s) => [fr(s.at) - 1, fr(s.at), fr(s.at) + 30]);
  const frames = [...new Set([0, ...cuts, ...(board.captions ?? []).map((c) => fr(c.at + c.for / 2)), fr(board.end.at + board.end.for) - 60])].sort((a, b) => a - b);
  ffmpeg(["-loglevel", "error", "-i", file, "-vf", `select='${frames.map((f) => `eq(n,${f})`).join("+")}',scale=${tall ? 270 : 640}:-2,tile=${tall ? 9 : 4}x${Math.ceil(frames.length / (tall ? 9 : 4))}`, "-fps_mode", "passthrough", "-frames:v", "1", "-q:v", "3", out]);
  console.log(`  wrote ${out}: frames ${frames.map((f) => (f / FPS).toFixed(2)).join(" ")}`);
}

for (const b of name === "all" ? names : [name]) await build(b);
