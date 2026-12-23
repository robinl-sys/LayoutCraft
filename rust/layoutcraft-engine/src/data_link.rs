//! Link a table to the shapes of a page by a key (todo T3-03 step 2): the rows of a table (CSV text read by `table_import::parse_csv`) become the
//! Shape Data of the shapes whose text (or whose Shape Data field `match_on`) is the key of the row. The first table row names the columns; the key
//! column gives the key; every other column becomes a Shape Data row of that name. A key is compared without case and without surrounding space.
//! A value typed by hand is kept on a refresh (`overwrite` false): a field that already holds a different, non-empty value is left alone and is
//! counted. ONE undo step. Nothing is written for a shape that has no matching table row.
use crate::Engine;
use std::collections::{BTreeMap, BTreeSet};

/// The User row on a shape that records the values the table wrote last time (a JSON object of field name to value):
/// a later link tells an older table value from one typed by hand by comparing the field with what it recorded.
const RECORD: &str = "LCDataLink";

/// What a link did.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LinkReport {
    /// Shapes that found their row.
    pub linked: usize,
    /// Shape Data fields written (new or changed).
    pub written: usize,
    /// Fields left as they were because they hold another, non-empty value and `overwrite` was off.
    pub kept: usize,
    /// Fields (also counted in `written`) that still held the value the table wrote before and now take its new value.
    pub refreshed: usize,
    /// Texts of shapes that found no row.
    pub unmatched_shapes: Vec<String>,
    /// Keys of table rows no shape asked for.
    pub unmatched_rows: Vec<String>,
}

impl Engine {
    /// Link `table` (header row first) to the shapes of `page` by the column `key_column` (a header name). `match_on`: the name of a Shape Data
    /// field holding the key, or `None` for the shape's text. `ids`: limit it to these shapes (empty: every shape of the page).
    pub fn link_data(&mut self, page: usize, table: &[Vec<String>], key_column: &str, match_on: Option<&str>, overwrite: bool, ids: &[String]) -> Result<LinkReport, String> {
        let header = table.first().ok_or("the table is empty")?;
        let key_at = header.iter().position(|name| name.trim().eq_ignore_ascii_case(key_column.trim())).ok_or_else(|| format!("the table has no column {key_column}"))?;
        let norm = |text: &str| text.trim().to_lowercase();
        let by_key: std::collections::BTreeMap<String, &Vec<String>> = table[1..].iter().filter(|row| row.get(key_at).is_some_and(|k| !k.trim().is_empty())).map(|row| (norm(&row[key_at]), row)).collect();
        let document = self.document().ok_or("no document")?;
        let shapes: Vec<(String, String, Vec<(String, String)>)> = document
            .pages
            .get(page)
            .ok_or_else(|| format!("no page {page}"))?
            .shapes
            .iter()
            .filter_map(|shape| Some((shape.visio_id.clone()?, shape.label.clone(), shape.data.iter().map(|row| (row.name.clone(), row.value.clone())).collect())))
            .collect();
        let recorded: BTreeMap<String, BTreeMap<String, String>> = {
            let package = self.package.as_ref().ok_or("no document")?;
            shapes
                .iter()
                .map(|(id, _, _)| {
                    let map = layoutcraft_vsdx::writer::user_value(package, page, id, RECORD)
                        .ok()
                        .flatten()
                        .and_then(|text| serde_json::from_str::<BTreeMap<String, String>>(&text).ok())
                        .unwrap_or_default();
                    (id.clone(), map)
                })
                .collect()
        };
        let mut maps = recorded;
        let mut touched: BTreeSet<String> = BTreeSet::new();
        let mut report = LinkReport::default();
        let mut used = BTreeSet::new();
        let mut jobs: Vec<(String, String, String)> = Vec::new(); // shape, column, value
        for (id, text, data) in &shapes {
            if !ids.is_empty() && !ids.contains(id) {
                continue;
            }
            let key = match match_on {
                Some(field) => data.iter().find(|(name, _)| name.eq_ignore_ascii_case(field)).map(|(_, value)| value.clone()).unwrap_or_default(),
                None => text.clone(),
            };
            if key.trim().is_empty() {
                continue;
            }
            let Some(row) = by_key.get(&norm(&key)) else {
                report.unmatched_shapes.push(key.trim().to_string());
                continue;
            };
            used.insert(norm(&key));
            report.linked += 1;
            for (column, name) in header.iter().enumerate() {
                let name = name.trim();
                if column == key_at || name.is_empty() {
                    continue;
                }
                let value = row.get(column).cloned().unwrap_or_default();
                match data.iter().find(|(known, _)| known == name) {
                    Some((_, now)) if *now == value => {}
                    Some((_, now)) => {
                        let from_table = !now.trim().is_empty() && maps.get(id).and_then(|map| map.get(name)).is_some_and(|last| last == now);
                        if !overwrite && !now.trim().is_empty() && !from_table {
                            report.kept += 1;
                        } else {
                            if from_table {
                                report.refreshed += 1;
                            }
                            jobs.push((id.clone(), name.to_string(), value.clone()));
                            maps.entry(id.clone()).or_default().insert(name.to_string(), value);
                            touched.insert(id.clone());
                        }
                    }
                    None => {
                        jobs.push((id.clone(), name.to_string(), value.clone()));
                        maps.entry(id.clone()).or_default().insert(name.to_string(), value);
                        touched.insert(id.clone());
                    }
                }
            }
        }
        report.unmatched_rows = by_key.iter().filter(|(key, _)| !used.contains(*key)).map(|(_, row)| row[key_at].trim().to_string()).collect();
        if jobs.is_empty() {
            return Ok(report);
        }
        let depth = self.undo_depth();
        for (id, name, value) in &jobs {
            let row = serde_json::json!({ "name": name, "label": name, "value": value, "type": 0 });
            if let Err(error) = self.edit(page, 17, &format!("{id}\n{row}"), 0.0, 0.0, 0.0, 0.0, 0) {
                while self.undo_depth() > depth {
                    let _ = self.undo();
                }
                return Err(error);
            }
        }
        for id in &touched {
            let Some(map) = maps.get(id) else { continue };
            let text = serde_json::to_string(map).map_err(|e| e.to_string())?;
            let bytes = match self.package.as_ref().ok_or_else(|| "no document".to_string()).and_then(|package| {
                layoutcraft_vsdx::writer::set_user_value(package, page, id, RECORD, &text).map_err(|e| e.to_string())
            }) {
                Ok(bytes) => bytes,
                Err(error) => {
                    while self.undo_depth() > depth {
                        let _ = self.undo();
                    }
                    return Err(error);
                }
            };
            if let Err(error) = self.adopt(bytes) {
                while self.undo_depth() > depth {
                    let _ = self.undo();
                }
                return Err(error);
            }
        }
        self.collapse_history(depth);
        report.written = jobs.len();
        Ok(report)
    }
}
