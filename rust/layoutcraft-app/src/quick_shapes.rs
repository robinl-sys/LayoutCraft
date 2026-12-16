//! Quick Shapes and the metric / US stencil variants (todo T2-06, `docs/54`).
//!
//! * Quick Shapes: how often each master was put on a page, kept per user in `quick-shapes.txt` (one `count<TAB>stencil<TAB>master` line each).
//!   A master is named by its stencil's name and its own name, not by the numbers of one session, so the list survives a restart. The pane shows
//!   the few most used masters of the stencils that are open.
//! * Variants: Visio's stencil files come in pairs, `NAME_U` (US units) and `NAME_M` (metric), in one folder. The user chooses once which kind
//!   to prefer (`units-variant.txt`); opening one of a pair then opens the preferred one when it exists.
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::settings;

/// How many masters the Quick Shapes area shows.
pub(crate) const SHOWN: usize = 6;
/// The most masters remembered; the least used are dropped beyond it.
const KEPT: usize = 300;

/// (stencil name, master name) -> times placed.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Counts(HashMap<(String, String), u32>);

impl Counts {
    pub(crate) fn parse(text: &str) -> Self {
        let mut counts = HashMap::new();
        for line in text.lines() {
            let mut part = line.splitn(3, '\t');
            if let (Some(count), Some(stencil), Some(master)) = (part.next().and_then(|n| n.trim().parse::<u32>().ok()), part.next(), part.next()) {
                if !stencil.is_empty() && !master.is_empty() && count > 0 {
                    *counts.entry((stencil.to_string(), master.to_string())).or_insert(0) += count;
                }
            }
        }
        Self(counts)
    }

    pub(crate) fn to_text(&self) -> String {
        let mut rows: Vec<(&(String, String), &u32)> = self.0.iter().collect();
        rows.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
        rows.truncate(KEPT);
        // a tab or line break in a name would break the line: they are blanks in the file
        let clean = |text: &str| text.replace(['\t', '\n', '\r'], " ");
        rows.iter().map(|((stencil, master), count)| format!("{count}\t{}\t{}\n", clean(stencil), clean(master))).collect()
    }

    pub(crate) fn bump(&mut self, stencil: &str, master: &str) {
        let at = self.0.entry((stencil.to_string(), master.to_string())).or_insert(0);
        *at = at.saturating_add(1);
    }

    pub(crate) fn count(&self, stencil: &str, master: &str) -> u32 {
        self.0.get(&(stencil.to_string(), master.to_string())).copied().unwrap_or(0)
    }

    /// The most used of `candidates` (stencil name, master name), most used first, at most `limit`; the ones never placed are left out and a tie
    /// keeps the candidates' own order.
    pub(crate) fn top<'a>(&self, candidates: impl IntoIterator<Item = (&'a str, &'a str)>, limit: usize) -> Vec<(&'a str, &'a str)> {
        let mut found: Vec<(u32, usize, (&str, &str))> = candidates.into_iter().enumerate().map(|(at, pair)| (self.count(pair.0, pair.1), at, pair)).filter(|(count, ..)| *count > 0).collect();
        found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        found.into_iter().take(limit).map(|(.., pair)| pair).collect()
    }

    /// Read from the settings folder. A test run neither reads nor writes the user's own files.
    pub(crate) fn load() -> Self {
        if cfg!(test) {
            return Self::default();
        }
        settings::file("quick-shapes.txt").and_then(|file| std::fs::read_to_string(file).ok()).map(|text| Self::parse(&text)).unwrap_or_default()
    }

    pub(crate) fn save(&self) {
        if cfg!(test) {
            return;
        }
        if let Some(file) = settings::file("quick-shapes.txt") {
            let _ = std::fs::write(file, self.to_text());
        }
    }
}

/// Which stencil of a metric / US pair to open.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Variant {
    /// Open the file that was chosen.
    #[default]
    AsChosen,
    Us,
    Metric,
}

impl Variant {
    pub(crate) const ALL: [Variant; 3] = [Variant::AsChosen, Variant::Us, Variant::Metric];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Variant::AsChosen => "The file I choose",
            Variant::Us => "US units when there is a pair",
            Variant::Metric => "Metric when there is a pair",
        }
    }

    fn word(self) -> &'static str {
        match self {
            Variant::AsChosen => "as-chosen",
            Variant::Us => "us",
            Variant::Metric => "metric",
        }
    }

    pub(crate) fn from_word(text: &str) -> Self {
        Self::ALL.into_iter().find(|variant| variant.word() == text.trim()).unwrap_or_default()
    }

    pub(crate) fn load() -> Self {
        if cfg!(test) {
            return Self::default();
        }
        settings::file("units-variant.txt").and_then(|file| std::fs::read_to_string(file).ok()).map(|text| Self::from_word(&text)).unwrap_or_default()
    }

    pub(crate) fn save(self) {
        if cfg!(test) {
            return;
        }
        if let Some(file) = settings::file("units-variant.txt") {
            let _ = std::fs::write(file, self.word());
        }
    }
}

/// `path` with its `_U` or `_M` ending (before the extension, in any case) swapped for the other one, and which one `path` has.
fn sibling(path: &Path) -> Option<(Variant, PathBuf)> {
    let stem = path.file_stem()?.to_str()?;
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let (head, last) = stem.split_at(stem.len().checked_sub(2).filter(|at| stem.is_char_boundary(*at))?);
    let (have, other) = match last {
        "_U" | "_u" => (Variant::Us, "M"),
        "_M" | "_m" => (Variant::Metric, "U"),
        _ => return None,
    };
    let other = if last.starts_with('_') && last.ends_with(|c: char| c.is_lowercase()) { other.to_lowercase() } else { other.to_string() };
    let name = if extension.is_empty() { format!("{head}_{other}") } else { format!("{head}_{other}.{extension}") };
    Some((have, path.with_file_name(name)))
}

/// The file to open for `path` under `prefer`: its pair's other half when `path` is the half that is not preferred and the other file exists
/// (`exists` says so; a test passes its own), else `path` itself. The second answer is true when the file was swapped.
pub(crate) fn preferred(path: &Path, prefer: Variant, exists: impl Fn(&Path) -> bool) -> (PathBuf, bool) {
    if prefer == Variant::AsChosen {
        return (path.to_path_buf(), false);
    }
    match sibling(path) {
        Some((have, other)) if have != prefer && exists(&other) => (other, true),
        _ => (path.to_path_buf(), false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_survive_a_round_trip_and_ignore_bad_lines() {
        let mut counts = Counts::default();
        for _ in 0..3 {
            counts.bump("Basic Shapes", "Rectangle");
        }
        counts.bump("Basic Shapes", "Ellipse\twith tab");
        let text = format!("{}not a line\n0\tA\tB\n\n", counts.to_text());
        let again = Counts::parse(&text);
        assert_eq!(again.count("Basic Shapes", "Rectangle"), 3);
        assert_eq!(again.count("Basic Shapes", "Ellipse with tab"), 1, "a tab in a name is a blank in the file");
        assert_eq!(again.count("A", "B"), 0, "a zero count is not kept");
    }

    #[test]
    fn the_most_used_masters_come_first_and_never_used_ones_are_left_out() {
        let mut counts = Counts::default();
        for (stencil, master, times) in [("S", "A", 1), ("S", "B", 5), ("T", "C", 5), ("S", "D", 2)] {
            for _ in 0..times {
                counts.bump(stencil, master);
            }
        }
        let open = [("S", "A"), ("S", "B"), ("S", "Never"), ("T", "C"), ("S", "D")];
        assert_eq!(counts.top(open, 3), [("S", "B"), ("T", "C"), ("S", "D")], "ties keep the stencil order");
        assert_eq!(counts.top(open, 10).len(), 4, "the master nobody placed is not a quick shape");
        assert!(counts.top([("Other", "B")], 3).is_empty(), "a master of a stencil that is not open is not offered");
    }

    #[test]
    fn the_file_is_kept_small() {
        let mut counts = Counts::default();
        for n in 0..KEPT + 50 {
            counts.bump("S", &format!("m{n}"));
        }
        counts.bump("S", "m0");
        let again = Counts::parse(&counts.to_text());
        assert_eq!(again.0.len(), KEPT);
        assert_eq!(again.count("S", "m0"), 2, "the most used is kept");
    }

    #[test]
    fn a_pair_opens_the_preferred_half_when_it_exists() {
        let us = Path::new("C:/Stencils/BASIC_U.vssx");
        let metric = Path::new("C:/Stencils/BASIC_M.vssx");
        let both = |_: &Path| true;
        let none = |_: &Path| false;
        assert_eq!(preferred(us, Variant::Metric, both), (metric.to_path_buf(), true), "asked for metric, chose the US file");
        assert_eq!(preferred(metric, Variant::Us, both), (us.to_path_buf(), true));
        assert_eq!(preferred(us, Variant::Us, both), (us.to_path_buf(), false), "already the preferred half");
        assert_eq!(preferred(us, Variant::AsChosen, both), (us.to_path_buf(), false), "no preference: the file that was chosen");
        assert_eq!(preferred(us, Variant::Metric, none), (us.to_path_buf(), false), "no metric file beside it: keep the one chosen");
        let lone = Path::new("C:/Stencils/Custom.vssx");
        assert_eq!(preferred(lone, Variant::Metric, both), (lone.to_path_buf(), false), "not one of a pair");
        assert_eq!(preferred(Path::new("C:/S/basic_u.vss"), Variant::Metric, both).0, Path::new("C:/S/basic_m.vss"), "lower case keeps its case");
    }

    #[test]
    fn the_choice_is_read_back_and_unknown_words_mean_no_choice() {
        for variant in Variant::ALL {
            assert_eq!(Variant::from_word(variant.word()), variant);
        }
        assert_eq!(Variant::from_word("nonsense"), Variant::AsChosen);
    }
}
