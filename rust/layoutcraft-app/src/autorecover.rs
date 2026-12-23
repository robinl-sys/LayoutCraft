//! AutoRecover (todo T2-01): while a drawing has unsaved changes the app writes a copy of it to a recovery folder every few minutes, never over
//! the original. When the app starts it offers the copies that an earlier run left behind (it crashed, was killed, or the power went).
//!
//! Files, in `recovery/` of the settings folder (`settings.rs`), per running app an id made of its process number and the start time:
//! `ID.vsdx` the copy, `ID.txt` the path of the original (empty for a drawing that was never saved), `ID.lock` touched at every beat. A clean
//! save, opening another drawing, a new drawing and a normal exit delete the three. A copy whose lock was not touched for `STALE` seconds belongs
//! to an app that is gone and is offered; a younger lock is a second running app and its copy is left alone.
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// A lock not touched for this long belongs to an app that is no longer running. The beat is far shorter (`BEAT`).
pub(crate) const STALE: Duration = Duration::from_secs(120);
/// How often the lock is touched while the app runs.
pub(crate) const BEAT: Duration = Duration::from_secs(30);
/// The choices of the interval, in minutes, and the default.
pub(crate) const MINUTES: [u32; 5] = [1, 2, 5, 10, 30];
pub(crate) const DEFAULT_MINUTES: u32 = 5;

/// The switch and the interval, kept as `on 5` or `off 5` in `autorecover.txt`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Setting {
    pub on: bool,
    pub minutes: u32,
}

impl Default for Setting {
    fn default() -> Self {
        Self { on: true, minutes: DEFAULT_MINUTES }
    }
}

impl Setting {
    pub(crate) fn parse(text: &str) -> Self {
        let mut words = text.split_whitespace();
        let on = words.next() != Some("off");
        let minutes = words.next().and_then(|m| m.parse::<u32>().ok()).filter(|m| MINUTES.contains(m)).unwrap_or(DEFAULT_MINUTES);
        Self { on, minutes }
    }

    pub(crate) fn to_text(self) -> String {
        format!("{} {}", if self.on { "on" } else { "off" }, self.minutes)
    }

    /// A test run neither reads nor writes the user's own files.
    pub(crate) fn load() -> Self {
        if cfg!(test) {
            return Self::default();
        }
        super::settings::file("autorecover.txt").and_then(|file| fs::read_to_string(file).ok()).map(|text| Self::parse(&text)).unwrap_or_default()
    }

    pub(crate) fn save(self) {
        if cfg!(test) {
            return;
        }
        if let Some(file) = super::settings::file("autorecover.txt") {
            let _ = fs::write(file, self.to_text());
        }
    }

    pub(crate) fn interval(self) -> Duration {
        Duration::from_secs(u64::from(self.minutes) * 60)
    }
}

/// The recovery folder of the settings (None: nothing is kept between runs, so nothing is recovered either).
pub(crate) fn folder() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    super::settings::file("recovery")
}

/// A copy left by an app that is gone.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Found {
    pub id: String,
    pub copy: PathBuf,
    /// The drawing it was a copy of; None for one that was never saved.
    pub original: Option<PathBuf>,
    pub saved: SystemTime,
}

impl Found {
    /// What the offer calls it: the original's file name, or "Untitled drawing".
    pub(crate) fn name(&self) -> String {
        self.original.as_ref().and_then(|path| path.file_name()).map_or_else(|| crate::i18n::tr("autorecover.untitled_drawing"), |name| name.to_string_lossy().into_owned())
    }
}

/// The copies of this running app.
#[derive(Debug)]
pub(crate) struct Recovery {
    dir: PathBuf,
    id: String,
}

impl Recovery {
    pub(crate) fn new(dir: PathBuf) -> Self {
        let started = crate::host::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        Self { dir, id: format!("{}-{started}", std::process::id()) }
    }

    fn path(&self, extension: &str) -> PathBuf {
        self.dir.join(format!("{}.{extension}", self.id))
    }

    /// Write the copy of the drawing `bytes`, which was opened from `original`. The copy is written whole to a name that is not read and then
    /// renamed, so a kill in the middle leaves the earlier copy, not half of a new one.
    pub(crate) fn write(&self, bytes: &[u8], original: Option<&Path>) -> std::io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        let half = self.path("part");
        fs::write(&half, bytes)?;
        fs::write(self.path("txt"), original.map(|path| path.display().to_string()).unwrap_or_default())?;
        fs::rename(&half, self.path("vsdx"))?;
        self.beat()
    }

    /// Say that this app is still running.
    pub(crate) fn beat(&self) -> std::io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        fs::write(self.path("lock"), format!("{}", std::process::id()))
    }

    pub(crate) fn has_copy(&self) -> bool {
        self.path("vsdx").is_file()
    }

    /// Delete this app's copy (after a clean save, a new or another drawing, or a normal exit).
    pub(crate) fn discard(&self) {
        for extension in ["vsdx", "txt", "lock", "part"] {
            let _ = fs::remove_file(self.path(extension));
        }
    }

    pub(crate) fn id(&self) -> &str {
        &self.id
    }
}

/// Delete the three files of the copy `id` in `dir`.
pub(crate) fn discard_copy(dir: &Path, id: &str) {
    for extension in ["vsdx", "txt", "lock", "part"] {
        let _ = fs::remove_file(dir.join(format!("{id}.{extension}")));
    }
}

/// The copies in `dir` whose app is gone (its lock is older than `STALE` at `now`, or missing), except the one called `own`, oldest first.
pub(crate) fn find_left(dir: &Path, own: &str, now: SystemTime) -> Vec<Found> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let mut found: Vec<Found> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            let id = path.file_name()?.to_str()?.strip_suffix(".vsdx")?.to_string();
            if id == own {
                return None;
            }
            let beat = fs::metadata(dir.join(format!("{id}.lock"))).and_then(|meta| meta.modified()).ok();
            if beat.is_some_and(|beat| now.duration_since(beat).map_or(true, |age| age < STALE)) {
                return None;
            }
            let saved = fs::metadata(&path).and_then(|meta| meta.modified()).ok()?;
            let original = fs::read_to_string(dir.join(format!("{id}.txt"))).ok().map(|text| text.trim().to_string()).filter(|text| !text.is_empty()).map(PathBuf::from);
            Some(Found { id, copy: path, original, saved })
        })
        .collect();
    found.sort_by_key(|found| found.saved);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lc-recover-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_setting_is_read_back_and_bad_text_gives_the_defaults() {
        for setting in [Setting { on: false, minutes: 10 }, Setting { on: true, minutes: 1 }, Setting::default()] {
            assert_eq!(Setting::parse(&setting.to_text()), setting);
        }
        assert_eq!(Setting::parse("nonsense"), Setting::default());
        assert_eq!(Setting::parse("on 7"), Setting::default(), "an interval that is not offered");
        assert_eq!(Setting::parse("off").on, false);
    }

    /// The scene of a killed app: it wrote a copy, then nothing ran any more (no discard). The original is untouched, a later run finds the copy
    /// once the lock is stale, and the copy holds exactly what was written.
    #[test]
    fn a_copy_left_by_an_app_that_was_killed_is_found_and_the_original_is_untouched() {
        let dir = scratch("killed");
        let original = dir.join("plan.vsdx");
        fs::write(&original, b"the saved drawing").unwrap();
        let before = fs::read(&original).unwrap();
        let recovery = Recovery::new(dir.join("recovery"));
        recovery.write(b"the drawing with unsaved changes", Some(&original)).unwrap();
        drop(recovery); // killed: no discard

        let later = SystemTime::now() + STALE + Duration::from_secs(1);
        let found = find_left(&dir.join("recovery"), "another-run", later);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name(), "plan.vsdx");
        assert_eq!(found[0].original.as_deref(), Some(original.as_path()));
        assert_eq!(fs::read(&found[0].copy).unwrap(), b"the drawing with unsaved changes");
        assert_eq!(fs::read(&original).unwrap(), before, "the original is byte for byte what it was");
        discard_copy(&dir.join("recovery"), &found[0].id);
        assert!(find_left(&dir.join("recovery"), "x", later).is_empty(), "discarded");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_copy_of_a_running_app_is_not_offered_to_a_second_one() {
        let dir = scratch("two");
        let first = Recovery::new(dir.join("recovery"));
        first.write(b"x", None).unwrap();
        assert!(find_left(&dir.join("recovery"), "second", SystemTime::now()).is_empty(), "its lock is fresh: the first app is running");
        assert!(find_left(&dir.join("recovery"), first.id(), SystemTime::now() + STALE * 2).is_empty(), "an app never offers its own copy");
        first.beat().unwrap();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_clean_save_deletes_the_copy_and_a_half_written_one_is_never_a_copy() {
        let dir = scratch("clean");
        let recovery = Recovery::new(dir.join("recovery"));
        recovery.write(b"one", None).unwrap();
        recovery.write(b"two", None).unwrap();
        assert!(recovery.has_copy());
        assert_eq!(fs::read(dir.join("recovery").join(format!("{}.vsdx", recovery.id()))).unwrap(), b"two", "the newer copy replaced the older one");
        recovery.discard();
        assert!(!recovery.has_copy());
        assert_eq!(fs::read_dir(dir.join("recovery")).unwrap().count(), 0, "nothing is left behind");
        // a kill while the next copy is being written leaves a .part file, which is not offered
        fs::write(dir.join("recovery").join("9-9.part"), b"half").unwrap();
        assert!(find_left(&dir.join("recovery"), "x", SystemTime::now() + STALE * 2).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_copy_without_a_lock_is_offered_and_an_unsaved_drawing_is_called_untitled() {
        let dir = scratch("nolock");
        let recovery = Recovery::new(dir.join("recovery"));
        recovery.write(b"x", None).unwrap();
        fs::remove_file(dir.join("recovery").join(format!("{}.lock", recovery.id()))).unwrap();
        let found = find_left(&dir.join("recovery"), "other", SystemTime::now());
        assert_eq!((found.len(), found[0].name().as_str(), found[0].original.is_none()), (1, "Untitled drawing", true));
        let _ = fs::remove_dir_all(&dir);
    }
}
