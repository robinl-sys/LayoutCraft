//! Co-working through a shared folder (todo T3-12 step 5): notice that the open file was changed on disk by someone or something else (a cloud drive, a
//! sync tool, a colleague's copy, another program) and never write over such a change without asking. Nothing is merged: the person chooses between
//! reloading the file, keeping their own version, or saving theirs as a copy.
//!
//! A file counts as changed when its modification time or its size differs from what the app saw when it opened or last saved it. A change that keeps
//! both (the same size and the same time to the clock's resolution) is not noticed.
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// How often the open file is looked at, while the app is running.
pub(crate) const EVERY: Duration = Duration::from_secs(2);

/// What the app saw of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Stamp {
    modified: Option<SystemTime>,
    len: u64,
}

impl Stamp {
    /// None when the file cannot be read (it is gone, or the folder is not there at the moment).
    pub(crate) fn of(path: &Path) -> Option<Stamp> {
        let meta = std::fs::metadata(path).ok()?;
        Some(Stamp { modified: meta.modified().ok(), len: meta.len() })
    }
}

/// The open file, as it was last seen.
#[derive(Debug, Clone)]
pub(crate) struct Seen {
    pub path: PathBuf,
    pub stamp: Option<Stamp>,
}

/// What a look at the file found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Finding {
    /// As it was (or the file is not there to look at).
    Same,
    /// Different from what was seen: someone else wrote it.
    Changed,
    /// It was there and is not any more.
    Gone,
}

pub(crate) fn look(seen: &Seen) -> Finding {
    match (seen.stamp, Stamp::of(&seen.path)) {
        (Some(was), Some(now)) if was != now => Finding::Changed,
        (Some(_), None) => Finding::Gone,
        _ => Finding::Same,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lc-filewatch-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_file_written_by_someone_else_is_noticed_and_an_untouched_one_is_not() {
        let dir = scratch("changed");
        let path = dir.join("plan.vsdx");
        fs::write(&path, b"one").unwrap();
        let seen = Seen { path: path.clone(), stamp: Stamp::of(&path) };
        assert_eq!(look(&seen), Finding::Same);
        fs::write(&path, b"a longer second version").unwrap();
        assert_eq!(look(&seen), Finding::Changed, "a different size");
        let again = Seen { path: path.clone(), stamp: Stamp::of(&path) };
        assert_eq!(look(&again), Finding::Same, "after the app has seen it, it is quiet again");
        fs::remove_file(&path).unwrap();
        assert_eq!(look(&again), Finding::Gone);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_that_was_never_there_is_not_a_change() {
        let seen = Seen { path: std::env::temp_dir().join("lc-filewatch-nothing-here.vsdx"), stamp: None };
        assert_eq!(look(&seen), Finding::Same);
    }
}
