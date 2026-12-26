//! The web's icons for the native pages (`NativeIcons.swift`): iOS 15 can't draw an SVG, so the map's own rasteriser
//! does it, from the files the app already carries for the map.

use std::ffi::{CStr, c_char};
use std::path::Path;

/// Draw the icon `name` (the web's name: "yield-food", "mark-heal", "faction-rome") from the art beside `terrain_dir`
/// (the web build's `terrain/` folder) into `rgba`, `px` x `px` premultiplied RGBA pixels: white, its shape in the
/// alpha, for the page to tint. 1 if drawn; 0, with `rgba` untouched, when there is no such icon or `px` is not 1 to
/// 1024. It touches no game, so any thread may call it.
///
/// # Safety
/// `terrain_dir` and `name` must be NUL-terminated strings, and `rgba` must have room for `px * px * 4` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_icon(
    terrain_dir: *const c_char,
    name: *const c_char,
    px: u32,
    rgba: *mut u8,
) -> i32 {
    if terrain_dir.is_null() || name.is_null() || rgba.is_null() || !(1..=1024).contains(&px) {
        return 0;
    }
    // SAFETY: the caller passes NUL-terminated strings.
    let (terrain, name) = unsafe { (CStr::from_ptr(terrain_dir), CStr::from_ptr(name)) };
    let (Ok(terrain), Ok(name)) = (terrain.to_str(), name.to_str()) else {
        return 0;
    };
    let Ok(Some(pixels)) = std::panic::catch_unwind(|| {
        legatum_render::pieces::art::icon_rgba(Path::new(terrain), name, px)
    }) else {
        return 0;
    };
    let Some(expected) = (px as usize)
        .checked_mul(px as usize)
        .and_then(|n| n.checked_mul(4))
    else {
        return 0;
    };
    if pixels.len() != expected {
        return 0;
    }
    // SAFETY: `pixels` is `px * px * 4` bytes, and the caller gave that much room.
    unsafe { std::ptr::copy_nonoverlapping(pixels.as_ptr(), rgba, pixels.len()) };
    1
}
