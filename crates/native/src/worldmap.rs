//! The world map sheet's image and its tap (the phone's minimap, `app/src/mobile/shell/MapTools.tsx` `WorldMap`):
//! the shown view drawn by `legatum_render::minimap`, the player's cities under attack ringed
//! (`legatum_client::alarms`), the map's own view framed; a tap centres the map there.

use std::sync::Arc;

use legatum_client::alarms::{AlarmKind, city_alarms};
use legatum_core::Hex;
use legatum_core::view::PlayerView;
use legatum_render::minimap::{Layout, MiniMarks, Minimap, Pixmap};
use serde::Serialize;

use crate::map::{NativeMap, with_map};

/// Maximum minimap side in device pixels (guards against unbounded allocation from large finite sizes).
pub const MAX_MINIMAP_DIM: u32 = 4096;
/// Maximum total pixels in a rendered minimap (16 MiB RGBA buffer at 4 bytes/pixel).
pub const MAX_MINIMAP_PIXELS: usize = 4 * 1024 * 1024;

/// The view the map shows, and its world map as last painted (the base is kept while the view and size hold).
#[derive(Default)]
pub struct WorldMap {
    view: Option<Arc<PlayerView>>,
    painted: Option<Minimap>,
}

impl WorldMap {
    pub fn set_view(&mut self, view: Arc<PlayerView>) {
        self.view = Some(view);
    }

    /// The view the map shows.
    pub fn view(&self) -> Option<&PlayerView> {
        self.view.as_deref()
    }

    /// The world map fitted into `max_w` x `max_h` points at `dpr` pixels a point, with the map's view `viewport`
    /// (world px) framed. None with no game shown.
    pub fn draw(
        &mut self,
        max_w: f32,
        max_h: f32,
        dpr: f32,
        viewport: Option<[f32; 4]>,
    ) -> Option<Pixmap> {
        if !max_w.is_finite()
            || !max_h.is_finite()
            || !dpr.is_finite()
            || max_w <= 0.0
            || max_h <= 0.0
            || dpr <= 0.0
        {
            return None;
        }
        let view = self.view.clone()?;
        if view.width <= 0 || view.height <= 0 {
            return None;
        }
        let layout = Layout::fit(view.width, view.height, max_w, max_h);
        if !layout.scale.is_finite()
            || layout.scale <= 0.0
            || !layout.w.is_finite()
            || !layout.h.is_finite()
            || layout.w <= 0.0
            || layout.h <= 0.0
        {
            return None;
        }
        let (pw_f, ph_f) = ((layout.w * dpr).round(), (layout.h * dpr).round());
        if !pw_f.is_finite()
            || !ph_f.is_finite()
            || pw_f < 1.0
            || ph_f < 1.0
            || pw_f > MAX_MINIMAP_DIM as f32
            || ph_f > MAX_MINIMAP_DIM as f32
        {
            return None;
        }
        let (pw, ph) = (pw_f as u32, ph_f as u32);
        let pixels = (pw as usize).checked_mul(ph as usize)?;
        if pixels == 0 || pixels > MAX_MINIMAP_PIXELS || pixels.checked_mul(4).is_none() {
            return None;
        }
        if !self
            .painted
            .as_ref()
            .is_some_and(|m| m.is_for(&view, max_w, max_h, dpr))
        {
            self.painted = Some(Minimap::new(view.clone(), max_w, max_h, dpr)?);
        }
        let marks = MiniMarks {
            alarms: city_alarms(&view)
                .into_iter()
                .map(|a| (a.city, a.kind == AlarmKind::Attack))
                .collect(),
            viewport,
        };
        self.painted.as_ref().map(|m| m.draw(&marks))
    }

    /// The world point under (`x`, `y`) points of the world map drawn at `max_w` x `max_h`.
    pub fn world_point(&self, max_w: f32, max_h: f32, x: f32, y: f32) -> Option<[f32; 2]> {
        if !max_w.is_finite()
            || !max_h.is_finite()
            || !x.is_finite()
            || !y.is_finite()
            || max_w <= 0.0
            || max_h <= 0.0
        {
            return None;
        }
        let view = self.view.as_ref()?;
        if view.width <= 0 || view.height <= 0 {
            return None;
        }
        let layout = Layout::fit(view.width, view.height, max_w, max_h);
        if !layout.scale.is_finite()
            || layout.scale <= 0.0
            || !layout.w.is_finite()
            || !layout.h.is_finite()
            || layout.w < 0.0
            || layout.h < 0.0
        {
            return None;
        }
        Some(layout.to_world(x, y))
    }
}

/// What the World map button and sheet say without the image: the cities ringed (the button's badge and its
/// VoiceOver actions), and your capital.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct WorldSnapshot {
    /// Your team's cities under attack or with an army closing, in the view's city order.
    pub alarms: Vec<WorldAlarm>,
    pub capital: Option<WorldPlace>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct WorldAlarm {
    pub name: String,
    pub pos: Hex,
    /// Under attack (else an army closing).
    pub attack: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct WorldPlace {
    pub name: String,
    pub pos: Hex,
}

pub fn world_snapshot(view: &PlayerView) -> WorldSnapshot {
    let name = |id| {
        view.cities
            .iter()
            .find(|c| c.id == id)
            .map(|c| c.name.clone())
            .unwrap_or_default()
    };
    WorldSnapshot {
        alarms: city_alarms(view)
            .into_iter()
            .map(|a| WorldAlarm {
                name: name(a.city),
                pos: a.at,
                attack: a.kind == AlarmKind::Attack,
            })
            .collect(),
        capital: view
            .cities
            .iter()
            .find(|c| c.owner == view.me && c.is_capital)
            .map(|c| WorldPlace {
                name: c.name.clone(),
                pos: c.pos,
            }),
    }
}

/// Render `world` into an owned RGBA pixel buffer and write its dimensions to `*width` / `*height`.
/// Returns null without touching either output pointer if `width` or `height` is null or rendering fails.
///
/// # Safety
/// Non-null `width` and `height` must be writable.
pub unsafe fn write_minimap_raw(
    world: &mut WorldMap,
    max_w: f32,
    max_h: f32,
    dpr: f64,
    viewport: Option<[f32; 4]>,
    width: *mut u32,
    height: *mut u32,
) -> *mut u8 {
    if width.is_null() || height.is_null() {
        return std::ptr::null_mut();
    }
    let Some(image) = world.draw(max_w, max_h, dpr as f32, viewport) else {
        return std::ptr::null_mut();
    };
    // SAFETY: both pointers were verified non-null above and the caller passes writable pointers.
    unsafe {
        *width = image.width();
        *height = image.height();
    }
    Box::into_raw(image.take().into_boxed_slice()).cast()
}

/// The world map of the shown game as RGBA pixels (premultiplied, opaque), `*width` by `*height`, fitted into
/// `max_w` x `max_h` points at `dpr` pixels a point. Free with `legatum_map_minimap_free`. Null with no game shown.
///
/// # Safety
/// `width` and `height` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_map_minimap(
    map: *mut NativeMap,
    max_w: f32,
    max_h: f32,
    dpr: f64,
    width: *mut u32,
    height: *mut u32,
) -> *mut u8 {
    with_map(map, |m| {
        let viewport = m.viewport();
        // SAFETY: forwarded from caller; null output pointers are checked inside `write_minimap_raw`.
        Some(unsafe { write_minimap_raw(&mut m.world, max_w, max_h, dpr, viewport, width, height) })
    })
    .unwrap_or(std::ptr::null_mut())
}

/// # Safety
/// `pixels` must come from `legatum_map_minimap` with that `width` and `height`, and be freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_map_minimap_free(pixels: *mut u8, width: u32, height: u32) {
    if pixels.is_null() {
        return;
    }
    let Some(len) = (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(4))
    else {
        return;
    };
    // SAFETY: a boxed slice of this length, made by `legatum_map_minimap`.
    drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(pixels, len)) });
}

/// Centre the map on the point under (`x`, `y`) points of the world map drawn at `max_w` x `max_h`: eased over a
/// moment if `animate`, else at once (a drag follows the finger). Like dragging the map itself, it ends the wait for
/// the fights still to play.
#[unsafe(no_mangle)]
pub extern "C" fn legatum_map_minimap_go(
    map: *mut NativeMap,
    max_w: f32,
    max_h: f32,
    x: f32,
    y: f32,
    animate: i32,
) {
    with_map(map, |m| {
        if let Some(to) = m.world.world_point(max_w, max_h, x, y) {
            m.take();
            m.center_on(to, animate != 0);
        }
    });
}
