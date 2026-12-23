//! Version history (todo T4-05): before a Save writes over a file, the app keeps the contents the file had, in the `versions/` folder of the
//! settings folder (never beside the drawing, never uploaded). The newest `KEEP` are kept per file. The Version history window lists them and
//! opens one as a new, unsaved drawing, so a restore never writes over anything: Save as chooses where it goes.
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// How many earlier contents are kept per file.
pub(crate) const KEEP: usize = 20;
/// A file larger than this is not kept (a version of it would fill the disk).
const MAX_BYTES: u64 = 64 * 1024 * 1024;

/// The folder of the versions, in the settings folder (None: nothing is kept between runs).
pub(crate) fn folder() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    super::settings::file("versions")
}

/// One kept version.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Version {
    pub path: PathBuf,
    pub saved: SystemTime,
    pub size: u64,
}

/// The folder of the versions of `original`: a name made from its path text (FNV-1a), so two files of one name stay apart.
fn dir_of(root: &Path, original: &Path) -> PathBuf {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in original.to_string_lossy().to_lowercase().bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    root.join(format!("{hash:016x}"))
}

/// Keep what `original` holds now as a version, when it differs from the newest one kept. Best effort: an error is returned and the caller goes on
/// with its save.
pub(crate) fn keep(root: &Path, original: &Path) -> std::io::Result<bool> {
    let meta = match fs::metadata(original) {
        Ok(meta) if meta.is_file() => meta,
        _ => return Ok(false),
    };
    if meta.len() > MAX_BYTES {
        return Ok(false);
    }
    let bytes = fs::read(original)?;
    let dir = dir_of(root, original);
    if let Some(newest) = list(root, original).first() {
        if newest.size == bytes.len() as u64 && fs::read(&newest.path).is_ok_and(|old| old == bytes) {
            return Ok(false);
        }
    }
    fs::create_dir_all(&dir)?;
    let stamp = crate::host::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let extension = original.extension().and_then(|e| e.to_str()).unwrap_or("vsdx");
    let half = dir.join(format!("{stamp}.part"));
    fs::write(&half, &bytes)?;
    fs::rename(&half, dir.join(format!("{stamp}.{extension}")))?;
    // the oldest go
    let all = list(root, original);
    for old in all.iter().skip(KEEP) {
        let _ = fs::remove_file(&old.path);
    }
    Ok(true)
}

/// The versions kept of `original`, newest first.
pub(crate) fn list(root: &Path, original: &Path) -> Vec<Version> {
    let Ok(entries) = fs::read_dir(dir_of(root, original)) else { return Vec::new() };
    let mut found: Vec<(u128, Version)> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let stamp: u128 = path.file_stem()?.to_str()?.parse().ok()?;
            if path.extension()? == "part" {
                return None;
            }
            let size = entry.metadata().ok()?.len();
            Some((stamp, Version { path, saved: SystemTime::UNIX_EPOCH + Duration::from_millis(stamp as u64), size }))
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.into_iter().map(|(_, version)| version).collect()
}

/// "5 min ago", "3 h ago", "2 days ago".
pub(crate) fn age(saved: SystemTime, now: SystemTime) -> String {
    let seconds = now.duration_since(saved).map_or(0, |d| d.as_secs());
    match seconds {
        0..=59 => crate::i18n::tr("versions.just_now"),
        60..=3599 => crate::i18n::trf("versions.min_ago", &[("seconds", &(seconds / 60).to_string())]),
        3600..=86399 => crate::i18n::trf("versions.h_ago", &[("seconds", &(seconds / 3600).to_string())]),
        _ => crate::i18n::trf("versions.days_ago", &[("seconds", &(seconds / 86400).to_string())]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lc-versions-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_save_keeps_the_earlier_contents_once_and_only_the_newest_are_kept() {
        let dir = scratch("keep");
        let (root, file) = (dir.join("v"), dir.join("a.vsdx"));
        assert!(!keep(&root, &file).unwrap(), "a file that does not exist yet has nothing to keep");
        fs::write(&file, b"one").unwrap();
        assert!(keep(&root, &file).unwrap());
        assert!(!keep(&root, &file).unwrap(), "the same contents are not kept twice");
        for n in 0..KEEP + 4 {
            fs::write(&file, format!("text {n}")).unwrap();
            std::thread::sleep(Duration::from_millis(3));
            keep(&root, &file).unwrap();
        }
        let versions = list(&root, &file);
        assert_eq!(versions.len(), KEEP, "the oldest are dropped");
        assert_eq!(fs::read(&versions[0].path).unwrap(), format!("text {}", KEEP + 3).into_bytes(), "newest first");
        assert!(list(&root, &dir.join("b.vsdx")).is_empty(), "another file has its own versions");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ages_are_told_in_the_largest_unit() {
        let now = SystemTime::now();
        assert_eq!(age(now, now), "just now");
        assert_eq!(age(now - Duration::from_secs(300), now), "5 min ago");
        assert_eq!(age(now - Duration::from_secs(7200), now), "2 h ago");
        assert_eq!(age(now - Duration::from_secs(3 * 86400), now), "3 days ago");
    }
}
