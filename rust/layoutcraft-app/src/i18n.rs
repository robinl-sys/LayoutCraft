//! Messages in more than one language (todo T3-05). Every text a person reads goes into a table, one JSON file per language in `locales/`
//! (`key: text`, `{name}` marks a value put in by the program). English is the source: a key that another language lacks is shown in English, and
//! a key nobody has is shown as the key itself, so a missing translation never leaves a blank or a crash. `check` is what the test (and CI) run over
//! the tables: every language has every key of English and no more, and each text keeps the same `{placeholders}`.
//!
//! Adding a language: copy `locales/en.json` to `locales/<code>.json`, translate the values (keep the `{placeholders}`), add one line to `TABLES`, and
//! note the reviewer (or that it is a machine translation) in `docs/52`, and add it to `OFFERED`.
//! Not from the table: unit symbols, product and format names. Messages of the engine are translated by `enginetext.rs`.
use std::collections::BTreeMap;
use std::sync::{OnceLock, RwLock};

/// The languages built in: code and file text. English first.
const TABLES: &[(&str, &str)] =
    &[("en", include_str!("../locales/en.json")), ("de", include_str!("../locales/de.json")), ("es", include_str!("../locales/es.json"))];

/// The languages Options offers. German and Spanish are machine translations that no native speaker has read through (docs/52);
/// their names in the list say so.
const OFFERED: &[&str] = &["en", "de", "es"];

static CURRENT: RwLock<String> = RwLock::new(String::new());

/// The codes of the languages that are built in.
pub(crate) fn languages() -> Vec<&'static str> {
    TABLES.iter().map(|(code, _)| *code).collect()
}

/// The languages Options offers.
pub(crate) fn offered() -> &'static [&'static str] {
    OFFERED
}

/// The name of a language in its own words, for the language choice.
pub(crate) fn language_name(code: &str) -> &'static str {
    match code {
        "en" => "English",
        "de" => "Deutsch (maschinell übersetzt)",
        "es" => "Español (traducción automática)",
        _ => "Unknown",
    }
}

/// The table of a built-in language, read once: texts are asked for many times in every frame.
fn table(code: &str) -> Option<&'static BTreeMap<String, String>> {
    static READ: OnceLock<BTreeMap<&'static str, BTreeMap<String, String>>> = OnceLock::new();
    READ.get_or_init(|| TABLES.iter().filter_map(|(code, text)| Some((*code, serde_json::from_str(text).ok()?))).collect()).get(code)
}

/// Use language `code` from now on (an unknown code leaves English).
pub(crate) fn set_language(code: &str) {
    let code = if languages().contains(&code) { code } else { "en" };
    if let Ok(mut current) = CURRENT.write() {
        *current = code.to_string();
    }
}

/// Read the language the person chose (`language.txt` in the settings folder: one language code; hand-written for a language Options does not
/// offer yet). Not read in tests. No file, or a code that is not built in: English.
pub(crate) fn init() {
    #[cfg(not(test))]
    if let Some(code) = crate::settings::read_text("language.txt") {
        set_language(code.trim());
    }
}

/// The language in use.
pub(crate) fn language() -> String {
    CURRENT.read().ok().map(|c| c.clone()).filter(|c| !c.is_empty()).unwrap_or_else(|| "en".to_string())
}

/// The text for `key` in the language in use, else in English, else the key.
pub(crate) fn tr(key: &str) -> String {
    text_in(&language(), key)
}

/// `tr` with each `{name}` replaced by its value. A value that is an error or a note of the engine is put in the language too.
pub(crate) fn trf(key: &str, values: &[(&str, &str)]) -> String {
    let code = language();
    if code == "en" {
        return fill(&tr(key), values);
    }
    let values: Vec<(&str, String)> = values.iter().map(|(name, value)| (*name, crate::enginetext::translate(&code, value))).collect();
    fill(&tr(key), &values.iter().map(|(name, value)| (*name, value.as_str())).collect::<Vec<_>>())
}

/// A text the engine wrote (an error, a note), in the language in use.
pub(crate) fn engine(text: &str) -> String {
    crate::enginetext::translate(&language(), text)
}

/// `text` with its `{name}` marks filled in one pass, so that a value that itself holds braces stays as it is.
fn fill(text: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let found = values.iter().find(|(name, _)| rest[1..].strip_prefix(name).is_some_and(|after| after.starts_with('}')));
        match found {
            Some((name, value)) => {
                out.push_str(value);
                rest = &rest[name.len() + 2..];
            }
            None => {
                out.push('{');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// The shown text of a name the program also uses as an identifier (a ribbon tab, group or command): `prefix.id` in the
/// language in use, else `english`.
pub(crate) fn named(prefix: &str, id: &str, english: &str) -> String {
    let key = format!("{prefix}.{id}");
    let text = tr(&key);
    if text == key { english.to_string() } else { text }
}

/// Whether English has `key` with exactly this text (for the tests that keep the table complete).
#[cfg(test)]
pub(crate) fn assert_english_has(wanted: impl IntoIterator<Item = (String, String)>) {
    let missing: BTreeMap<String, String> = wanted.into_iter().filter(|(key, text)| !english_is(key, text)).collect();
    let lines: Vec<String> = missing.iter().map(|(k, v)| format!("  {}: {},", serde_json::json!(k), serde_json::json!(v))).collect();
    assert!(missing.is_empty(), "add to locales/en.json:\n{}", lines.join("\n"));
}

#[cfg(test)]
pub(crate) fn english_is(key: &str, text: &str) -> bool {
    table("en").is_some_and(|t| t.get(key).is_some_and(|have| have == text))
}

fn text_in(code: &str, key: &str) -> String {
    table(code)
        .and_then(|t| t.get(key).cloned())
        .or_else(|| table("en").and_then(|t| t.get(key).cloned()))
        .unwrap_or_else(|| key.to_string())
}

#[cfg(test)]
fn placeholders(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}') else { break };
        out.push(rest[open + 1..open + close].to_string());
        rest = &rest[open + close + 1..];
    }
    out.sort();
    out
}

#[cfg(test)]
/// What is wrong with a set of language tables `(code, json text)`; the first is the source. Empty when all is well.
pub(crate) fn check(tables: &[(&str, &str)]) -> Vec<String> {
    let mut problems = Vec::new();
    let parsed: Vec<(&str, Result<BTreeMap<String, String>, _>)> = tables.iter().map(|(code, text)| (*code, serde_json::from_str::<BTreeMap<String, String>>(text))).collect();
    let Some((source_code, Ok(source))) = parsed.first().map(|(c, t)| (*c, t.as_ref().map(Clone::clone))) else {
        return vec!["the first table is not a JSON object of texts".to_string()];
    };
    for (code, table) in &parsed[1..] {
        let Ok(table) = table else {
            problems.push(format!("{code}: not a JSON object of texts"));
            continue;
        };
        for (key, text) in &source {
            match table.get(key) {
                None => problems.push(format!("{code}: missing {key}")),
                Some(translated) if placeholders(translated) != placeholders(text) => problems.push(format!("{code}: {key} has other {{placeholders}} than {source_code}")),
                Some(_) => {}
            }
        }
        for key in table.keys().filter(|key| !source.contains_key(*key)) {
            problems.push(format!("{code}: {key} is not a key of {source_code}"));
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_tables_are_complete_and_keep_their_placeholders() {
        assert_eq!(check(TABLES), Vec::<String>::new());
    }

    #[test]
    fn a_missing_key_a_stray_key_and_a_lost_placeholder_are_found() {
        let en = r#"{"a":"Hello {name}","b":"Two {x} {y}","c":"plain"}"#;
        let de = r#"{"a":"Hallo","b":"Zwei {y} {x}","d":"extra"}"#;
        let problems = check(&[("en", en), ("de", de)]);
        assert!(problems.iter().any(|p| p == "de: missing c"), "{problems:?}");
        assert!(problems.iter().any(|p| p.contains("a has other")), "a lost placeholder: {problems:?}");
        assert!(problems.iter().any(|p| p.contains("d is not a key")), "{problems:?}");
        assert!(!problems.iter().any(|p| p.contains("b has other")), "the order of placeholders does not matter: {problems:?}");
        assert!(!check(&[("en", "[1]")]).is_empty(), "a table that is not an object");
    }

    #[test]
    fn an_untranslated_key_falls_back_to_english_and_an_unknown_one_to_itself() {
        assert_eq!(trf("disk.gone", &[("name", "plan.vsdx")]), "plan.vsdx is not there any more: it was moved, renamed or deleted.");
        assert_eq!(text_in("fr", "disk.title"), "The file changed on disk", "no French table: English");
        assert_eq!(tr("no.such.key"), "no.such.key");
        set_language("xx");
        assert_eq!(language(), "en", "an unknown language leaves English");
    }

    #[test]
    fn every_built_in_bpmn_shape_has_a_name_to_translate() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../stencils/src/bpmn");
        let names = std::fs::read_dir(folder).unwrap().filter_map(|entry| {
            let path = entry.unwrap().path();
            (path.extension()? == "svg").then(|| path.file_stem().unwrap().to_string_lossy().into_owned())
        });
        assert_english_has(names.map(|name| (format!("bpmnshape.{name}"), name)));
        assert_eq!(text_in("de", "bpmnshape.Task"), "Aufgabe");
        assert_eq!(text_in("es", "bpmnshape.Task"), "Tarea");
    }

    #[test]
    fn a_filled_in_value_is_not_read_as_a_mark() {
        assert_eq!(fill("{a} and {b} {c}", &[("a", "{b}"), ("b", "two")]), "{b} and two {c}");
    }

    #[test]
    fn every_key_the_source_asks_for_is_in_english() {
        // texts asked for as tr("key") or trf("key", ..) anywhere in the app's sources
        let en = table("en").unwrap();
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut read = 0;
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|extension| extension != "rs") {
                continue;
            }
            read += 1;
            let (name, bytes) = (path.display(), std::fs::read(&path).unwrap());
            let text = String::from_utf8_lossy(&bytes);
            for call in ["i18n::tr(\"", "i18n::trf(\""] {
                let mut rest: &str = &text;
                while let Some(at) = rest.find(call) {
                    rest = &rest[at + call.len()..];
                    let key = &rest[..rest.find('"').unwrap_or(0)];
                    assert!(en.contains_key(key), "{name} asks for {key}, which locales/en.json does not have");
                }
            }
        }
        assert!(read > 8, "the sources were read");
    }
    /// Words written straight into a widget or the status line would never reach a translator: they belong in `locales/en.json`.
    #[test]
    fn no_widget_or_status_line_is_given_words_of_its_own() {
        const CALLS: [&str; 16] = [
            ".label(", ".button(", ".heading(", ".small_button(", ".menu_button(", ".on_hover_text(", ".on_disabled_hover_text(", ".hint_text(", ".strong(", ".weak(",
            ".selected_text(", "Window::new(", "RichText::new(", "Button::new(", "CollapsingHeader::new(", "status = ",
        ];
        // marks that are the same in every language: unit symbols and the form of a colour code
        const MARKS: [&str; 6] = ["in", "pt", "px", "dpi", "mm", "#rrggbb"];
        let mut found = Vec::new();
        for entry in std::fs::read_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src")).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|extension| extension != "rs") || path.ends_with("i18n.rs") {
                continue;
            }
            let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
            for call in CALLS {
                for (at, _) in text.match_indices(call) {
                    let mut rest = text[at + call.len()..].trim_start();
                    rest = rest.strip_prefix("format!(").map_or(rest, str::trim_start);
                    let Some(words) = rest.strip_prefix('"').and_then(|rest| rest.split('"').next()) else { continue };
                    // what the program puts in between braces is not a word of ours
                    let own: String = words.split('{').map(|part| part.split_once('}').map_or(part, |(_, after)| after)).collect();
                    let own = own.replace("\\u", " ");
                    let has_words = own.split(|c: char| !c.is_ascii_alphabetic()).any(|word| word.len() > 1);
                    if has_words && !MARKS.contains(&own.trim()) {
                        found.push(format!("{}: {call}\"{words}\"", path.file_name().unwrap().to_string_lossy()));
                    }
                }
            }
        }
        assert!(found.is_empty(), "move these to locales/en.json and ask with i18n::tr:\n{}", found.join("\n"));
    }
}
