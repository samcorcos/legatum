//! Which painted land chunks to show, and painting them off the drawing thread: the cache side of the web map's
//! `TerrainCache` (`app/src/map/terrain.ts`). The [`TerrainPainter`] paints 512 px chunks on rayon's threads; the
//! drawing thread asks for the chunks the camera needs each frame and shows what is ready. Until a chunk is
//! ready, the stand-in layer (the whole map at overview scale, painted up front) shows beneath it, as on the web.
//!
//! A new view never makes the drawing thread wait: it is taken into a copy of the painter on its own thread and
//! swapped in when ready, while paints in flight finish from the painter they started with. Chunks it changed stay
//! on screen, marked stale, until their repaint arrives.

use crate::camera::Camera;
use crate::terrain::{
    LEVELS, STANDIN, TerrainArt, TerrainPainter, WorldRect, chunk_world, level_for,
};
use legatum_core::view::PlayerView;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, mpsc};
use tiny_skia::Pixmap;

/// A chunk: its level (an index into [`LEVELS`], or [`STANDIN`]) and its place on that level's grid.
pub type Key = (usize, i32, i32);

/// A painted chunk ready to draw: the world rectangle it covers and its premultiplied pixels.
#[derive(Clone)]
pub struct Painted {
    pub rect: [f32; 4],
    pub pixels: Arc<Pixmap>,
}

/// Chunks kept beyond what is on screen (each is 1 MB), most recently shown first.
const KEEP: usize = 48;

type Done = (u64, Key, Pixmap);

/// A new view taken in off the drawing thread: the painter that holds it, the world rects it changed, and the
/// stand-in chunks repainted for it.
struct Swap {
    painter: Arc<TerrainPainter>,
    rects: Vec<WorldRect>,
    standin: Vec<(Key, Pixmap)>,
}

pub struct Chunks {
    /// The painter of the newest view taken in. Workers paint from the `Arc` they were handed, so a new view never
    /// waits for a paint in flight, and a paint never sees a half-updated painter.
    painter: Arc<TerrainPainter>,
    /// Bumped by every view taken in that changed the land.
    generation: u64,
    standin: Vec<(Key, Painted)>,
    /// Painted chunks with the frame they were last shown.
    ready: HashMap<Key, (Painted, u64)>,
    /// Asked for and not back yet.
    pending: HashSet<Key>,
    /// Painted from an older view: shown until their repaint arrives.
    stale: HashSet<Key>,
    tx: mpsc::Sender<Done>,
    rx: mpsc::Receiver<Done>,
    /// A view being taken in on its own thread, and the newest view that arrived meanwhile (taken in next).
    updating: Option<mpsc::Receiver<Swap>>,
    queued: Option<Arc<PlayerView>>,
    frame: u64,
    /// Chunks asked to be painted so far (tests and measurements).
    paints: u64,
    /// Paint on rayon's threads (the app) or on the caller's thread before returning (tests, the PNG tool).
    background: bool,
}

impl Chunks {
    /// A painter for `view` (`dpr` device px per CSS px, which sets line widths as on the web), with the
    /// stand-in layer painted.
    pub fn new(view: &PlayerView, art: Arc<TerrainArt>, dpr: f64, background: bool) -> Chunks {
        let painter = TerrainPainter::new(view, art, dpr);
        let b = painter.bounds();
        let standin = grid(STANDIN, b)
            .map(|(cx, cy)| {
                let key = (STANDIN, cx, cy);
                (key, painted(key, painter.paint_chunk(STANDIN, cx, cy)))
            })
            .collect();
        let (tx, rx) = mpsc::channel();
        Chunks {
            painter: Arc::new(painter),
            generation: 0,
            standin,
            ready: HashMap::new(),
            pending: HashSet::new(),
            stale: HashSet::new(),
            tx,
            rx,
            updating: None,
            queued: None,
            frame: 0,
            paints: 0,
            background,
        }
    }

    /// Take a new view of the same game. Returns at once: the view is taken in on its own thread (on the caller's
    /// when not painting in the background), and until then, and until each changed chunk is repainted, the chunks
    /// already painted stay on screen. Views that arrive while one is being taken in are coalesced to the newest.
    pub fn update(&mut self, view: &PlayerView) {
        self.update_shared(Arc::new(view.clone()));
    }

    /// [`Chunks::update`] with a view the caller already shares.
    pub fn update_shared(&mut self, view: Arc<PlayerView>) {
        if !self.background {
            let swap = take_in(&self.painter, &view);
            self.swap(swap);
            return;
        }
        if self.updating.is_some() {
            self.queued = Some(view);
            return;
        }
        let (tx, rx) = mpsc::channel();
        let painter = self.painter.clone();
        crate::work::spawn_alone("legatum map update", move || {
            let _ = tx.send(take_in(&painter, &view));
        });
        self.updating = Some(rx);
    }

    /// Whether a view is still being taken in.
    pub fn updating(&self) -> bool {
        self.updating.is_some() || self.queued.is_some()
    }

    /// Take in a finished update, if any, and start the queued one.
    fn take_update(&mut self) {
        let Some(rx) = &self.updating else { return };
        let swap = match rx.try_recv() {
            Ok(swap) => swap,
            Err(mpsc::TryRecvError::Empty) => return,
            // The update thread panicked: keep the old view rather than lose the map.
            Err(mpsc::TryRecvError::Disconnected) => {
                self.updating = None;
                return;
            }
        };
        self.updating = None;
        self.swap(swap);
        if let Some(view) = self.queued.take() {
            self.update_shared(view);
        }
    }

    fn swap(&mut self, swap: Swap) {
        self.painter = swap.painter;
        for (key, pixmap) in swap.standin {
            if let Some(slot) = self.standin.iter_mut().find(|(k, _)| *k == key) {
                slot.1 = painted(key, pixmap);
            }
        }
        if swap.rects.is_empty() {
            return;
        }
        self.generation += 1;
        for level in 0..LEVELS.len() {
            for (cx, cy) in TerrainPainter::stale_chunks(&swap.rects, level) {
                let key = (level, cx, cy);
                if self.ready.contains_key(&key) || self.pending.contains(&key) {
                    self.stale.insert(key);
                }
            }
        }
    }

    /// The chunks to draw for `camera` on a `w` x `h` target, bottom first: the stand-in, then every ready chunk of
    /// the camera's level. Asks for the ones missing or stale.
    pub fn visible(&mut self, camera: &Camera, w: f32, h: f32) -> Vec<Painted> {
        self.frame += 1;
        self.take_update();
        self.collect();
        let mut out: Vec<Painted> = self.standin.iter().map(|(_, p)| p.clone()).collect();
        if !camera.zoom.is_finite()
            || camera.zoom <= 0.0
            || !w.is_finite()
            || w <= 0.0
            || !h.is_finite()
            || h <= 0.0
            || !camera.center[0].is_finite()
            || !camera.center[1].is_finite()
        {
            self.evict();
            return out;
        }
        let level = level_for(camera.zoom as f64);
        let a = camera.screen_to_world(0.0, 0.0, w, h);
        let b = camera.screen_to_world(w, h, w, h);
        let view = [
            a[0].min(b[0]) as f64,
            a[1].min(b[1]) as f64,
            a[0].max(b[0]) as f64,
            a[1].max(b[1]) as f64,
        ];
        let bounds = self.painter.bounds();
        let clip = [
            view[0].max(bounds[0]),
            view[1].max(bounds[1]),
            view[2].min(bounds[2]),
            view[3].min(bounds[3]),
        ];
        let mut wanted = Vec::new();
        if clip[0] < clip[2] && clip[1] < clip[3] {
            for (cx, cy) in grid(level, clip) {
                let key = (level, cx, cy);
                match self.ready.get_mut(&key) {
                    Some((painted, seen)) => {
                        *seen = self.frame;
                        out.push(painted.clone());
                        if self.stale.contains(&key) && !self.pending.contains(&key) {
                            wanted.push(key);
                        }
                    }
                    None if !self.pending.contains(&key) => wanted.push(key),
                    None => {}
                }
            }
        }
        // Nearest the middle of the screen first.
        let mid = [(view[0] + view[2]) / 2.0, (view[1] + view[3]) / 2.0];
        let dist = |k: &Key| {
            let r = rect_of(*k);
            let c = [(r[0] + r[2]) as f64 / 2.0, (r[1] + r[3]) as f64 / 2.0];
            ((c[0] - mid[0]).powi(2) + (c[1] - mid[1]).powi(2)) as i64
        };
        wanted.sort_by_key(dist);
        for key in wanted {
            self.request(key);
        }
        if !self.background {
            // Painted already: show them this frame.
            self.collect();
            out.truncate(self.standin.len());
            for (cx, cy) in grid(level, clip).filter(|_| clip[0] < clip[2] && clip[1] < clip[3]) {
                if let Some((painted, _)) = self.ready.get(&(level, cx, cy)) {
                    out.push(painted.clone());
                }
            }
        }
        self.evict();
        out
    }

    /// Whether every chunk asked for has come back and no view is still being taken in (for tests and the PNG
    /// tool).
    pub fn settled(&self) -> bool {
        self.pending.is_empty() && !self.updating()
    }

    /// How many chunks have been asked to be painted since the cache was made (the stand-in not counted).
    pub fn paints(&self) -> u64 {
        self.paints
    }

    fn request(&mut self, key: Key) {
        self.paints += 1;
        self.pending.insert(key);
        let (painter, generation) = (self.painter.clone(), self.generation);
        let tx = self.tx.clone();
        let job = move || {
            let pixmap = painter.paint_chunk(key.0, key.1, key.2);
            let _ = tx.send((generation, key, pixmap));
        };
        if self.background {
            crate::work::spawn(job);
        } else {
            job();
        }
    }

    /// Take in the chunks painted since the last frame.
    fn collect(&mut self) {
        while let Ok((generation, key, pixmap)) = self.rx.try_recv() {
            self.pending.remove(&key);
            // Painted from an older view: show it if nothing better is there, and keep it stale.
            if generation == self.generation {
                self.stale.remove(&key);
            } else if self.ready.contains_key(&key) {
                continue;
            }
            self.ready.insert(key, (painted(key, pixmap), self.frame));
        }
    }

    fn evict(&mut self) {
        if self.ready.len() <= KEEP {
            return;
        }
        let mut by_age: Vec<_> = self
            .ready
            .iter()
            .map(|(k, (_, seen))| (*seen, *k))
            .collect();
        by_age.sort();
        let drop = self.ready.len() - KEEP;
        for (seen, key) in by_age.into_iter().take(drop) {
            if seen == self.frame {
                break;
            }
            self.ready.remove(&key);
            self.stale.remove(&key);
        }
    }
}

/// Take `view` into a copy of `painter` (off the drawing thread: rebuilding the land fields and relief takes a while
/// on a big map), and repaint the stand-in chunks it changed.
fn take_in(painter: &Arc<TerrainPainter>, view: &PlayerView) -> Swap {
    let mut next = TerrainPainter::clone(painter);
    let rects = next.update(view);
    let standin = if rects.is_empty() {
        Vec::new()
    } else {
        let b = next.bounds();
        let on_map: HashSet<(i32, i32)> = grid(STANDIN, b).collect();
        TerrainPainter::stale_chunks(&rects, STANDIN)
            .into_iter()
            .filter(|c| on_map.contains(c))
            .map(|(cx, cy)| ((STANDIN, cx, cy), next.paint_chunk(STANDIN, cx, cy)))
            .collect()
    };
    Swap {
        painter: Arc::new(next),
        rects,
        standin,
    }
}

fn painted(key: Key, pixmap: Pixmap) -> Painted {
    Painted {
        rect: rect_of(key),
        pixels: Arc::new(pixmap),
    }
}

/// The world rectangle chunk `key` covers.
fn rect_of((level, cx, cy): Key) -> [f32; 4] {
    let cw = chunk_world(level);
    [
        (cx as f64 * cw) as f32,
        (cy as f64 * cw) as f32,
        ((cx + 1) as f64 * cw) as f32,
        ((cy + 1) as f64 * cw) as f32,
    ]
}

/// The chunks of `level` that touch world rectangle `r`.
fn grid(level: usize, r: WorldRect) -> impl Iterator<Item = (i32, i32)> {
    let cw = chunk_world(level);
    let (x0, x1) = ((r[0] / cw).floor() as i32, (r[2] / cw).ceil() as i32);
    let (y0, y1) = ((r[1] / cw).floor() as i32, (r[3] / cw).ceil() as i32);
    (y0..y1.max(y0 + 1)).flat_map(move |y| (x0..x1.max(x0 + 1)).map(move |x| (x, y)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_covers_the_rectangle() {
        let cw = chunk_world(4);
        let cells: Vec<_> = grid(4, [0.0, 0.0, cw * 1.5, cw * 0.5]).collect();
        assert_eq!(cells, vec![(0, 0), (1, 0)]);
        let r = rect_of((4, 1, 0));
        assert_eq!(r[0], cw as f32);
        assert_eq!(crate::terrain::CHUNK as f64 / LEVELS[4], cw);
    }
}
