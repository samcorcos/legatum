//! The game's own faces for the app's text (mobile/ios/.../NativeFonts.swift). iOS promises no support for `.woff`, so the
//! files the map letters with (`app/public/terrain/fonts`) are unpacked here, by the map's own reader, instead of
//! adding a `.ttf` of each. (The web build's own copies, for the web screens, are `.woff2`.)

use legatum_render::terrain::overlay::sfnt_from_woff;

/// A WOFF 1.0 file's `len` bytes as the OpenType font it packs, `*out_len` bytes, or null when it is not one. Free it
/// with `legatum_online_free_bytes`. Any thread.
///
/// # Safety
/// `woff` must point at `len` readable bytes; `out_len` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_font_unpack(
    woff: *const u8,
    len: usize,
    out_len: *mut usize,
) -> *mut u8 {
    if woff.is_null() || out_len.is_null() {
        return std::ptr::null_mut();
    }
    // SAFETY: as the caller promised.
    let woff = unsafe { std::slice::from_raw_parts(woff, len) };
    match std::panic::catch_unwind(|| sfnt_from_woff(woff)) {
        Ok(Some(font)) => {
            let boxed = font.into_boxed_slice();
            // SAFETY: `out_len` is writable.
            unsafe { *out_len = boxed.len() };
            Box::into_raw(boxed) as *mut u8
        }
        _ => std::ptr::null_mut(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::online::legatum_online_free_bytes;
    use std::path::Path;

    fn unpack(woff: &[u8]) -> Option<Vec<u8>> {
        let mut len = 0;
        // SAFETY: a live slice and a live length; the answer is copied, then freed once.
        unsafe {
            let bytes = legatum_font_unpack(woff.as_ptr(), woff.len(), &mut len);
            if bytes.is_null() {
                return None;
            }
            let copy = std::slice::from_raw_parts(bytes, len).to_vec();
            legatum_online_free_bytes(bytes, len);
            Some(copy)
        }
    }

    /// Every face `NativeFonts.swift` names is in the app's web folder and unpacks to a whole font.
    #[test]
    fn the_apps_faces_unpack() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let swift = std::fs::read_to_string(
            root.join("mobile/ios/App/LegatumEngine/Sources/LegatumEngine/NativeFonts.swift"),
        )
        .unwrap();
        let faces: std::collections::BTreeSet<&str> = swift
            .split('"')
            .filter(|s| s.contains("-latin-") && !s.contains(' '))
            .collect();
        assert_eq!(faces.len(), 6, "{faces:?}");
        for face in faces {
            let file = root.join(format!("app/public/terrain/fonts/{face}.woff"));
            let font =
                unpack(&std::fs::read(&file).unwrap()).unwrap_or_else(|| panic!("{face} unpacks"));
            assert_eq!(font[..4], [0, 1, 0, 0], "{face} is TrueType");
            let u32_at = |o: usize| u32::from_be_bytes(font[o..o + 4].try_into().unwrap()) as usize;
            let tables = u16::from_be_bytes([font[4], font[5]]) as usize;
            let mut tags = Vec::new();
            for k in 0..tables {
                let entry = 12 + 16 * k;
                tags.push(&font[entry..entry + 4]);
                assert!(u32_at(entry + 8) + u32_at(entry + 12) <= font.len());
            }
            for tag in [b"cmap", b"glyf", b"head", b"hmtx", b"name", b"GSUB"] {
                assert!(tags.contains(&&tag[..]), "{face} has its {tag:?} table");
            }
        }
    }

    /// Each weight is a family of its own in these files, so SwiftUI cannot make a bold or italic of one: the text would
    /// quietly stay as it was. `Atlas.strong` and `Atlas.quote` are the bold and the italic.
    #[test]
    fn no_screen_asks_an_atlas_font_for_a_weight() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../mobile/ios/App/LegatumEngine/Sources/LegatumEngine");
        let mut wrong = Vec::new();
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            // NativeFonts.swift styles Apple's font, which stands in for a missing file.
            if !name.ends_with(".swift") || name == "NativeFonts.swift" {
                continue;
            }
            for (i, line) in std::fs::read_to_string(&path).unwrap().lines().enumerate() {
                let styled = [".bold()", ".italic()", ".fontWeight("]
                    .iter()
                    .any(|s| line.contains(s));
                let weighed = line.contains("Atlas.") && line.contains(").weight(");
                if styled || weighed {
                    wrong.push(format!("{name}:{} {}", i + 1, line.trim()));
                }
            }
        }
        assert!(
            wrong.is_empty(),
            "use Atlas.strong or Atlas.quote: {wrong:#?}"
        );
    }

    #[test]
    fn anything_else_is_refused() {
        assert!(unpack(b"not a font").is_none());
        assert!(unpack(b"wOFF").is_none());
        assert!(unpack(&[]).is_none());
    }
}
