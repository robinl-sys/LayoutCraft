//! Spelling check of the texts of a page (F7), with an English dictionary of our own built in: the word list
//! `assets/english-words.txt.gz` (public domain; provenance in `PROVENANCE.md`), decompressed on first use.
//! Words are runs of letters; a word with an apostrophe (a contraction), an all-capitals acronym, mixed capitals or a
//! single letter is left alone. A word is known when it is in the list or in the session's added words, or when a common
//! ending leaves a known stem. Suggestions are one edit away (`Backgroud` -> `Background`); when there is none, words at
//! two edits are looked for. The check only reads the drawing; changing a word is an ordinary text edit by the host.
use std::collections::HashSet;
use std::io::Read;
use std::sync::OnceLock;

use serde_json::{json, Value};

use crate::Engine;

static WORDS: OnceLock<HashSet<String>> = OnceLock::new();

fn words() -> &'static HashSet<String> {
    WORDS.get_or_init(|| {
        let mut text = String::new();
        let bytes: &[u8] = include_bytes!("../assets/english-words.txt.gz");
        flate2::read::GzDecoder::new(bytes).read_to_string(&mut text).expect("the built-in word list is valid gzip");
        text.lines().map(|line| line.trim().to_string()).filter(|line| !line.is_empty()).collect()
    })
}

/// A word and its byte range in the text.
fn words_in(text: &str) -> Vec<(usize, usize, &str)> {
    let mut out = Vec::new();
    let mut chars = text.char_indices().peekable();
    let mut start: Option<usize> = None;
    while let Some((at, c)) = chars.next() {
        if start.is_none() {
            if c.is_alphabetic() {
                start = Some(at);
            }
            continue;
        }
        let next_letter = chars.peek().is_some_and(|(_, next)| next.is_alphabetic());
        if !c.is_alphabetic() && !(c == '\'' && next_letter) {
            let from = start.take().unwrap_or(at);
            out.push((from, at, &text[from..at]));
        }
    }
    if let Some(from) = start {
        out.push((from, text.len(), &text[from..]));
    }
    out
}

fn skip(word: &str) -> bool {
    let count = word.chars().count();
    if count < 2 || word.contains('\'') {
        return true;
    }
    // an acronym (all capitals) or a camel-case word such as iPhone is not checked
    if word.chars().all(|c| !c.is_alphabetic() || c.is_uppercase()) {
        return true;
    }
    word.chars().skip(1).any(|c| c.is_uppercase())
}

fn is_known_lower(lower: &str, extra: &[String]) -> bool {
    if extra.iter().any(|word| word == lower) || words().contains(lower) {
        return true;
    }
    for suffix in ["s", "es", "ed", "d", "ing", "ly", "er", "est"] {
        if let Some(stem) = lower.strip_suffix(suffix) {
            if stem.len() >= 3 && (extra.iter().any(|word| word == stem) || words().contains(stem)) {
                return true;
            }
            // a doubled last consonant before -ing or -ed: running -> run
            if (suffix == "ing" || suffix == "ed") && stem.len() >= 3 {
                let mut chars = stem.chars();
                let last = chars.next_back();
                let before = chars.next_back();
                if last.is_some() && last == before {
                    let shortened: String = stem[..stem.len() - 1].to_string();
                    if extra.iter().any(|word| word == &shortened) || words().contains(&shortened) {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// Optimal string alignment distance at most 2 (Damerau-Levenshtein), without a full table.
fn near(a: &[char], b: &[char]) -> bool {
    let (n, m) = (a.len(), b.len());
    if n.abs_diff(m) > 2 {
        return false;
    }
    let mut prev2 = vec![0usize; m + 1];
    let mut prev = (0..=m).collect::<Vec<_>>();
    let mut row = vec![0usize; m + 1];
    for i in 1..=n {
        row[0] = i;
        let mut best = row[0];
        for j in 1..=m {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut value = (prev[j] + 1).min(row[j - 1] + 1).min(prev[j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                value = value.min(prev2[j - 2] + 1);
            }
            row[j] = value;
            best = best.min(value);
        }
        if best > 2 {
            return false;
        }
        std::mem::swap(&mut prev2, &mut prev);
        std::mem::swap(&mut prev, &mut row);
    }
    prev[m] <= 2
}

fn suggestions(word: &str, extra: &[String]) -> Vec<String> {
    let lower = word.to_lowercase();
    let chars: Vec<char> = lower.chars().collect();
    let mut found: Vec<String> = Vec::new();
    let mut consider = |candidate: String, found: &mut Vec<String>| {
        if !found.contains(&candidate) && is_known_lower(&candidate, extra) {
            found.push(candidate);
        }
    };
    // one edit: deletion, transposition, replacement and insertion of a letter
    for i in 0..chars.len() {
        let mut v = chars.clone();
        v.remove(i);
        consider(v.into_iter().collect(), &mut found);
    }
    for i in 0..chars.len().saturating_sub(1) {
        if chars[i] != chars[i + 1] {
            let mut v = chars.clone();
            v.swap(i, i + 1);
            consider(v.into_iter().collect(), &mut found);
        }
    }
    for i in 0..chars.len() {
        for letter in 'a'..='z' {
            if chars[i] != letter {
                let mut v = chars.clone();
                v[i] = letter;
                consider(v.into_iter().collect(), &mut found);
            }
        }
    }
    for i in 0..=chars.len() {
        for letter in 'a'..='z' {
            let mut v = chars.clone();
            v.insert(i, letter);
            consider(v.into_iter().collect(), &mut found);
        }
    }
    if found.is_empty() {
        let mut near_words: Vec<(usize, String)> = Vec::new();
        for candidate in words().iter().chain(extra.iter()) {
            if candidate.chars().count().abs_diff(chars.len()) > 2 {
                continue;
            }
            let candidate_chars: Vec<char> = candidate.chars().collect();
            if near(&chars, &candidate_chars) {
                let distance = if candidate_chars.len() == chars.len() { 2 } else { 2 };
                if !near_words.iter().any(|(_, known)| known == candidate) {
                    near_words.push((distance, candidate.clone()));
                }
            }
        }
        near_words.sort();
        for (_, candidate) in near_words.into_iter().take(5) {
            consider(candidate, &mut found);
        }
    }
    found.sort();
    found.truncate(5);
    if word.chars().next().is_some_and(char::is_uppercase) {
        for suggestion in &mut found {
            let mut chars = suggestion.chars();
            if let Some(first) = chars.next() {
                *suggestion = first.to_uppercase().chain(chars).collect();
            }
        }
    }
    found
}

impl Engine {
    /// The misspelled words in the texts of page `page`, in page and text order, as JSON:
    /// `[{"owner", "word", "start", "end", "suggestions"}]`, byte ranges into the text of the shape's owner.
    /// `extra_words` are words added by the person for this check (lowercase or any case). No document is an error.
    pub fn spellcheck_page_json(&self, page: usize, extra_words: &[String]) -> Result<String, String> {
        Ok(Value::Array(self.page_spelling_issues(page, extra_words)?).to_string())
    }

    /// The misspelled words in the texts of every page, in page and text order, as JSON: the fields of
    /// `spellcheck_page_json` and `page`, the page index. `extra_words` are words added by the person. No document is an error.
    pub fn spellcheck_document_json(&self, extra_words: &[String]) -> Result<String, String> {
        let count = self.document.as_ref().ok_or("no document")?.pages.len();
        let mut issues: Vec<Value> = Vec::new();
        for page in 0..count {
            for mut issue in self.page_spelling_issues(page, extra_words)? {
                if let Some(object) = issue.as_object_mut() {
                    object.insert("page".to_string(), json!(page));
                }
                issues.push(issue);
            }
        }
        Ok(Value::Array(issues).to_string())
    }

    /// The misspelled words in any text (the text editor's live underlines), in text order, as JSON:
    /// `[{"word", "start", "end"}]`, byte ranges into `text`; no suggestions are worked out, so it is quick to
    /// call as the text changes. `extra_words` are words added by the person. Needs no document.
    pub fn spellcheck_ranges_json(&self, text: &str, extra_words: &[String]) -> String {
        Value::Array(spell_issues(text, &normalised_extra(extra_words), None, false)).to_string()
    }

    fn page_spelling_issues(&self, page: usize, extra_words: &[String]) -> Result<Vec<Value>, String> {
        let document = self.document.as_ref().ok_or("no document")?;
        let page_data = document.pages.get(page).ok_or("no such page")?;
        let extra = normalised_extra(extra_words);
        let mut seen: HashSet<String> = HashSet::new();
        let mut issues: Vec<Value> = Vec::new();
        for shape in &page_data.shapes {
            let Some(id) = shape.visio_id.as_deref().or(shape.id.as_deref()) else { continue };
            let Ok(info) = self.text_info_json(page, id) else { continue };
            let Ok(info) = serde_json::from_str::<Value>(&info) else { continue };
            let (Some(owner), Some(text)) = (info["owner"].as_str(), info["text"].as_str()) else { continue };
            if !seen.insert(owner.to_string()) {
                continue;
            }
            issues.extend(spell_issues(text, &extra, Some(owner), true));
        }
        Ok(issues)
    }
}

fn normalised_extra(extra_words: &[String]) -> Vec<String> {
    extra_words.iter().map(|word| word.trim().to_lowercase()).filter(|word| !word.is_empty()).collect()
}

/// The misspellings of one text, in order; with `owner` the issue names the shape (page checks), without it only the word and its
/// byte range (the text editor); `with_suggestions` works out the suggestions, which is slow for a long text.
fn spell_issues(text: &str, extra: &[String], owner: Option<&str>, with_suggestions: bool) -> Vec<Value> {
    let mut issues = Vec::new();
    for (start, end, word) in words_in(text) {
        if skip(word) {
            continue;
        }
        let lower = word.to_lowercase();
        if is_known_lower(&lower, extra) {
            continue;
        }
        issues.push(match (owner, with_suggestions) {
            (Some(owner), true) => json!({
                "owner": owner,
                "word": word,
                "start": start,
                "end": end,
                "suggestions": suggestions(word, extra),
            }),
            (Some(owner), false) => json!({"owner": owner, "word": word, "start": start, "end": end}),
            (None, true) => json!({"word": word, "start": start, "end": end, "suggestions": suggestions(word, extra)}),
            (None, false) => json!({"word": word, "start": start, "end": end}),
        });
    }
    issues
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_ranges_and_skipped_forms() {
        let text = "A Backgroud, don't BPMN iPhone";
        let found: Vec<(&str, usize, usize)> = words_in(text).into_iter().map(|(s, e, w)| (w, s, e)).collect();
        assert_eq!(found.iter().map(|(w, ..)| *w).collect::<Vec<_>>(), ["A", "Backgroud", "don't", "BPMN", "iPhone"]);
        for (word, start, end) in found {
            assert_eq!(&text[start..end], word);
            assert_eq!(skip(word), matches!(word, "A" | "don't" | "BPMN" | "iPhone"));
        }
    }

    #[test]
    fn a_typo_gets_suggestions_and_inflections_are_known() {
        let extra = Vec::new();
        assert!(is_known_lower("background", &extra));
        assert!(is_known_lower("backgrounds", &extra));
        assert!(is_known_lower("running", &extra));
        assert!(!is_known_lower("backgroud", &extra));
        let said = suggestions("Backgroud", &extra);
        assert!(said.contains(&"Background".to_string()), "{said:?}");
        assert!(suggestions("recieve", &extra).iter().any(|s| s == "receive"));
    }
}
