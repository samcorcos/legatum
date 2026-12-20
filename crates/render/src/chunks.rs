//! Which painted land chunks to show, and painting them off the drawing thread: the cache side of the web map's
//! `TerrainCache` (`app/src/map/terrain.ts`). The [`TerrainPainter`] paints 512 px chunks on rayon's threads; the
//! drawing thread asks for the chunks the camera needs each frame and shows what is ready. Until a chunk is
//! ready, the stand-in layer (the whole map at overview scale, painted up front) shows beneath it, as on the web.

use crate::camera::Camera;
use crate::terrain::{
    LEVELS, STANDIN, TerrainArt, TerrainPainter, WorldRect, chunk_world, level_for,
};
use legatum_core::view::PlayerView;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, RwLock, mpsc};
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

pub struct Chunks {
    /// The painter and the generation of the view it holds (bumped by every update that changed the land).
    painter: Arc<RwLock<(u64, TerrainPainter)>>,
    generation: u64,
    standin: Vec<Painted>,
    /// Painted chunks with the frame they were last shown.
    ready: HashMap<Key, (Painted, u64)>,
    /// Asked for and not back yet.
    pending: HashSet<Key>,
    /// Painted from an older view: shown until their repaint arrives.
    stale: HashSet<Key>,
    tx: mpsc::Sender<Done>,
    rx: mpsc::Receiver<Done>,
    frame: u64,
    /// Paint on rayon's threads (the app) or on the caller's thread before returning (tests, the PNG tool).
    background: bool,
}

impl Chunks {
    /// A painter for `view` (`dpr` device px per CSS px, which sets line widths as on the web), with the
    /// stand-in layer painted.
    pub fn new(view: &PlayerView, art: Arc<TerrainArt>, dpr: f64, background: bool) -> Chunks {
        let painter = TerrainPainter::new(view, art, dpr);
        let (tx, rx) = mpsc::channel();
        let mut chunks = Chunks {
            painter: Arc::new(RwLock::new((0, painter))),
            generation: 0,
            standin: Vec::new(),
            ready: HashMap::new(),
            pending: HashSet::new(),
            stale: HashSet::new(),
            tx,
            rx,
            frame: 0,
            background,
        };
        chunks.paint_standin();
        chunks
    }

    fn paint_standin(&mut self) {
        let guard = self.painter.read().expect("painter");
        let b = guard.1.bounds();
        self.standin = grid(STANDIN, b)
            .map(|(cx, cy)| Painted {
                rect: rect_of((STANDIN, cx, cy)),
                pixels: Arc::new(guard.1.paint_chunk(STANDIN, cx, cy)),
            })
            .collect();
    }

    /// Take a new view of the same game. Chunks it changed stay on screen until repainted.
    pub fn update(&mut self, view: &PlayerView) {
        let rects = {
            let mut guard = self.painter.write().expect("painter");
            let rects = guard.1.update(view);
            if !rects.is_empty() {
                guard.0 += 1;
                self.generation = guard.0;
            }
            rects
        };
        if rects.is_empty() {
            return;
        }
        for level in 0..LEVELS.len() {
            for (cx, cy) in TerrainPainter::stale_chunks(&rects, level) {
                let key = (level, cx, cy);
                if self.ready.contains_key(&key) || self.pending.contains(&key) {
                    self.stale.insert(key);
                }
            }
        }
        self.paint_standin();
    }

    /// The chunks to draw for `camera` on a `w` x `h` target, bottom first: the stand-in, then every ready chunk of
    /// the camera's level. Asks for the ones missing or stale.
    pub fn visible(&mut self, camera: &Camera, w: f32, h: f32) -> Vec<Painted> {
        self.frame += 1;
        self.collect();
        let level = level_for(camera.zoom as f64);
        let a = camera.screen_to_world(0.0, 0.0, w, h);
        let b = camera.screen_to_world(w, h, w, h);
        let view = [
            a[0].min(b[0]) as f64,
            a[1].min(b[1]) as f64,
            a[0].max(b[0]) as f64,
            a[1].max(b[1]) as f64,
        ];
        let bounds = self.painter.read().expect("painter").1.bounds();
        let clip = [
            view[0].max(bounds[0]),
            view[1].max(bounds[1]),
            view[2].min(bounds[2]),
            view[3].min(bounds[3]),
        ];
        let mut out = self.standin.clone();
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

    /// Whether every chunk asked for has come back (for tests and the PNG tool).
    pub fn settled(&self) -> bool {
        self.pending.is_empty()
    }

    fn request(&mut self, key: Key) {
        self.pending.insert(key);
        let painter = self.painter.clone();
        let tx = self.tx.clone();
        let job = move || {
            let guard = painter.read().expect("painter");
            let pixmap = guard.1.paint_chunk(key.0, key.1, key.2);
            let _ = tx.send((guard.0, key, pixmap));
        };
        if self.background {
            rayon::spawn(job);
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
            let painted = Painted {
                rect: rect_of(key),
                pixels: Arc::new(pixmap),
            };
            self.ready.insert(key, (painted, self.frame));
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
