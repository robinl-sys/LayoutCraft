//! The engine's errors and notes in the language in use (docs/78-translatable-engine-messages.md). The engine writes English; the
//! tables `locales/engine.<code>.json` map each of its message texts, as written in the source (`{}` and `{name}` mark the values), to a
//! translation with the same marks. A finished English message is matched back to its text here, so the engine, the command line and the
//! MCP server stay as they are. What matches nothing is shown in English. The test below fails when a source message is reworded.
use std::collections::{BTreeMap, HashMap};
use std::sync::{Mutex, OnceLock};

const TABLES: &[(&str, &str)] = &[("de", include_str!("../locales/engine.de.json")), ("es", include_str!("../locales/engine.es.json"))];

/// A message with values in it: the fixed pieces (one more than there are values), the values' marks and the translation.
struct Pattern {
    pieces: Vec<String>,
    marks: Vec<String>,
    into: String,
}

struct Table {
    fixed: HashMap<String, String>,
    patterns: Vec<Pattern>,
}

/// Fewer fixed characters than this would match almost any text ("{}: {}"), so such a message is left in English.
const LEAST_FIXED: usize = 6;

/// The fixed pieces of a message text and the marks between them.
fn split(text: &str) -> (Vec<String>, Vec<String>) {
    let (mut pieces, mut marks) = (vec![String::new()], Vec::new());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let last = pieces.len() - 1;
        match c {
            '{' | '}' if chars.peek() == Some(&c) => {
                chars.next();
                pieces[last].push(c);
            }
            '{' => {
                let inner: String = chars.by_ref().take_while(|&c| c != '}').collect();
                marks.push(format!("{{{inner}}}"));
                pieces.push(String::new());
            }
            _ => pieces[last].push(c),
        }
    }
    (pieces, marks)
}

fn read(json: &str) -> Table {
    let entries: BTreeMap<String, String> = serde_json::from_str(json).unwrap_or_default();
    let mut table = Table { fixed: HashMap::new(), patterns: Vec::new() };
    for (english, into) in entries {
        let (pieces, marks) = split(&english);
        if marks.is_empty() {
            table.fixed.insert(pieces.concat(), split(&into).0.concat());
        } else if pieces.iter().map(String::len).sum::<usize>() >= LEAST_FIXED {
            table.patterns.push(Pattern { pieces, marks, into });
        }
    }
    // the most particular message first
    table.patterns.sort_by_key(|pattern| std::cmp::Reverse(pattern.pieces.iter().map(String::len).sum::<usize>()));
    table
}

fn table(code: &str) -> Option<&'static Table> {
    static READ: OnceLock<HashMap<&'static str, Table>> = OnceLock::new();
    READ.get_or_init(|| TABLES.iter().map(|(code, json)| (*code, read(json))).collect()).get(code)
}

/// The values of `text` if it is a message of these pieces.
fn values<'a>(pieces: &[String], text: &'a str) -> Option<Vec<&'a str>> {
    fn rest<'a>(pieces: &[String], text: &'a str, found: &mut Vec<&'a str>) -> bool {
        let Some((piece, more)) = pieces.split_first() else { return false };
        if more.is_empty() {
            let Some(value) = text.strip_suffix(piece.as_str()) else { return false };
            found.push(value);
            return true;
        }
        if piece.is_empty() {
            // two marks side by side: the first takes nothing
            found.push("");
            return rest(more, text, found) || found.pop().is_none();
        }
        for (at, _) in text.match_indices(piece.as_str()) {
            found.push(&text[..at]);
            if rest(more, &text[at + piece.len()..], found) {
                return true;
            }
            found.pop();
        }
        false
    }
    let mut found = Vec::new();
    let text = text.strip_prefix(pieces.first()?.as_str())?;
    rest(&pieces[1..], text, &mut found).then_some(found)
}

/// One whole message, or `None`.
fn one(table: &Table, text: &str, depth: u8) -> Option<String> {
    if let Some(into) = table.fixed.get(text) {
        return Some(into.clone());
    }
    for pattern in &table.patterns {
        let Some(found) = values(&pattern.pieces, text) else { continue };
        // a value can be a message itself ("Could not open: {error}")
        let found: Vec<String> = found.iter().map(|value| if depth < 3 { several(table, value, depth + 1) } else { (*value).to_string() }).collect();
        let mut used = vec![false; pattern.marks.len()];
        let (pieces, marks) = split(&pattern.into);
        let mut out = String::new();
        for (at, piece) in pieces.iter().enumerate() {
            out.push_str(piece);
            if let Some(mark) = marks.get(at) {
                let value = (0..used.len()).find(|&n| !used[n] && pattern.marks[n] == *mark)?;
                used[value] = true;
                out.push_str(&found[value]);
            }
        }
        return Some(out);
    }
    None
}

/// A message, or several joined with spaces; the parts that match nothing stay as they are.
fn several(table: &Table, text: &str, depth: u8) -> String {
    if let Some(out) = one(table, text, depth) {
        return out;
    }
    // the longest message the text starts with, then the rest
    for (at, _) in text.match_indices(' ').collect::<Vec<_>>().into_iter().rev() {
        let head = &text[..at];
        let (head, joint) = head.strip_suffix(';').map_or((head, " "), |head| (head, "; "));
        if let Some(out) = one(table, head, depth) {
            return format!("{out}{joint}{}", several(table, &text[at + 1..], depth));
        }
    }
    // or a sentence that stays English followed by ones that do not
    match text.split_once(". ") {
        Some((first, more)) => format!("{first}. {}", several(table, more, depth)),
        None => text.to_string(),
    }
}

/// `text`, which the engine wrote, in language `code` (unchanged for English and for what no table knows).
pub(crate) fn translate(code: &str, text: &str) -> String {
    let Some(table) = table(code) else { return text.to_string() };
    // the status line asks in every frame
    static SEEN: OnceLock<Mutex<HashMap<(String, String), String>>> = OnceLock::new();
    let key = (code.to_string(), text.to_string());
    let seen = SEEN.get_or_init(Mutex::default);
    if let Some(out) = seen.lock().ok().and_then(|seen| seen.get(&key).cloned()) {
        return out;
    }
    let out = several(table, text, 0);
    if let Ok(mut seen) = seen.lock() {
        if seen.len() > 2000 {
            seen.clear();
        }
        seen.insert(key, out.clone());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_with_values_is_matched_back_and_its_marks_are_filled() {
        let table = read(r#"{"shape {id} is not a group":"Form {id} ist keine Gruppe","Could not draw {}: {}":"{} nicht gezeichnet: {}","ports are not read":"Anschlüsse werden nicht gelesen"}"#);
        assert_eq!(several(&table, "shape 7 is not a group", 0), "Form 7 ist keine Gruppe");
        assert_eq!(several(&table, "Could not draw A: shape 7 is not a group", 0), "A nicht gezeichnet: Form 7 ist keine Gruppe");
        assert_eq!(several(&table, "ports are not read; Something new. shape 7 is not a group", 0), "Anschlüsse werden nicht gelesen; Something new. Form 7 ist keine Gruppe");
        assert_eq!(translate("en", "shape 7 is not a group"), "shape 7 is not a group");
    }

    #[test]
    fn the_built_in_tables_translate_a_message_the_engine_writes() {
        for code in ["de", "es"] {
            let out = translate(code, "shape 7 is not a group");
            assert!(out.contains('7') && !out.contains("is not a group"), "{code}: {out}");
        }
    }

    /// Every key is a message the sources still write, and its translation has the same marks. A reworded message fails here.
    #[test]
    fn the_tables_hold_messages_of_the_sources_with_the_same_marks() {
        fn gather(folder: &std::path::Path, all: &mut String) {
            for entry in std::fs::read_dir(folder).expect("a source folder").flatten() {
                let path = entry.path();
                if path.is_dir() {
                    gather(&path, all);
                } else if path.extension().is_some_and(|x| x == "rs") {
                    all.push_str(&std::fs::read_to_string(path).expect("a source file"));
                }
            }
        }
        let mut sources = String::new();
        for name in ["layoutcraft-model", "layoutcraft-vsdx", "layoutcraft-render", "layoutcraft-engine", "layoutcraft-bpmn", "layoutcraft-formula"] {
            gather(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(name).join("src"), &mut sources);
        }
        // join the lines of a literal that goes on with a backslash
        let mut joined = String::new();
        let mut going_on = false;
        for line in sources.lines() {
            let line = if going_on { line.trim_start() } else { line };
            going_on = line.ends_with('\\') && !line.ends_with("\\\\");
            joined.push_str(if going_on { &line[..line.len() - 1] } else { line });
            if !going_on {
                joined.push('\n');
            }
        }
        for (code, json) in TABLES {
            let entries: BTreeMap<String, String> = serde_json::from_str(json).unwrap_or_else(|error| panic!("{code}: {error}"));
            for (english, into) in &entries {
                let written = format!("\"{}\"", english.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"));
                assert!(joined.contains(&written), "{code}: no source writes {written}");
                let sorted = |text: &str| {
                    let mut marks = split(text).1;
                    marks.sort();
                    marks
                };
                assert_eq!(sorted(english), sorted(into), "{code}: {english}");
            }
        }
    }
}
