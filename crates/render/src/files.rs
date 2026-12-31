//! Read the native renderer’s art from disk.

use std::path::{Path, PathBuf};

pub fn read(path: &Path) -> std::io::Result<Vec<u8>> {
    std::fs::read(path)
}

pub fn image(path: &Path) -> image::ImageResult<image::DynamicImage> {
    image::open(path)
}

pub fn is_dir(path: &Path) -> bool {
    path.is_dir()
}

/// What a folder holds, by name (nothing when there is no such folder).
pub fn list(dir: &Path) -> Vec<(String, PathBuf)> {
    std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
                .collect()
        })
        .unwrap_or_default()
}
