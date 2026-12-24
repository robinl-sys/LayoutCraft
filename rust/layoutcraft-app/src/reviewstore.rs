//! A review that is still open when the app is closed: the Before drawing is kept in `reviews/` of the settings folder, under a
//! number made from the drawing's path, until the changes are kept or rejected. `NUMBER.vsdx` is the Before drawing and
//! `NUMBER.txt` the path it belongs to.
use std::fs;
use std::path::{Path, PathBuf};

/// The two files for the drawing at `drawing`.
fn files(root: &Path, drawing: &Path) -> (PathBuf, PathBuf) {
    // FNV-1a: the same number in every build of the app
    let number = drawing.to_string_lossy().bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3));
    (root.join(format!("{number:016x}.vsdx")), root.join(format!("{number:016x}.txt")))
}

pub(crate) fn keep(root: &Path, drawing: &Path, before: &[u8]) -> std::io::Result<()> {
    let (package, note) = files(root, drawing);
    fs::create_dir_all(root)?;
    fs::write(package, before)?;
    fs::write(note, drawing.to_string_lossy().as_bytes())
}

/// The Before drawing kept for `drawing`, if there is one.
pub(crate) fn kept(root: &Path, drawing: &Path) -> Option<Vec<u8>> {
    let (package, note) = files(root, drawing);
    (fs::read_to_string(note).ok()? == drawing.to_string_lossy()).then(|| fs::read(package).ok()).flatten()
}

pub(crate) fn forget(root: &Path, drawing: &Path) {
    if kept(root, drawing).is_some() {
        let (package, note) = files(root, drawing);
        let _ = fs::remove_file(note);
        let _ = fs::remove_file(package);
    }
}
