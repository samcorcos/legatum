//! Where the art is read from: the disk, or in the browser (which has none) the files the page offers ([`offer`]).

#[cfg(not(target_arch = "wasm32"))]
mod source {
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
}

#[cfg(target_arch = "wasm32")]
mod source {
    use std::cell::RefCell;
    use std::collections::BTreeSet;
    use std::io::{Error, ErrorKind};
    use std::path::{Path, PathBuf};

    type Read = Box<dyn Fn(&str) -> Option<Vec<u8>>>;

    thread_local! {
        static OFFERED: RefCell<(Vec<PathBuf>, Option<Read>)> = RefCell::default();
    }

    /// The files whose folders get listed, and how to read any file by its path. A picture may arrive in another
    /// format than its name says (the website serves the PNG art as WebP), so its first bytes decide.
    pub fn offer(listed: Vec<PathBuf>, read: Read) {
        OFFERED.with(|o| *o.borrow_mut() = (listed, Some(read)));
    }

    pub fn read(path: &Path) -> std::io::Result<Vec<u8>> {
        OFFERED
            .with(|o| o.borrow().1.as_ref()?(path.to_str()?))
            .ok_or_else(|| Error::from(ErrorKind::NotFound))
    }

    pub fn image(path: &Path) -> image::ImageResult<image::DynamicImage> {
        image::load_from_memory(&read(path)?)
    }

    pub fn is_dir(path: &Path) -> bool {
        OFFERED.with(|o| {
            let files = &o.borrow().0;
            files.iter().any(|f| f != path && f.starts_with(path))
        })
    }

    pub fn list(dir: &Path) -> Vec<(String, PathBuf)> {
        let names: BTreeSet<String> = OFFERED.with(|o| {
            let files = &o.borrow().0;
            files
                .iter()
                .filter_map(|f| f.strip_prefix(dir).ok()?.iter().next()?.to_str())
                .map(str::to_owned)
                .collect()
        });
        names
            .into_iter()
            .map(|n| (n.clone(), dir.join(n)))
            .collect()
    }
}

pub use source::*;
