//! A diagram from a table (todo T2-04): read CSV text, choose which column is the id, the label and (optionally) the parent, show a preview,
//! then make one box per row and one connector from each row's parent to it, in ONE undo step.
//!
//! Format: comma, semicolon or tab separated (the delimiter is found from the first line unless given); fields in double quotes may hold
//! the delimiter, line breaks and `""` for one quote; a line feed or carriage return + line feed ends a row; blank rows are skipped; a
//! byte order mark at the start is ignored. The first row is a header unless `has_header` is false. Without a parent column the boxes are
//! laid out in a grid and not connected. The text is read from memory: this module opens no file and no network connection.
use std::collections::HashMap;

use serde_json::{json, Value};

use crate::Engine;

/// The most rows, columns and text the reader takes; more is refused with a message, not cut.
pub const MAX_ROWS: usize = 200;
pub const MAX_COLUMNS: usize = 64;
pub const MAX_BYTES: usize = 2_000_000;

/// Which columns mean what. Columns are counted from 0; a column given by its header name is resolved against the header row
/// (without case) when the table is previewed or imported.
#[derive(Debug, Clone, PartialEq)]
pub struct TableSpec {
    pub id_column: usize,
    pub label_column: usize,
    /// The column that names each row's parent by its id; `None`: no connectors, a grid.
    pub parent_column: Option<usize>,
    /// Header names from the JSON (`{"idColumn": "name"}`); they take the place of the numbered columns above.
    pub id_header: Option<String>,
    pub label_header: Option<String>,
    pub parent_header: Option<String>,
    pub has_header: bool,
    /// `,` `;` or a tab; `None` finds it from the first line.
    pub delimiter: Option<char>,
}

#[derive(Clone)]
enum ColumnChoice {
    Number(usize),
    Name(String),
}

impl TableSpec {
    /// From the JSON a host passes: `idColumn`, `labelColumn`, `parentColumn` (null or missing: none), `hasHeader`, `delimiter` (one character), all optional.
    /// A column is a number counted from 1, as a person counts them (and from 0 in the struct), or a header name (matched without case).
    pub fn from_json(text: &str) -> Result<Self, String> {
        let value: Value = if text.trim().is_empty() { json!({}) } else { serde_json::from_str(text).map_err(|e| format!("the table settings are not valid: {e}"))? };
        let choice = |key: &str| -> Result<Option<ColumnChoice>, String> {
            match value.get(key) {
                None | Some(Value::Null) => Ok(None),
                Some(Value::Number(number)) => number
                    .as_u64()
                    .filter(|n| (1..=MAX_COLUMNS as u64).contains(n))
                    .map(|n| Some(ColumnChoice::Number(n as usize - 1)))
                    .ok_or_else(|| format!("{key} must be a column number from 1 to {MAX_COLUMNS} or a header name")),
                Some(Value::String(name)) if !name.trim().is_empty() => Ok(Some(ColumnChoice::Name(name.trim().to_string()))),
                Some(_) => Err(format!("{key} must be a column number from 1 to {MAX_COLUMNS} or a header name")),
            }
        };
        let default = Self::default();
        let id = choice("idColumn")?;
        let label = choice("labelColumn")?.or_else(|| id.clone());
        let parent = choice("parentColumn")?;
        let mut spec = Self {
            id_column: default.id_column,
            label_column: default.label_column,
            parent_column: None,
            id_header: None,
            label_header: None,
            parent_header: None,
            has_header: value.get("hasHeader").and_then(Value::as_bool).unwrap_or(true),
            delimiter: match value.get("delimiter").and_then(Value::as_str) {
                None | Some("") => None,
                Some(text) if text == "\\t" => Some('\t'),
                Some(text) if text.chars().count() == 1 => text.chars().next(),
                Some(_) => return Err("delimiter must be one character".to_string()),
            },
        };
        match id {
            Some(ColumnChoice::Number(at)) => spec.id_column = at,
            Some(ColumnChoice::Name(header)) => spec.id_header = Some(header),
            None => {}
        }
        match label {
            Some(ColumnChoice::Number(at)) => spec.label_column = at,
            Some(ColumnChoice::Name(header)) => spec.label_header = Some(header),
            None => {}
        }
        match parent {
            Some(ColumnChoice::Number(at)) => spec.parent_column = Some(at),
            Some(ColumnChoice::Name(header)) => spec.parent_header = Some(header),
            None => {}
        }
        Ok(spec)
    }
}

/// Resolve header names in `spec` against the table's columns (the header row, or "Column 1" ... without one).
fn resolve_names(spec: &TableSpec, columns: &[String]) -> Result<TableSpec, String> {
    if spec.id_header.is_none() && spec.label_header.is_none() && spec.parent_header.is_none() {
        return Ok(spec.clone());
    }
    let mut out = spec.clone();
    out.id_header = None;
    out.label_header = None;
    out.parent_header = None;
    let find = |kind: &str, wanted: &str| -> Result<usize, String> {
        let lower = wanted.to_lowercase();
        let hits: Vec<usize> = columns.iter().enumerate().filter(|(_, name)| name.to_lowercase() == lower).map(|(at, _)| at).collect();
        match hits.as_slice() {
            [] => Err(format!("no {kind} column is called \"{wanted}\" (the columns are: {})", columns.join(", "))),
            [at] => Ok(*at),
            _ => Err(format!("more than one column is called \"{wanted}\"")),
        }
    };
    if let Some(header) = &spec.id_header {
        out.id_column = find("id", header)?;
    }
    if let Some(header) = &spec.label_header {
        out.label_column = find("label", header)?;
    }
    if let Some(header) = &spec.parent_header {
        out.parent_column = Some(find("parent", header)?);
    }
    Ok(out)
}

impl TablePreview {
    pub fn to_json(&self) -> Value {
        json!({"columns": self.columns, "rows": self.rows, "boxes": self.boxes, "connectors": self.connectors, "sample": self.sample, "warnings": self.warnings})
    }
}

impl TableImport {
    pub fn to_json(&self) -> Value {
        json!({"boxes": self.boxes, "connectors": self.connectors, "shapes": self.shapes, "warnings": self.warnings})
    }
}

impl Default for TableSpec {
    fn default() -> Self {
        Self { id_column: 0, label_column: 0, parent_column: None, id_header: None, label_header: None, parent_header: None, has_header: true, delimiter: None }
    }
}

/// The column names a table shows (its header row, or "Column 1" ... without one); empty when the text has no rows yet or cannot be read.
pub fn column_names(text: &str, has_header: bool, delimiter: Option<char>) -> Vec<String> {
    let rows = parse_csv(text, delimiter).unwrap_or_default();
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    header_names(&rows, has_header, width)
}

fn header_names(rows: &[Vec<String>], has_header: bool, width: usize) -> Vec<String> {
    if has_header {
        let first = rows.first();
        (0..width).map(|at| first.and_then(|row| row.get(at)).map(|name| name.trim().to_string()).filter(|name| !name.is_empty()).unwrap_or_else(|| format!("Column {}", at + 1))).collect()
    } else {
        (0..width).map(|at| format!("Column {}", at + 1)).collect()
    }
}

/// What a table would make, before anything is drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct TablePreview {
    /// The header names, or "Column 1", "Column 2" ... without a header.
    pub columns: Vec<String>,
    pub rows: usize,
    pub boxes: usize,
    pub connectors: usize,
    /// The first rows, as read.
    pub sample: Vec<Vec<String>>,
    /// Things the user should know: a repeated id, a parent that is not a row, a loop, an empty label.
    pub warnings: Vec<String>,
}

/// The rows of CSV text (see the module comment).
pub fn parse_csv(text: &str, delimiter: Option<char>) -> Result<Vec<Vec<String>>, String> {
    if text.len() > MAX_BYTES {
        return Err(format!("the table is larger than {} MB", MAX_BYTES / 1_000_000));
    }
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let delimiter = delimiter.unwrap_or_else(|| {
        let first = text.lines().next().unwrap_or("");
        [',', ';', '\t'].into_iter().max_by_key(|candidate| first.matches(*candidate).count()).filter(|candidate| first.contains(*candidate)).unwrap_or(',')
    });
    let mut rows: Vec<Vec<String>> = Vec::new();
    let (mut row, mut field, mut quoted, mut was_quoted) = (Vec::<String>::new(), String::new(), false, false);
    let mut chars = text.chars().peekable();
    let mut end_row = |row: &mut Vec<String>, field: &mut String, was_quoted: &mut bool, rows: &mut Vec<Vec<String>>| {
        row.push(std::mem::take(field));
        *was_quoted = false;
        let blank = row.len() == 1 && row[0].trim().is_empty();
        let finished = std::mem::take(row);
        if !blank {
            rows.push(finished);
        }
    };
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    quoted = false;
                }
            } else {
                field.push(c);
            }
        } else if c == '"' && field.is_empty() && !was_quoted {
            quoted = true;
            was_quoted = true;
        } else if c == delimiter {
            row.push(std::mem::take(&mut field));
            was_quoted = false;
        } else if c == '\n' || c == '\r' {
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            end_row(&mut row, &mut field, &mut was_quoted, &mut rows);
            if rows.len() > MAX_ROWS + 1 {
                return Err(format!("more than {MAX_ROWS} rows: cut the table down first"));
            }
        } else {
            field.push(c);
        }
    }
    if quoted {
        return Err("a quoted field is not closed".to_string());
    }
    if !field.is_empty() || !row.is_empty() {
        end_row(&mut row, &mut field, &mut was_quoted, &mut rows);
    }
    if rows.len() > MAX_ROWS + 1 {
        return Err(format!("more than {MAX_ROWS} rows: cut the table down first"));
    }
    if rows.iter().any(|row| row.len() > MAX_COLUMNS) {
        return Err(format!("more than {MAX_COLUMNS} columns"));
    }
    Ok(rows)
}

/// One box of the diagram: its id, its label, its parents (other rows, or shapes already on the page) and the row it came from.
struct Node {
    id: String,
    label: String,
    parents: Vec<usize>,
    external_parents: Vec<String>,
    cells: Vec<String>,
}

/// A shape already on the page that a parent cell may name: by its text or by its Shape Data row `id`.
struct ExistingShape {
    id: String,
    label: String,
    data_id: Option<String>,
}

fn existing_shapes(engine: &Engine, page: usize) -> Vec<ExistingShape> {
    let Some(model) = engine.document.as_ref().and_then(|document| document.pages.get(page)) else { return Vec::new() };
    model
        .shapes
        .iter()
        .filter_map(|shape| {
            let id = shape.visio_id.clone()?;
            let data_id = shape.data.iter().find(|row| row.name.eq_ignore_ascii_case("id")).map(|row| row.value.trim().to_string()).filter(|value| !value.is_empty());
            Some(ExistingShape { id, label: shape.label.trim().to_string(), data_id })
        })
        .collect()
}

/// The right edge of the shapes already on the page, in inches from the page's left edge.
fn existing_right_inches(engine: &Engine, page: usize) -> Option<f64> {
    let model = engine.document.as_ref()?.pages.get(page)?;
    model.shapes.iter().filter(|shape| shape.visio_id.is_some()).map(|shape| (shape.x + shape.w) / 96.0).fold(None, |acc: Option<f64>, right| Some(acc.map_or(right, |a| a.max(right))))
}

/// The boxes and what to tell the user, from the data rows and the spec.
fn nodes(rows: &[Vec<String>], spec: &TableSpec) -> Result<(Vec<Node>, Vec<String>), String> {
    let (found, warnings, _) = nodes_with_existing(rows, spec, &[])?;
    Ok((found, warnings))
}

/// `nodes` with the shapes already on the page: a parent cell may list several ids separated by `;` (or `|`), and an id that is
/// not a row of the table may name one of those shapes (by its text or its Shape Data row `id`). The last value says whether any
/// parent is such an existing shape.
fn nodes_with_existing(rows: &[Vec<String>], spec: &TableSpec, existing: &[ExistingShape]) -> Result<(Vec<Node>, Vec<String>, bool), String> {
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    for (name, column) in [("id", Some(spec.id_column)), ("label", Some(spec.label_column)), ("parent", spec.parent_column)] {
        if let Some(column) = column.filter(|column| *column >= width) {
            return Err(format!("the {name} column {} is not in the table, which has {width} column(s)", column + 1));
        }
    }
    let cell = |row: &Vec<String>, column: usize| row.get(column).map_or("", |text| text.trim()).to_string();
    let mut warnings = Vec::new();
    let mut found: Vec<Node> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut parent_cells: Vec<String> = Vec::new();
    for (line, row) in rows.iter().enumerate() {
        let id = cell(row, spec.id_column);
        let label = cell(row, spec.label_column);
        if id.is_empty() {
            warnings.push(format!("row {}: no id, left out", line + 1 + usize::from(spec.has_header)));
            continue;
        }
        if at.contains_key(&id) {
            warnings.push(format!("row {}: the id \"{id}\" is used again, left out", line + 1 + usize::from(spec.has_header)));
            continue;
        }
        if label.is_empty() {
            warnings.push(format!("row {}: the label is empty, the id is shown", line + 1 + usize::from(spec.has_header)));
        }
        at.insert(id.clone(), found.len());
        parent_cells.push(spec.parent_column.map_or_else(String::new, |column| cell(row, column)));
        found.push(Node { label: if label.is_empty() { id.clone() } else { label }, id, parents: Vec::new(), external_parents: Vec::new(), cells: row.clone() });
    }
    let mut uses_existing = false;
    for index in 0..found.len() {
        let raw = parent_cells[index].clone();
        if raw.is_empty() {
            continue;
        }
        let tokens: Vec<String> = raw.split([';', '|']).map(str::trim).filter(|token| !token.is_empty()).map(str::to_string).collect();
        let mut own = false;
        let mut unknown: Vec<String> = Vec::new();
        for wanted in tokens {
            if wanted == found[index].id {
                own = true;
                continue;
            }
            match at.get(&wanted) {
                Some(&parent) if parent != index => {
                    if !found[index].parents.contains(&parent) {
                        found[index].parents.push(parent);
                    }
                }
                Some(_) => own = true,
                None => match existing.iter().find(|shape| shape.label == wanted || shape.data_id.as_deref() == Some(wanted.as_str())) {
                    Some(shape) => {
                        uses_existing = true;
                        if !found[index].external_parents.contains(&shape.id) {
                            found[index].external_parents.push(shape.id.clone());
                        }
                    }
                    None => unknown.push(wanted),
                },
            }
        }
        let id = found[index].id.clone();
        if found[index].parents.is_empty() && found[index].external_parents.is_empty() {
            if own {
                warnings.push(format!("\"{id}\" is its own parent, shown as a root"));
            }
            for wanted in unknown {
                warnings.push(format!("\"{id}\": the parent \"{wanted}\" is not a row, shown as a root"));
            }
        } else {
            if own {
                warnings.push(format!("\"{id}\" is its own parent, left out"));
            }
            for wanted in unknown {
                warnings.push(format!("\"{id}\": the parent \"{wanted}\" is not a row, left out"));
            }
        }
    }
    // a loop of parents has no root: cut each edge that closes a loop
    let mut state = vec![0u8; found.len()];
    for start in 0..found.len() {
        if state[start] == 0 {
            cut_cycles(start, &mut found, &mut state, &mut warnings);
        }
    }
    Ok((found, warnings, uses_existing))
}

fn cut_cycles(node: usize, found: &mut [Node], state: &mut [u8], warnings: &mut Vec<String>) {
    state[node] = 1;
    let parents = found[node].parents.clone();
    for parent in parents {
        if state[parent] == 1 {
            found[node].parents.retain(|other| *other != parent);
            warnings.push(format!("\"{}\" is part of a loop of parents, shown as a root", found[node].id));
        } else if state[parent] == 0 {
            cut_cycles(parent, found, state, warnings);
        }
    }
    state[node] = 2;
}

fn split(text: &str, spec: &TableSpec) -> Result<(Vec<String>, Vec<Vec<String>>), String> {
    let mut rows = parse_csv(text, spec.delimiter)?;
    if rows.is_empty() {
        return Err("the table has no rows".to_string());
    }
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    let header = header_names(&rows, spec.has_header, width);
    if spec.has_header {
        rows.remove(0);
    }
    if rows.is_empty() {
        return Err("the table has a header and no rows".to_string());
    }
    Ok((header, rows))
}

/// What `import_table` would make from `text`: the columns, the counts, a sample and the warnings.
pub fn preview(text: &str, spec: &TableSpec) -> Result<TablePreview, String> {
    let (columns, rows) = split(text, spec)?;
    let spec = resolve_names(spec, &columns)?;
    let (found, warnings) = nodes(&rows, &spec)?;
    Ok(TablePreview { columns, rows: rows.len(), boxes: found.len(), connectors: found.iter().map(|node| node.parents.len() + node.external_parents.len()).sum(), sample: rows.iter().take(5).cloned().collect(), warnings })
}

/// The box size and gaps of the layout, in inches.
const BOX: (f64, f64) = (1.6, 0.6);
const GAP: (f64, f64) = (0.4, 0.7);
const MARGIN: f64 = 0.5;

/// Where each box goes, in inches from the page's top left: a tidy tree (leaves side by side, a parent centred over its children, a
/// level per row: the longest path from a root, so a child with two parents sits below both) or, without parents, a grid.
fn layout(found: &[Node], grid: bool) -> (Vec<(f64, f64)>, (f64, f64)) {
    if grid {
        let columns = (found.len() as f64).sqrt().ceil().max(1.0) as usize;
        let at: Vec<(f64, f64)> = (0..found.len()).map(|n| (MARGIN + (n % columns) as f64 * (BOX.0 + GAP.0), MARGIN + (n / columns) as f64 * (BOX.1 + GAP.1))).collect();
        let size = (MARGIN * 2.0 + columns as f64 * (BOX.0 + GAP.0) - GAP.0, MARGIN * 2.0 + found.len().div_ceil(columns) as f64 * (BOX.1 + GAP.1) - GAP.1);
        return (at, size);
    }
    let n = found.len();
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (index, node) in found.iter().enumerate() {
        for &parent in &node.parents {
            children[parent].push(index);
        }
    }
    let mut depth = vec![0usize; n];
    let mut indegree: Vec<usize> = found.iter().map(|node| node.parents.len()).collect();
    let mut queue: std::collections::VecDeque<usize> = (0..n).filter(|index| indegree[*index] == 0).collect();
    while let Some(node) = queue.pop_front() {
        for &child in &children[node] {
            depth[child] = depth[child].max(depth[node] + 1);
            indegree[child] -= 1;
            if indegree[child] == 0 {
                queue.push_back(child);
            }
        }
    }
    let mut x = vec![0.0f64; n];
    let mut placed = vec![false; n];
    let mut next_leaf = 0.0f64;
    for root in (0..n).filter(|index| found[*index].parents.is_empty()) {
        if !placed[root] {
            place_columns(root, &children, &mut x, &mut placed, &mut next_leaf);
        }
    }
    let levels = depth.iter().copied().max().unwrap_or(0) + 1;
    let at: Vec<(f64, f64)> = (0..n).map(|index| (MARGIN + x[index] * (BOX.0 + GAP.0), MARGIN + depth[index] as f64 * (BOX.1 + GAP.1))).collect();
    let size = (MARGIN * 2.0 + next_leaf.max(1.0) * (BOX.0 + GAP.0) - GAP.0, MARGIN * 2.0 + levels as f64 * (BOX.1 + GAP.1) - GAP.1);
    (at, size)
}

/// Gives each box a leaf column once (a child shared by two parents keeps the place it got first) and centres a parent over its
/// children's columns.
fn place_columns(node: usize, children: &[Vec<usize>], x: &mut [f64], placed: &mut [bool], next_leaf: &mut f64) {
    placed[node] = true;
    if children[node].is_empty() {
        x[node] = *next_leaf;
        *next_leaf += 1.0;
        return;
    }
    for &child in &children[node] {
        if !placed[child] {
            place_columns(child, children, x, placed, next_leaf);
        }
    }
    let columns: Vec<f64> = children[node].iter().filter(|child| placed[**child]).map(|child| x[*child]).collect();
    if columns.is_empty() {
        x[node] = *next_leaf;
        *next_leaf += 1.0;
    } else {
        x[node] = columns.iter().sum::<f64>() / columns.len() as f64;
    }
}

/// What an import made.
#[derive(Debug, Clone, PartialEq)]
pub struct TableImport {
    pub boxes: usize,
    pub connectors: usize,
    /// The new shapes' ids, boxes first.
    pub shapes: Vec<String>,
    pub warnings: Vec<String>,
}

impl Engine {
    /// Make a diagram of the table `text` on `page` (ONE undo step): a box per row, a connector from each row's parent to it (a
    /// parent cell may list several ids separated by `;` or `|`; an id that is not a row may name a shape already on the page by
    /// its text or Shape Data row `id`), laid out as a tree (or a grid without parents) from the page's top left (to the right of
    /// the existing shapes when a parent is one of them). Every column except the label and parent columns is written to the box
    /// as a Shape Data row named after the column. The page is made larger when the diagram does not fit; nothing is moved or deleted.
    pub fn import_table(&mut self, page: usize, text: &str, spec: &TableSpec) -> Result<TableImport, String> {
        let (columns, rows) = split(text, spec)?;
        let spec = resolve_names(spec, &columns)?;
        let existing = existing_shapes(self, page);
        let (found, warnings, uses_existing) = nodes_with_existing(&rows, &spec, &existing)?;
        if found.is_empty() {
            return Err("no row has an id".to_string());
        }
        let size: Value = serde_json::from_str(&self.page_size_json(page)?).map_err(|e| e.to_string())?;
        let (page_w, page_h) = (size["w"].as_f64().unwrap_or(11.0), size["h"].as_f64().unwrap_or(8.5));
        let (places, mut need) = layout(&found, spec.parent_column.is_none());
        let offset_x = if uses_existing { existing_right_inches(self, page).map(|right| right + GAP.0).unwrap_or(0.0).max(MARGIN) } else { 0.0 };
        let places: Vec<(f64, f64)> = places.into_iter().map(|(x, y)| (x + offset_x, y)).collect();
        need.0 += offset_x;
        let depth = self.undo_depth();
        let result = (|| -> Result<TableImport, String> {
            if need.0 > page_w || need.1 > page_h {
                self.page_op(6, page, 0, &format!("{},{}", page_w.max(need.0.ceil()), page_h.max(need.1.ceil())))?;
            }
            let page_h = page_h.max(need.1.ceil());
            let mut shapes = Vec::with_capacity(found.len());
            for (node, place) in found.iter().zip(&places) {
                // the page's y runs up from the bottom
                let (x0, y1) = (place.0, page_h - place.1);
                let id = self.draw(page, 1, x0, y1 - BOX.1, x0 + BOX.0, y1)?;
                self.edit(page, 8, &format!("{id}\n{}", node.label), 0.0, 0.0, 0.0, 0.0, 0)?;
                for (column, name) in columns.iter().enumerate() {
                    if Some(column) == spec.parent_column || (column == spec.label_column && column != spec.id_column) {
                        continue;
                    }
                    let value = node.cells.get(column).map_or("", |text| text.trim());
                    if value.is_empty() {
                        continue;
                    }
                    let row = json!({ "name": name, "label": name, "value": value, "prompt": "", "format": "", "type": 0, "invisible": false });
                    self.edit(page, 17, &format!("{id}\n{row}"), 0.0, 0.0, 0.0, 0.0, 0)?;
                }
                shapes.push(id);
            }
            let mut connectors = 0;
            for (index, node) in found.iter().enumerate() {
                for &parent in &node.parents {
                    self.add_connector(page, &shapes[parent], None, &shapes[index], None)?;
                    connectors += 1;
                }
                for parent in &node.external_parents {
                    self.add_connector(page, parent, None, &shapes[index], None)?;
                    connectors += 1;
                }
            }
            Ok(TableImport { boxes: shapes.len(), connectors, shapes, warnings })
        })();
        match result {
            Ok(done) => {
                self.collapse_history(depth);
                Ok(done)
            }
            Err(error) => {
                while self.undo_depth() > depth {
                    let _ = self.undo();
                }
                Err(error)
            }
        }
    }

    /// `preview` for a host that passes the spec as JSON.
    pub fn table_preview_json(text: &str, spec_json: &str) -> Result<String, String> {
        Ok(preview(text, &TableSpec::from_json(spec_json)?)?.to_json().to_string())
    }

    /// What `import_table` would make on `page` of the open drawing: as `preview`, but parent cells that name shapes already on
    /// the page count as connectors and are not warned about.
    pub fn table_preview_on_page(&self, page: usize, text: &str, spec: &TableSpec) -> Result<TablePreview, String> {
        let (columns, rows) = split(text, spec)?;
        let spec = resolve_names(spec, &columns)?;
        let existing = existing_shapes(self, page);
        let (found, warnings, _) = nodes_with_existing(&rows, &spec, &existing)?;
        Ok(TablePreview {
            columns,
            rows: rows.len(),
            boxes: found.len(),
            connectors: found.iter().map(|node| node.parents.len() + node.external_parents.len()).sum(),
            sample: rows.iter().take(5).cloned().collect(),
            warnings,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoted_fields_blank_lines_and_line_ends_are_read() {
        let text = "\u{feff}id,label,parent\r\n\r\n1,\"Plan, \"\"A\"\"\",\n2,\"two\nlines\",1\n\n3,plain,1";
        let rows = parse_csv(text, None).unwrap();
        assert_eq!(rows.len(), 4, "the header and three rows; blank lines are skipped");
        assert_eq!(rows[1], ["1", "Plan, \"A\"", ""], "a delimiter and doubled quotes inside quotes");
        assert_eq!(rows[2][1], "two\nlines", "a line break inside quotes");
        assert_eq!(rows[3], ["3", "plain", "1"], "no line end after the last row");
        assert!(parse_csv("a,\"open", None).is_err(), "an unclosed quote is refused");
    }

    #[test]
    fn the_delimiter_is_found_from_the_first_line() {
        assert_eq!(parse_csv("a;b;c\n1;2;3", None).unwrap()[1], ["1", "2", "3"]);
        assert_eq!(parse_csv("a\tb\n1\t2", None).unwrap()[1], ["1", "2"]);
        assert_eq!(parse_csv("a;b\n\"1,5\";2", Some(';')).unwrap()[1], ["1,5", "2"]);
    }

    #[test]
    fn too_many_rows_are_refused_not_cut() {
        let text: String = (0..MAX_ROWS + 5).map(|n| format!("{n},x\n")).collect();
        assert!(parse_csv(&text, None).unwrap_err().contains("rows"));
    }

    #[test]
    fn a_tree_has_each_parent_centred_over_its_children() {
        let (rows, _) = (parse_csv("id,label,parent\na,A,\nb,B,a\nc,C,a\nd,D,b", None).unwrap(), 0);
        let spec = TableSpec { parent_column: Some(2), ..TableSpec::default() };
        let (_, data) = split("id,label,parent\na,A,\nb,B,a\nc,C,a\nd,D,b", &spec).unwrap();
        let (found, warnings) = nodes(&data, &spec).unwrap();
        assert!(warnings.is_empty() && rows.len() == 5, "{warnings:?}");
        let (at, _) = layout(&found, false);
        // a is the root (level 0), b and c below it, d below b; a sits between its children
        assert!(at[0].1 < at[1].1 && at[1].1 < at[3].1 && (at[1].1 - at[2].1).abs() < 1e-9);
        assert!((at[0].0 - (at[1].0 + at[2].0) / 2.0).abs() < 1e-9, "the parent is centred over its children");
    }

    #[test]
    fn repeated_ids_missing_parents_and_loops_are_warned_about_and_drawn_anyway() {
        let spec = TableSpec { parent_column: Some(2), label_column: 1, ..TableSpec::default() };
        let text = "id,label,parent\na,A,b\nb,B,a\nc,C,zzz\na,again,\n,nameless,\nd,,d";
        let p = preview(text, &spec).unwrap();
        assert_eq!((p.rows, p.boxes), (6, 4), "a repeated id and an empty id are left out");
        let said = p.warnings.join(" | ");
        for wanted in ["used again", "no id", "not a row", "loop of parents", "its own parent", "label is empty"] {
            assert!(said.contains(wanted), "{wanted}: {said}");
        }
        assert!(p.connectors <= 2, "a loop is cut: {p:?}");
    }

    #[test]
    fn a_column_that_is_not_there_is_named() {
        let spec = TableSpec { label_column: 7, ..TableSpec::default() };
        assert!(preview("a,b\n1,2", &spec).unwrap_err().contains("label column 8"));
        let by_name = TableSpec::from_json(r#"{"labelColumn":"nope"}"#).unwrap();
        assert!(preview("a,b\n1,2", &by_name).unwrap_err().contains("no label column is called \"nope\""));
    }

    #[test]
    fn header_names_choose_columns_and_an_ambiguous_name_is_refused() {
        let text = "id,Name,Boss\na,Ada,\nb,Bo,a";
        let spec = TableSpec::from_json(r#"{"idColumn":"id","labelColumn":"name","parentColumn":"BOSS"}"#).unwrap();
        let p = preview(text, &spec).unwrap();
        assert_eq!((p.rows, p.boxes, p.connectors), (2, 2, 1), "{p:?}");
        // the label falls back to the id column's name when no label column is given
        let from_id = TableSpec::from_json(r#"{"idColumn":"Name"}"#).unwrap();
        let p = preview(text, &from_id).unwrap();
        assert_eq!(p.boxes, 2, "{p:?}");
        let twice = TableSpec::from_json(r#"{"idColumn":"name"}"#).unwrap();
        assert!(preview("name,name\na,b", &twice).unwrap_err().contains("more than one column is called \"name\""));
        // without a header the generated names "Column 1" ... can be used
        let generated = TableSpec::from_json(r#"{"idColumn":"Column 2","labelColumn":"Column 1","hasHeader":false}"#).unwrap();
        assert_eq!(preview("Ada,a\nBo,b", &generated).unwrap().boxes, 2);
        assert_eq!(column_names("id,Name\na,b", true, None), ["id", "Name"]);
        assert_eq!(column_names("a,b\nc,d", false, None), ["Column 1", "Column 2"]);
    }
}
