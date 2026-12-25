//! The MCP server on the native engine (docs/32-mcp.md, docs/35-mcp-native.md). `tests/oracle/tools-list.json` is the tool list of the server:
//! it is edited here, together with the tool it describes, and served as is. The retired Node server (last in commit c9aa852) had the same list.
use std::path::{Component, Path, PathBuf};

use layoutcraft_engine::bpmn_model_docs::{BpmnModelDocOptions, BpmnModelDocStyle};
use layoutcraft_engine::simulation::{SimulationLevel, SimulationOptions};
use layoutcraft_engine::{ConnectorRouteStyle, EndTarget, Engine};
use serde_json::{json, Value};

const TOOLS_LIST: &str = include_str!("../tests/oracle/tools-list.json");
const PROTOCOLS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];
const INSTRUCTIONS: &str = "Coordinates are inches, the origin is the lower left corner of the page, y grows upward. Draw shapes with draw_shape, join them with add_connector, then save as .vsdx or export.";
const PX_PER_INCH: f64 = 96.0;

pub struct Server {
    base: PathBuf,
    engine: Engine,
}

type ToolResult = Result<String, String>;

/// The most pixels a picture returned to an assistant may have on a side, and the most bytes it may have.
const PICTURE_MAX_SIDE: u32 = 3000;
const PICTURE_MAX_BYTES: usize = 3_000_000;

/// Standard base64 with padding.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16) | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8) | u32::from(*chunk.get(2).unwrap_or(&0));
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            if i <= chunk.len() {
                out.push(ALPHABET[((n >> shift) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn text_result(r: ToolResult) -> Value {
    match r {
        Ok(text) => json!({ "content": [{ "type": "text", "text": text }] }),
        Err(text) => json!({ "isError": true, "content": [{ "type": "text", "text": text }] }),
    }
}

/// JSON.stringify(v, null, 1)
fn pretty(v: &Value) -> String {
    let mut out = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b" ");
    let mut ser = serde_json::Serializer::with_formatter(&mut out, formatter);
    serde::Serialize::serialize(v, &mut ser).expect("serialise");
    String::from_utf8(out).expect("utf8")
}

/// String(v) for a JSON value: strings as they are, numbers and the rest as JSON.
fn id_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// One end of `add_connector`: `{id, side?}` is glued to a shape, `{x, y}` is loose at a page position.
fn connector_end(a: &Value, key: &str) -> Result<EndTarget, String> {
    let end = a.get(key).ok_or_else(|| format!("{key} is required"))?;
    let given = |name: &str| end.get(name).filter(|v| !v.is_null());
    let side = given("side").and_then(Value::as_u64).filter(|s| *s > 0).map(|s| s as usize);
    match (given("id"), given("x"), given("y")) {
        (Some(id), None, None) => Ok(EndTarget::Glue(id_text(id), side)),
        (None, Some(x), Some(y)) if side.is_none() => match (x.as_f64(), y.as_f64()) {
            (Some(x), Some(y)) => Ok(EndTarget::Free(x, y)),
            _ => Err(format!("{key}: x and y must be numbers")),
        },
        _ => Err(format!("{key} needs either id (with an optional side) or both x and y")),
    }
}

/// A text argument that must be there and not be empty.
fn required_text(a: &Value, key: &str) -> Result<String, String> {
    a.get(key).filter(|v| !v.is_null()).map(id_text).filter(|t| !t.trim().is_empty()).ok_or_else(|| format!("{key} is required"))
}

/// The time now (UTC) as a comment's date.
fn now() -> String {
    let seconds = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    layoutcraft_engine::comment_date(seconds)
}

fn performer_ids(a: &Value, key: &str) -> Result<Vec<String>, String> {
    match a.get(key).and_then(Value::as_array) {
        Some(list) => list
            .iter()
            .map(|item| item.as_str().map(str::to_string).ok_or_else(|| format!("{key} must hold performer ids as text")))
            .collect(),
        None => Err(format!("{key} is required and must be a list of performer ids")),
    }
}

fn ids_of(a: &Value) -> Result<Vec<String>, String> {
    match a.get("ids").and_then(Value::as_array) {
        Some(list) if !list.is_empty() => Ok(list.iter().map(id_text).collect()),
        _ => Err("ids must be a list of shape ids".into()),
    }
}

/// `points`: a list of `[x, y]` pairs in page inches.
fn points_of(a: &Value) -> Result<Vec<(f64, f64)>, String> {
    let pair = |v: &Value| match v.as_array().map(Vec::as_slice) {
        Some([x, y]) => x.as_f64().zip(y.as_f64()).filter(|(x, y)| x.is_finite() && y.is_finite()),
        _ => None,
    };
    a.get("points")
        .and_then(Value::as_array)
        .filter(|list| (2..=200).contains(&list.len()))
        .and_then(|list| list.iter().map(pair).collect())
        .ok_or_else(|| "points must be a list of 2 to 200 [x, y] pairs".into())
}

fn num(a: &Value, k: &str) -> Result<f64, String> {
    a.get(k).and_then(Value::as_f64).filter(|v| v.is_finite()).ok_or_else(|| format!("{k} must be a number"))
}

/// JS truthiness of a JSON value.
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// String(v ?? '').toLowerCase()
fn js_lower(v: &Value) -> String {
    if v.is_null() { String::new() } else { id_text(v).to_lowercase() }
}

fn flag(a: &Value, k: &str) -> i32 {
    a.get(k).is_some_and(truthy) as i32
}

/// A number the way JS prints it inside a template string (`${w}`): 11 not 11.0.
fn js_num(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

fn inch(v: f64) -> f64 {
    (v / PX_PER_INCH * 1e6).round() / 1e6
}

impl Server {
    pub fn new(root: PathBuf) -> Self {
        let mut engine = Engine::new();
        engine.new_blank(11.0, 8.5, false, "Page-1").expect("blank drawing");
        Self { base: root, engine }
    }

    /// A path below the root folder (anything else is refused).
    fn inside(&self, p: Option<&Value>) -> Result<PathBuf, String> {
        let text = p.and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or("a path is required")?;
        let mut full = self.base.clone();
        let mut depth = 0usize;
        for part in Path::new(text).components() {
            match part {
                Component::Normal(n) => {
                    full.push(n);
                    depth += 1;
                }
                Component::CurDir => {}
                Component::ParentDir if depth > 0 => {
                    full.pop();
                    depth -= 1;
                }
                _ => return Err(format!("the path is outside the root folder: {text}")),
            }
        }
        Ok(full)
    }

    /// Text of a table given as `csv` text or as a `path` below the root. An Excel workbook path (`.xlsx`, `.xlsm`, `.xltx`,
    /// `.xltm`, `.xlsb`, `.ods`) becomes its first visible worksheet, or the worksheet named by `sheet`, as CSV text for the table import
    /// and link data (engine `table_text_from_workbook`).
    fn table_text(&self, a: &Value) -> Result<String, String> {
        let sheet = a
            .get("sheet")
            .filter(|value| !value.is_null())
            .map(|value| value.as_str().ok_or("sheet must be a worksheet name"))
            .transpose()?
            .map(str::trim)
            .filter(|name| !name.is_empty());
        match (a.get("csv").and_then(Value::as_str), a.get("path")) {
            (Some(text), None) => {
                if sheet.is_some() {
                    return Err("sheet is only for an Excel workbook path (.xlsx, .xlsm, .xlsb, .ods)".into());
                }
                Ok(text.to_string())
            }
            (None, Some(path)) => {
                let full = self.inside(Some(path))?;
                let bytes = std::fs::read(&full).map_err(|e| format!("could not read the table: {e}"))?;
                let extension = full.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).unwrap_or_default();
                if ["xlsx", "xlsm", "xltx", "xltm", "xlsb", "ods"].contains(&extension.as_str()) {
                    self.engine.table_text_from_workbook(&bytes, sheet)
                } else if sheet.is_some() {
                    Err("sheet is only for an Excel workbook path (.xlsx, .xlsm, .xlsb, .ods)".into())
                } else {
                    String::from_utf8(bytes).map_err(|_| "could not read the table: the file is not UTF-8 text (use an Excel workbook or a UTF-8 CSV file)".to_string())
                }
            }
            _ => Err("give the table as either `path` or `csv`".into()),
        }
    }

    /// The optional `text` and `style` of a tool that draws a shape.
    fn text_and_style(&mut self, a: &Value, page: usize, id: &str) -> Result<(), String> {
        if let Some(text) = a.get("text").and_then(Value::as_str).filter(|t| !t.is_empty()) {
            self.engine.edit(page, 8, &format!("{id}\n{text}"), 0.0, 0.0, 0.0, 0.0, 0)?;
        }
        if let Some(style) = a.get("style").filter(|s| !s.is_null()) {
            self.engine.edit(page, 10, &format!("{id}\n{style}"), 0.0, 0.0, 0.0, 0.0, 0)?;
        }
        Ok(())
    }

    /// `export` with format png: binary, so it needs a path below the root. `scale` (pixels per 96th of an inch, 0.1 to 8,
    /// default 1) or `dpi` (48 to 600, 96 = screen size) sets the size; `transparent` true leaves the paper colour out. Giving
    /// both `scale` and `dpi` is refused.
    fn export_png(&mut self, a: &Value, page: usize) -> ToolResult {
        let shown = a.get("path").and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or("a png export needs a path")?;
        let full = self.inside(Some(&json!(shown)))?;
        let scale = match a.get("dpi") {
            None | Some(Value::Null) => match a.get("scale") {
                None | Some(Value::Null) => 1.0,
                Some(value) => value.as_f64().filter(|scale| (0.1..=8.0).contains(scale)).ok_or("scale must be from 0.1 to 8")?,
            },
            Some(value) => {
                if a.get("scale").is_some_and(|scale| !scale.is_null()) {
                    return Err("give either scale or dpi, not both".to_string());
                }
                let dpi = value.as_f64().filter(|dpi| (48.0..=600.0).contains(dpi)).ok_or("dpi must be from 48 to 600")?;
                dpi / 96.0
            }
        };
        let transparent = match a.get("transparent") {
            None | Some(Value::Null) => false,
            Some(value) => value.as_bool().ok_or("transparent must be true or false")?,
        };
        let bytes = self.engine.png_with_options(page, scale, transparent).ok_or("no document")??;
        if let Some(dir) = full.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        craft_atomic::atomic_write(&full, &bytes).map_err(|e| e.to_string())?;
        Ok(format!("wrote {shown} ({} bytes)", bytes.len()))
    }

    /// The picture of a page for an assistant: an MCP image block (base64 PNG) after a text line with its size. Refused, with the reason, when the
    /// picture would be wider or higher than `PICTURE_MAX_SIDE` pixels or larger than `PICTURE_MAX_BYTES`.
    fn page_picture(&mut self, a: &Value) -> Value {
        let made = (|| -> Result<(Vec<u8>, u32, u32), String> {
            let page = self.page(a)?;
            let scale = match a.get("scale") {
                None | Some(Value::Null) => 1.0,
                Some(value) => value.as_f64().filter(|scale| (0.1..=4.0).contains(scale)).ok_or("scale must be from 0.1 to 4")?,
            };
            let selection: Vec<String> = match a.get("selection") {
                None | Some(Value::Null) => Vec::new(),
                Some(value) => {
                    let list = value.as_array().ok_or("selection must be an array of shape or connector ids")?;
                    let ids = list.iter().map(|id| id.as_str().map(str::to_string).ok_or("selection must be an array of shape or connector ids")).collect::<Result<Vec<_>, _>>()?;
                    if ids.is_empty() {
                        return Err("selection must name at least one shape or connector".to_string());
                    }
                    ids
                }
            };
            let bytes = if selection.is_empty() {
                self.engine.png(page, scale).ok_or("no document")??
            } else {
                let region = self.engine.picture_region(page, &selection).ok_or("none of the shapes or connectors in selection are on that page")?;
                self.engine.png_region(page, region, scale).ok_or("no document")??
            };
            let side = |at: usize| bytes.get(at..at + 4).map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
            let (width, height) = (side(16), side(20));
            if width > PICTURE_MAX_SIDE || height > PICTURE_MAX_SIDE {
                return Err(format!("the picture would be {width} x {height} pixels; the most is {PICTURE_MAX_SIDE} on a side. Use a smaller scale."));
            }
            if bytes.len() > PICTURE_MAX_BYTES {
                return Err(format!("the picture is {} bytes; the most is {PICTURE_MAX_BYTES}. Use a smaller scale.", bytes.len()));
            }
            Ok((bytes, width, height))
        })();
        match made {
            Ok((bytes, width, height)) => json!({ "content": [
                { "type": "text", "text": format!("{width} x {height} pixels") },
                { "type": "image", "data": base64(&bytes), "mimeType": "image/png" },
            ] }),
            Err(error) => text_result(Err(error)),
        }
    }

    fn page(&self, a: &Value) -> Result<usize, String> {
        let count = self.engine.page_count().unwrap_or(0);
        let n = match a.get("page") {
            None | Some(Value::Null) => 0.0,
            Some(v) => v.as_f64().unwrap_or(f64::NAN),
        };
        if n.fract() != 0.0 || n < 0.0 || n >= count as f64 {
            return Err(format!("no page {} (the drawing has {count})", a.get("page").map_or("0".to_string(), |v| v.to_string().trim_matches('"').to_string())));
        }
        Ok(n as usize)
    }

    fn model(&self) -> Value {
        self.engine.json().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)
    }

    pub fn handle_line(&mut self, line: &str) -> Vec<String> {
        let msg: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(_) => return vec![json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "parse error" } }).to_string()],
        };
        let batch = match msg {
            Value::Array(list) => list,
            one => vec![one],
        };
        batch.iter().filter_map(|one| self.handle(one)).map(|v| v.to_string()).collect()
    }

    /// One JSON-RPC message in, the response (None for a notification) out.
    pub fn handle(&mut self, msg: &Value) -> Option<Value> {
        let id = msg.get("id").cloned();
        let method = msg.get("method").and_then(Value::as_str);
        let params = msg.get("params").cloned().unwrap_or(Value::Null);
        let ok = |result: Value| Some(json!({ "jsonrpc": "2.0", "id": id.clone(), "result": result }));
        let err = |code: i64, message: String| Some(json!({ "jsonrpc": "2.0", "id": id.clone().unwrap_or(Value::Null), "error": { "code": code, "message": message } }));
        let Some(method) = method else {
            return if id.is_none() { None } else { err(-32600, "invalid request".into()) };
        };
        id.as_ref()?; // notifications need no answer
        match method {
            "initialize" => {
                let want = params.get("protocolVersion").and_then(Value::as_str).unwrap_or("");
                let version = if PROTOCOLS.contains(&want) { want } else { PROTOCOLS[0] };
                ok(json!({ "protocolVersion": version, "capabilities": { "tools": { "listChanged": false }, "resources": { "listChanged": false } }, "serverInfo": { "name": "layoutcraft", "version": env!("CARGO_PKG_VERSION") }, "instructions": INSTRUCTIONS }))
            }
            "ping" => ok(json!({})),
            "tools/list" => ok(serde_json::from_str(TOOLS_LIST).expect("tools-list.json")),
            "tools/call" => {
                let Some(name) = params.get("name").and_then(Value::as_str) else { return err(-32602, "name is required".into()) };
                let args = match params.get("arguments") {
                    Some(v) if !v.is_null() => v.clone(),
                    _ => json!({}),
                };
                if let Err(error) = self.check_expected_revision(&args) {
                    return ok(text_result(Err(error)));
                }
                if name == "page_picture" {
                    return ok(self.page_picture(&args));
                }
                ok(text_result(self.call_tool(name, &args)))
            }
            "resources/list" => {
                let names: Vec<String> = self.engine.page_names_json().ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
                let mut list: Vec<Value> = names.iter().enumerate().map(|(i, n)| json!({ "uri": format!("layoutcraft://page/{i}/svg"), "name": format!("{n} (SVG)"), "mimeType": "image/svg+xml" })).collect();
                list.push(json!({ "uri": "layoutcraft://model", "name": "Drawing model (JSON)", "mimeType": "application/json" }));
                ok(json!({ "resources": list }))
            }
            "resources/read" => {
                let uri = params.get("uri").and_then(Value::as_str).unwrap_or("");
                if uri == "layoutcraft://model" {
                    return ok(json!({ "contents": [{ "uri": uri, "mimeType": "application/json", "text": self.engine.json().unwrap_or_default() }] }));
                }
                let page = uri.strip_prefix("layoutcraft://page/").and_then(|r| r.strip_suffix("/svg")).filter(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())).and_then(|d| d.parse::<usize>().ok());
                if let Some(n) = page.filter(|n| *n < self.engine.page_count().unwrap_or(0)) {
                    if let Some(Ok(svg)) = self.engine.svg(n, false) {
                        return ok(json!({ "contents": [{ "uri": uri, "mimeType": "image/svg+xml", "text": svg }] }));
                    }
                }
                err(-32002, format!("no such resource: {uri}"))
            }
            "prompts/list" => ok(json!({ "prompts": [] })),
            other => err(-32601, format!("method not found: {other}")),
        }
    }

    /// Refuse a call whose `expectedRevision` is not the drawing's current revision: nothing runs and nothing changes.
    fn check_expected_revision(&self, a: &Value) -> Result<(), String> {
        let Some(given) = a.get("expectedRevision").filter(|v| !v.is_null()) else { return Ok(()) };
        let want = given.as_str().ok_or("expectedRevision must be the revision string document_revision returned")?;
        let now = self.engine.revision().ok_or("no document is open, so expectedRevision cannot match")?;
        if want != now {
            return Err(format!("the drawing is at revision {now}, not {want}: it changed since it was read; nothing was changed. Call document_revision and try again"));
        }
        Ok(())
    }

    fn call_tool(&mut self, name: &str, a: &Value) -> ToolResult {
        if self.engine.batch_active() && !matches!(name, "begin_batch" | "end_batch" | "cancel_batch" | "draw_shape" | "set_text" | "add_connector") {
            return Err("a batch is open: only draw_shape, set_text and add_connector work until end_batch or cancel_batch".into());
        }
        match name {
            "document_revision" => {
                let revision = self.engine.revision().ok_or("no document is open")?;
                Ok(pretty(&json!({ "revision": revision })))
            }
            "begin_batch" => {
                let p = self.page(a)?;
                self.engine.begin_batch(p)?;
                Ok(pretty(&json!({ "page": p, "batch": true })))
            }
            "end_batch" => {
                let summary = self.engine.end_batch()?;
                Ok(pretty(&summary.to_json()))
            }
            "cancel_batch" => {
                let cancelled = self.engine.cancel_batch()?;
                Ok(pretty(&json!({ "cancelled": cancelled })))
            }
            "new_drawing" => {
                let num = |k: &str, d: f64| a.get(k).and_then(Value::as_f64).unwrap_or(d);
                let label = a.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or("Page-1");
                self.engine.new_blank(num("width", 11.0), num("height", 8.5), a.get("metric").and_then(Value::as_bool).unwrap_or(false), label)?;
                Ok("new drawing".into())
            }
            "new_from_template" => {
                let id = a.get("template").and_then(Value::as_str).ok_or("template is required")?;
                let metric = a.get("metric").and_then(Value::as_bool).unwrap_or(false);
                self.engine.new_from_builtin(id, metric)?;
                Ok(format!("new drawing from the built-in {id} template"))
            }
            "open" => {
                let full = self.inside(a.get("path"))?;
                let bytes = std::fs::read(&full).map_err(|e| e.to_string())?;
                let shown = a["path"].as_str().unwrap_or("");
                match full.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
                    Some("drawio") => {
                        self.engine.new_blank(11.0, 8.5, false, "Page-1")?;
                        let r = self.engine.import_drawio(&bytes)?;
                        Ok(format!("opened {shown} (draw.io): {r:?}"))
                    }
                    Some("excalidraw") => {
                        self.engine.new_blank(11.0, 8.5, false, "Page-1")?;
                        let r = self.engine.import_excalidraw(&String::from_utf8_lossy(&bytes))?;
                        Ok(format!("opened {shown} (Excalidraw): {r:?}"))
                    }
                    Some("dxf") => {
                        let r = self.engine.import_dxf(&bytes)?;
                        Ok(format!("opened {shown} (DXF) as a new drawing: {}", r.notice()))
                    }
                    Some("json") => {
                        let notice = self.engine.open_model_json(&bytes)?;
                        Ok(format!("opened {shown} (model JSON) as a new drawing: {notice}"))
                    }
                    _ => {
                        self.engine.open(bytes)?;
                        let mapped = self
                            .engine
                            .map_visio_bpmn_all()
                            .ok()
                            .and_then(|mapped| {
                                let shapes = mapped["shapes"].as_u64().unwrap_or(0);
                                let connectors = mapped["connectors"].as_u64().unwrap_or(0);
                                let unmapped = mapped["unmapped"].as_array().map_or(0, Vec::len) as u64;
                                (shapes + connectors + unmapped > 0).then(|| format!(". mapped {shapes} Visio BPMN shape(s) and {connectors} connector(s); {unmapped} left as they are"))
                            })
                            .unwrap_or_default();
                        let converted = self.engine.open_notice().map_or_else(String::new, |notice| format!(". {notice}"));
                        Ok(format!("opened {shown}: {} page(s){converted}{mapped}", self.engine.page_count().unwrap_or(0)))
                    }
                }
            }
            "save" => {
                let full = self.inside(a.get("path"))?;
                // only the model file's own double ending, so that no other .json file below the root is written over
                let name = full.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
                let model = name.ends_with(".layoutcraft.json");
                if !model && full.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() != Some("vsdx") {
                    return Err("the file name must end in .vsdx or .layoutcraft.json".into());
                }
                if let Some(dir) = full.parent() {
                    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                }
                let shown = a["path"].as_str().unwrap_or("");
                if model {
                    let text = self.engine.json().ok_or("no document")?;
                    craft_atomic::atomic_write(&full, text.as_bytes()).map_err(|e| e.to_string())?;
                    let losses = self.engine.model_json_loss_notice().map_or_else(String::new, |notice| format!(". {notice}"));
                    return Ok(format!("saved {shown}{losses}"));
                }
                craft_atomic::atomic_write(&full, self.engine.export().ok_or("no document")?).map_err(|e| e.to_string())?;
                Ok(format!("saved {shown}"))
            }
            "list_pages" => {
                let names: Vec<String> = serde_json::from_str(&self.engine.page_names_json()?).map_err(|e| e.to_string())?;
                let model = self.model();
                let mut rows = Vec::new();
                for (i, n) in names.iter().enumerate() {
                    let size: Value = serde_json::from_str(&self.engine.page_size_json(i)?).map_err(|e| e.to_string())?;
                    let shapes = model["pages"][i]["shapes"].as_array().map_or(0, Vec::len);
                    rows.push(json!({ "index": i, "name": n, "width": size["w"], "height": size["h"], "shapes": shapes }));
                }
                Ok(pretty(&Value::Array(rows)))
            }
            "page_breaks" => {
                let p = self.page(a)?;
                Ok(pretty(&serde_json::from_str::<Value>(&self.engine.page_breaks_json(p)?).map_err(|e| e.to_string())?))
            }
            "list_shapes" => {
                let p = self.page(a)?;
                let size: Value = serde_json::from_str(&self.engine.page_size_json(p)?).map_err(|e| e.to_string())?;
                let page_h = size["h"].as_f64().unwrap_or(0.0);
                let names: Value = serde_json::from_str(&self.engine.shape_names_json(p)?).map_err(|e| e.to_string())?;
                let model = self.model();
                let rows: Vec<Value> = model["pages"][p]["shapes"].as_array().map_or_else(Vec::new, |list| list.iter().map(|s| shape_row(s, page_h, &names)).collect());
                Ok(pretty(&Value::Array(rows)))
            }
            "export" => {
                let p = self.page(a)?;
                let format = a.get("format").and_then(Value::as_str).unwrap_or("");
                if format == "png" {
                    return self.export_png(a, p);
                }
                if format == "pptx" {
                    let shown = a.get("path").and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or("a pptx export needs a path")?;
                    let full = self.inside(Some(&json!(shown)))?;
                    let bytes = self.engine.export_pptx()?;
                    if let Some(dir) = full.parent() {
                        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                    }
                    craft_atomic::atomic_write(&full, &bytes).map_err(|e| e.to_string())?;
                    return Ok(format!("wrote {shown} ({} bytes): one slide per page, each a picture of the page, not editable shapes", bytes.len()));
                }
                let model_args = || -> Result<BpmnModelDocOptions, String> {
                    let pages = match a.get("pages") {
                        None | Some(Value::Null) => None,
                        Some(Value::Array(list)) => Some(
                            list.iter()
                                .map(|item| item.as_u64().map(|page| page as usize).ok_or_else(|| "pages must be a list of page indexes (whole numbers, 0 = first)".to_string()))
                                .collect::<Result<Vec<_>, _>>()?,
                        ),
                        Some(_) => return Err("pages must be a list of page indexes".into()),
                    };
                    let title = match a.get("title") {
                        None | Some(Value::Null) => None,
                        Some(Value::String(text)) => Some(text.clone()),
                        Some(_) => return Err("title must be text".into()),
                    };
                    let style_value = a.get("style");
                    let style_file = a.get("styleFile");
                    if style_value.is_some_and(|value| !value.is_null()) && style_file.is_some_and(|value| !value.is_null()) {
                        return Err("give either style or styleFile, not both".into());
                    }
                    let mut style = "default".to_string();
                    let mut custom_style: Option<BpmnModelDocStyle> = None;
                    if style_file.is_some_and(|value| !value.is_null()) {
                        let shown = style_file.and_then(Value::as_str).map(str::trim).filter(|path| !path.is_empty()).ok_or("styleFile must be a file path below the root")?;
                        let full = self.inside(Some(&json!(shown)))?;
                        let text = std::fs::read_to_string(&full).map_err(|error| format!("could not read the style file {shown}: {error}"))?;
                        custom_style = Some(BpmnModelDocStyle::parse_json(&text)?);
                    } else {
                        match style_value {
                            None | Some(Value::Null) => {}
                            Some(Value::String(text)) => style = text.clone(),
                            Some(Value::Object(_)) => {
                                let text = serde_json::to_string(style_value.unwrap_or(&Value::Null)).map_err(|error| error.to_string())?;
                                custom_style = Some(BpmnModelDocStyle::parse_json(&text)?);
                            }
                            Some(_) => return Err("style must be default, classic, a style object or styleFile".into()),
                        }
                    }
                    let elements = match a.get("elements") {
                        None | Some(Value::Null) => Vec::new(),
                        Some(Value::Array(list)) => {
                            let mut entries = Vec::new();
                            for item in list {
                                let object = item.as_object().ok_or("elements must be a list of {page, ids} objects")?;
                                if object.keys().any(|key| key != "page" && key != "ids") {
                                    return Err("elements items accept only page and ids".into());
                                }
                                let page = object.get("page").and_then(Value::as_u64).map(|page| page as usize).ok_or("each elements item needs a whole-number page index")?;
                                let ids = object.get("ids").and_then(Value::as_array).ok_or("each elements item needs an ids list of BPMN element ids")?;
                                let ids = ids
                                    .iter()
                                    .map(|id| id.as_str().map(str::to_string).ok_or_else(|| "elements ids must be text".to_string()))
                                    .collect::<Result<Vec<_>, _>>()?;
                                entries.push((page, ids));
                            }
                            entries
                        }
                        Some(_) => return Err("elements must be a list of {page, ids} objects".into()),
                    };
                    Ok(BpmnModelDocOptions { pages, title, style, custom_style, elements })
                };
                if format == "bpmn-xlsx" || format == "bpmn-docx" {
                    let shown = a.get("path").and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or("an xlsx or docx export needs a path")?;
                    let full = self.inside(Some(&json!(shown)))?;
                    let bytes = if format == "bpmn-docx" { self.engine.bpmn_documentation_docx(p)? } else { self.engine.bpmn_documentation(p)?.xlsx };
                    if let Some(dir) = full.parent() {
                        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                    }
                    craft_atomic::atomic_write(&full, &bytes).map_err(|e| e.to_string())?;
                    return Ok(format!("wrote {shown} ({} bytes): {}", bytes.len(), if format == "bpmn-docx" { "the process documentation as a Word document" } else { "the elements table as an Excel workbook" }));
                }
                if format == "bpmn-model-xlsx" || format == "bpmn-model-docx" || format == "bpmn-model-pdf" {
                    let options = model_args()?;
                    let shown = a.get("path").and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or("a model-wide xlsx, docx or pdf export needs a path")?;
                    let full = self.inside(Some(&json!(shown)))?;
                    let (bytes, what) = match format {
                        "bpmn-model-docx" => (self.engine.bpmn_model_documentation_docx_with_options(&options)?, "the model-wide process documentation as a Word document"),
                        "bpmn-model-pdf" => (self.engine.bpmn_model_documentation_pdf_with_options(&options)?, "the model-wide process documentation as a PDF"),
                        _ => (self.engine.bpmn_model_documentation_with_options(&options)?.xlsx, "the model-wide elements table as an Excel workbook"),
                    };
                    if let Some(dir) = full.parent() {
                        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                    }
                    craft_atomic::atomic_write(&full, &bytes).map_err(|e| e.to_string())?;
                    return Ok(format!("wrote {shown} ({} bytes): {what}", bytes.len()));
                }
                let text = match format {
                    "svg" => self.engine.svg_described(p, false).ok_or("no document")??,
                    "dxf" => self.engine.export_dxf(p)?.dxf,
                    "drawio" => self.engine.export_drawio()?,
                    "excalidraw" => pretty(&self.engine.export_excalidraw(p)?),
                    "share" => self.engine.export_share_file()?.html,
                    "mermaid" => self.engine.export_mermaid(p)?.text,
                    "mermaid-sequence" => self.engine.export_mermaid_sequence(p)?.text,
                    "mermaid-classes" => self.engine.export_mermaid_classes(p)?.text,
                    "dot" => self.engine.export_dot(p)?.text,
                    "graphml" => self.engine.export_graphml(p)?.text,
                    "xpdl" => self.engine.export_xpdl(p)?.text,
                    "bpsim1" => self.engine.export_bpsim(p, layoutcraft_engine::bpsim::BpsimVersion::V1)?.xml,
                    "bpsim2" => self.engine.export_bpsim(p, layoutcraft_engine::bpsim::BpsimVersion::V2)?.xml,
                    "bpmn-doc" => self.engine.bpmn_documentation(p)?.html,
                    "bpmn-csv" => self.engine.bpmn_documentation(p)?.csv,
                    "bpmn-model-doc" => {
                        let options = model_args()?;
                        self.engine.bpmn_model_documentation_with_options(&options)?.html
                    }
                    "bpmn-model-csv" => {
                        let options = model_args()?;
                        self.engine.bpmn_model_documentation_with_options(&options)?.csv
                    }
                    _ => return Err("format must be svg, png, pptx, dxf, drawio, excalidraw, mermaid, mermaid-sequence, mermaid-classes, dot, graphml, xpdl, bpsim1, bpsim2, bpmn-doc, bpmn-csv, bpmn-xlsx, bpmn-docx, bpmn-model-doc, bpmn-model-csv, bpmn-model-xlsx, bpmn-model-docx, bpmn-model-pdf or share".into()),
                };
                let Some(shown) = a.get("path").and_then(Value::as_str).filter(|s| !s.is_empty()) else { return Ok(text) };
                let full = self.inside(Some(&json!(shown)))?;
                if let Some(dir) = full.parent() {
                    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                }
                craft_atomic::atomic_write(&full, text.as_bytes()).map_err(|e| e.to_string())?;
                let notice = self.engine.export_notice(format, p).map(|n| format!(". {n}")).unwrap_or_default();
                Ok(format!("wrote {shown} ({} characters){notice}", text.encode_utf16().count()))
            }
            "draw_shape" => {
                let p = self.page(a)?;
                if self.engine.batch_active() && a.get("style").filter(|s| !s.is_null()).is_some() {
                    return Err("style is not applied inside a batch: draw without style, then style the shapes after end_batch".into());
                }
                let kinds = ["rectangle", "rounded", "ellipse", "diamond", "triangle", "textbox", "line"];
                let kind = a.get("kind").and_then(Value::as_str).and_then(|k| kinds.iter().position(|x| *x == k)).ok_or_else(|| format!("kind must be one of {}", kinds.join(", ")))?;
                let (x0, y0, x1, y1) = (num(a, "x0")?, num(a, "y0")?, num(a, "x1")?, num(a, "y1")?);
                let id = self.engine.draw(p, kind as i32, x0, y0, x1, y1)?;
                self.text_and_style(a, p, &id)?;
                Ok(pretty(&json!({ "id": id })))
            }
            "draw_path" => {
                let p = self.page(a)?;
                let points = points_of(a)?;
                let id = match a.get("kind").and_then(Value::as_str) {
                    Some("polyline") => self.engine.draw_polyline(p, &points, false)?,
                    Some("polygon") => self.engine.draw_polyline(p, &points, true)?,
                    Some("curve") => self.engine.draw_curve(p, &points)?,
                    Some("arc") => match points[..] {
                        [from, to] => self.engine.draw_arc(p, from, to, num(a, "bow")?)?,
                        _ => return Err("an arc takes two points and a bow".into()),
                    },
                    _ => return Err("kind must be one of polyline, polygon, curve, arc".into()),
                };
                self.text_and_style(a, p, &id)?;
                Ok(pretty(&json!({ "id": id })))
            }
            "edit_points" => {
                let p = self.page(a)?;
                let id = a.get("id").map(id_text).filter(|id| !id.is_empty() && !id.contains('|')).ok_or("id must be a shape id")?;
                let index = || a.get("index").and_then(Value::as_u64).ok_or("index must be a point or segment number, from 0");
                let (op, text) = match a.get("action").and_then(Value::as_str) {
                    Some("list") => return self.engine.freeform_points_json(p, &id),
                    Some("move") => (27, format!("{id}|{}|{}|{}", index()?, num(a, "x")?, num(a, "y")?)),
                    Some("insert") => (28, format!("{id}|{}|{}|{}", index()?, num(a, "x")?, num(a, "y")?)),
                    Some("delete") => (29, format!("{id}|{}", index()?)),
                    Some("bend") => (34, format!("{id}|{}|{}", index()?, num(a, "bow")?)),
                    _ => return Err("action must be one of list, move, insert, delete, bend".into()),
                };
                self.engine.page_op(op, p, 0, &text)?;
                Ok("ok".into())
            }
            "fit_curve" => {
                let p = self.page(a)?;
                let id = a.get("id").map(id_text).filter(|id| !id.is_empty() && !id.contains('|')).ok_or("id must be a shape id")?;
                self.engine.page_op(35, p, 0, &id)?;
                Ok("ok".into())
            }
            "background_pages" => {
                Ok(pretty(&serde_json::from_str::<Value>(&self.engine.background_info_json()?).map_err(|e| e.to_string())?))
            }
            "set_background_page" => {
                let p = self.page(a)?;
                let background = a.get("background").map(id_text).unwrap_or_default();
                if !background.is_empty() {
                    let info: Value = serde_json::from_str(&self.engine.background_info_json()?).map_err(|e| e.to_string())?;
                    let known = info["backgrounds"].as_array().is_some_and(|list| list.iter().any(|b| b["id"].as_str() == Some(background.as_str())));
                    if !known {
                        return Err("no background page has that id (see background_pages)".into());
                    }
                }
                self.engine.page_op(12, p, 0, &background)?;
                Ok("ok".into())
            }
            "make_background_page" => {
                let p = self.page(a)?;
                self.engine.page_op(13, p, 0, "")?;
                Ok("ok".into())
            }
            "make_foreground_page" => {
                let background = required_text(a, "background")?;
                if background.contains('|') {
                    return Err("no background page has that id".into());
                }
                let shown = self.engine.page_op(14, 0, 0, &background)?;
                let page: usize = shown.trim().parse().map_err(|_| format!("unexpected page index {shown}"))?;
                Ok(pretty(&json!({ "page": page })))
            }
            "add_connector" => {
                let p = self.page(a)?;
                let (from, to) = (connector_end(a, "from")?, connector_end(a, "to")?);
                let id = self.engine.add_connector_between(p, &from, &to)?;
                Ok(pretty(&json!({ "id": id })))
            }
            "insert_shape_on_connector" => {
                let p = self.page(a)?;
                let kinds = ["rectangle", "rounded", "ellipse", "diamond", "triangle", "textbox"];
                let kind = a.get("kind").and_then(Value::as_str).and_then(|k| kinds.iter().position(|x| *x == k)).ok_or_else(|| format!("kind must be one of {}", kinds.join(", ")))?;
                let connector = a.get("connector").map(id_text).filter(|id| !id.is_empty()).ok_or("connector is required")?;
                let id = self.engine.insert_shape_on_connector(p, &connector, kind as i32)?;
                Ok(pretty(&json!({ "id": id })))
            }
            "set_text" => {
                let p = self.page(a)?;
                let id = a.get("id").map(id_text).unwrap_or_default();
                let text = a.get("text").map(id_text).unwrap_or_default();
                self.engine.edit(p, 8, &format!("{id}\n{text}"), 0.0, 0.0, 0.0, 0.0, 0)?;
                Ok("ok".into())
            }
            "style_shapes" => {
                let p = self.page(a)?;
                let ids = ids_of(a)?;
                let style = a.get("style").filter(|s| !s.is_null()).cloned().unwrap_or_else(|| json!({}));
                self.engine.edit(p, 10, &format!("{}\n{style}", ids.join("\n")), 0.0, 0.0, 0.0, 0.0, 0)?;
                Ok("ok".into())
            }
            "delete_shapes" => {
                let p = self.page(a)?;
                self.engine.edit(p, 6, &ids_of(a)?.join("\n"), 0.0, 0.0, 0.0, 0.0, 0)?;
                Ok("ok".into())
            }
            "add_page" => {
                let count = self.engine.page_count().unwrap_or(0);
                let after = a.get("after").and_then(Value::as_f64).map_or(count.saturating_sub(1), |v| v.max(0.0) as usize);
                self.engine.page_op(1, after, 0, a.get("name").and_then(Value::as_str).unwrap_or(""))?;
                Ok(format!("pages: {}", self.engine.page_count().unwrap_or(0)))
            }
            "move_shapes" => {
                let p = self.page(a)?;
                let ids = ids_of(a)?;
                let (dx, dy) = (num(a, "dx")?, num(a, "dy")?);
                if ids.len() == 1 {
                    self.engine.edit(p, 2, &ids[0], dx, dy, 0.0, 0.0, 0)?;
                } else {
                    self.engine.edit(p, 5, &ids.join("\n"), dx, dy, 0.0, 0.0, 0)?;
                }
                Ok("ok".into())
            }
            "rotate_shapes" => {
                let p = self.page(a)?;
                let ids = ids_of(a)?;
                self.engine.edit(p, 11, &ids.join("\n"), num(a, "degrees")? * std::f64::consts::PI / 180.0, 0.0, 0.0, 0.0, 0)?;
                Ok("ok".into())
            }
            "flip_shapes" => {
                let p = self.page(a)?;
                let ids = ids_of(a)?;
                self.engine.edit(p, 12, &ids.join("\n"), 0.0, 0.0, 0.0, 0.0, flag(a, "vertical"))?;
                Ok("ok".into())
            }
            "align_shapes" => {
                let p = self.page(a)?;
                let modes = ["left", "center", "right", "top", "middle", "bottom"];
                let ids = ids_of(a)?;
                let m = a.get("mode").and_then(Value::as_str).and_then(|m| modes.iter().position(|x| *x == m)).ok_or("mode must be left, center, right, top, middle or bottom")?;
                self.engine.edit(p, 14, &ids.join("\n"), m as f64, 0.0, 0.0, 0.0, 0)?;
                Ok("ok".into())
            }
            "distribute_shapes" => {
                let ids = ids_of(a)?;
                if ids.len() < 3 {
                    return Err("distribute needs at least three shapes".into());
                }
                let p = self.page(a)?;
                self.engine.edit(p, 15, &ids.join("\n"), 0.0, 0.0, 0.0, 0.0, flag(a, "vertical"))?;
                Ok("ok".into())
            }
            "group_shapes" => {
                let ids = ids_of(a)?;
                if ids.len() < 2 {
                    return Err("a group needs at least two shapes".into());
                }
                let p = self.page(a)?;
                let id = self.engine.group_op(p, 0, &ids.join("\n"))?;
                Ok(pretty(&json!({ "id": id })))
            }
            "ungroup_shape" => {
                let p = self.page(a)?;
                self.engine.group_op(p, 1, &a.get("id").map(id_text).unwrap_or_default())?;
                Ok("ok".into())
            }
            "reorder_shapes" => {
                let p = self.page(a)?;
                let ids = ids_of(a)?;
                let how = a.get("how").and_then(Value::as_str).unwrap_or("");
                let op = ["front", "back", "forward", "backward"].iter().position(|x| *x == how).ok_or_else(|| format!("unknown drawing order {how}"))? as i32 + 2;
                self.engine.group_op(p, op, &ids.join("\n"))?;
                Ok("ok".into())
            }
            "shape_operation" => {
                let ids = ids_of(a)?;
                if ids.len() < 2 {
                    return Err("a shape operation needs at least two shapes".into());
                }
                let p = self.page(a)?;
                let how = a.get("how").and_then(Value::as_str).unwrap_or("");
                let op = ["union", "combine", "fragment", "intersect", "subtract", "join", "trim"].iter().position(|x| *x == how).ok_or_else(|| format!("unknown shape operation {how}"))? as i32 + 6;
                let result = self.engine.group_op(p, op, &ids.join("\n"))?;
                Ok(pretty(&serde_json::from_str::<Value>(&result).map_err(|e| e.to_string())?))
            }
            "list_connectors" => {
                let p = self.page(a)?;
                Ok(pretty(&serde_json::from_str::<Value>(&self.engine.connectors_json(p)?).map_err(|e| e.to_string())?))
            }
            "set_shape_name" => {
                let p = self.page(a)?;
                let id = a.get("id").map(id_text).unwrap_or_default();
                self.engine.page_op(40, p, 0, &format!("{id}|{}", a.get("name").map(id_text).unwrap_or_default()))?;
                let names: Value = serde_json::from_str(&self.engine.shape_names_json(p)?).map_err(|e| e.to_string())?;
                Ok(pretty(&json!({ "name": names[&id].as_str().unwrap_or("") })))
            }
            "set_alt_text" => {
                let p = self.page(a)?;
                self.engine.page_op(39, p, 0, &format!("{}|{}", a.get("id").map(id_text).unwrap_or_default(), a.get("text").map(id_text).unwrap_or_default()))?;
                Ok("ok".into())
            }
            "set_hyperlinks" => {
                let links = a.get("links").filter(|l| l.is_array()).ok_or("links must be a list")?;
                let p = self.page(a)?;
                let id = a.get("id").map(id_text).unwrap_or_default();
                self.engine.page_op(19, p, 0, &format!("{id}|{links}"))?;
                let now: Vec<Value> = serde_json::from_str(&self.engine.hyperlinks_json(p, &id)?).map_err(|e| e.to_string())?;
                Ok(format!("{} link(s)", now.len()))
            }
            "set_shape_data" => {
                let p = self.page(a)?;
                let id = a.get("id").map(id_text).unwrap_or_default();
                let name = a.get("name").cloned().unwrap_or(Value::Null);
                let label = match a.get("label") {
                    Some(Value::String(s)) if !s.is_empty() => json!(s),
                    _ => name.clone(),
                };
                let row = json!({ "name": name, "label": label, "value": a.get("value").map(id_text).unwrap_or_default(), "prompt": "", "format": "", "type": a.get("type").cloned().filter(|t| !t.is_null()).unwrap_or(json!(0)), "invisible": false });
                self.engine.edit(p, 17, &format!("{id}\n{row}"), 0.0, 0.0, 0.0, 0.0, 0)?;
                Ok("ok".into())
            }
            "set_page_size" => {
                let (w, h) = (num(a, "width")?, num(a, "height")?);
                if w <= 0.0 || h <= 0.0 {
                    return Err("the size must be positive".into());
                }
                let p = self.page(a)?;
                self.engine.page_op(6, p, 0, &format!("{},{}", js_num(w), js_num(h)))?;
                Ok("ok".into())
            }
            "rename_page" => {
                let p = self.page(a)?;
                self.engine.page_op(3, p, 0, &a.get("name").map(id_text).unwrap_or_default())?;
                Ok("ok".into())
            }
            "duplicate_page" => {
                let p = self.page(a)?;
                self.engine.page_op(5, p, 0, "")?;
                Ok(format!("pages: {}", self.engine.page_count().unwrap_or(0)))
            }
            "delete_page" => {
                if self.engine.page_count().unwrap_or(0) < 2 {
                    return Err("the last page cannot be deleted".into());
                }
                let p = self.page(a)?;
                self.engine.page_op(2, p, 0, "")?;
                Ok(format!("pages: {}", self.engine.page_count().unwrap_or(0)))
            }
            "add_layer" => {
                let p = self.page(a)?;
                self.engine.page_op(7, p, 0, &a.get("name").map(id_text).unwrap_or_default())?;
                Ok("ok".into())
            }
            "list_layers" => {
                let p = self.page(a)?;
                let model = self.model();
                let rows: Vec<Value> = model["pages"][p]["layers"].as_array().map_or_else(Vec::new, |l| {
                    l.iter().enumerate().map(|(index, l)| json!({ "index": index, "name": l["name"], "visible": truthy(&l["visible"]), "print": l["print"] != json!(false), "locked": truthy(&l["locked"]) })).collect()
                });
                Ok(pretty(&Value::Array(rows)))
            }
            "set_layer" => {
                let p = self.page(a)?;
                let at = self.layer_index(p, a.get("layer"))?;
                let mut changed = false;
                let tri = |k: &str, changed: &mut bool| match a.get(k) {
                    Some(v) if !v.is_null() => {
                        *changed = true;
                        if truthy(v) { "1" } else { "0" }
                    }
                    _ => "",
                };
                let (visible, print, locked) = (tri("visible", &mut changed), tri("print", &mut changed), tri("locked", &mut changed));
                let name = match a.get("newName") {
                    Some(v) if !v.is_null() => {
                        changed = true;
                        id_text(v)
                    }
                    _ => String::new(),
                };
                if changed {
                    self.engine.page_op(8, p, at, &format!("{name}|{visible}|{print}|{locked}"))?;
                }
                if let Some(color) = a.get("color").filter(|c| !c.is_null()) {
                    self.engine.page_op(10, p, at, &id_text(color))?;
                }
                Ok("ok".into())
            }
            "assign_layer" => {
                let p = self.page(a)?;
                let ids = ids_of(a)?;
                let at = self.layer_index(p, a.get("layer"))?;
                let member = a.get("member") != Some(&json!(false));
                self.engine.edit(p, 16, &ids.join("\n"), at as f64, 0.0, 0.0, 0.0, member as i32)?;
                Ok("ok".into())
            }
            "delete_layer" => {
                let p = self.page(a)?;
                let at = self.layer_index(p, a.get("layer"))?;
                self.engine.page_op(9, p, at, "")?;
                Ok("ok".into())
            }
            "list_themes" => {
                let t: Value = serde_json::from_str(&self.engine.themes_json()?).map_err(|e| e.to_string())?;
                let themes: Vec<Value> = t["themes"].as_array().map_or_else(Vec::new, |l| l.iter().map(|x| json!({ "name": x["name"], "accents": x["accents"], "fonts": x["fonts"] })).collect());
                Ok(pretty(&json!({ "current": t["current"], "variant": t["variant"], "themes": themes })))
            }
            "apply_theme" => {
                let name = a.get("name").map(id_text).unwrap_or_default();
                if a.get("page").is_none() {
                    self.engine.page_op(30, 0, 0, &name)?;
                } else {
                    let p = self.page(a)?;
                    self.engine.page_op(32, p, 0, &name)?;
                }
                let t: Value = serde_json::from_str(&self.engine.themes_json()?).map_err(|e| e.to_string())?;
                Ok(format!("theme {}", if t["current"].is_null() { "null".to_string() } else { id_text(&t["current"]) }))
            }
            "open_stencil" => {
                let st = match a.get("path").filter(|p| truthy(p)) {
                    Some(path) => {
                        let bytes = std::fs::read(self.inside(Some(path))?).map_err(|e| e.to_string())?;
                        self.engine.stencil_open(bytes)?
                    }
                    None => self.engine.stencil_builtin()?,
                };
                let st: Value = serde_json::from_str(&st).map_err(|e| e.to_string())?;
                let masters: Vec<Value> = st["masters"].as_array().map_or_else(Vec::new, |l| l.iter().map(|m| json!({ "id": m["id"], "name": m["name"] })).collect());
                let mut answer = json!({ "stencil": st["index"], "masters": masters });
                if st["converted"].is_string() {
                    answer["converted"] = st["converted"].clone();
                }
                Ok(pretty(&answer))
            }
            "save_to_stencil" => {
                // an SVG file instead of shapes of the drawing: no drawing is needed
                let svg = match a.get("svg").filter(|v| !v.is_null()) {
                    Some(shown) => {
                        let file = self.inside(Some(shown))?;
                        let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                        Some((std::fs::read(&file).map_err(|e| e.to_string())?, stem))
                    }
                    None => None,
                };
                let p = if svg.is_some() { 0 } else { self.page(a)? };
                let full = self.inside(a.get("path"))?;
                let ending = full.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).unwrap_or_default();
                if ending != "vssx" && ending != "vssm" {
                    return Err("the file name must end in .vssx".into());
                }
                let ids: Vec<String> = a.get("ids").and_then(Value::as_array).map(|list| list.iter().map(id_text).collect()).unwrap_or_default();
                let name = a.get("name").and_then(Value::as_str).filter(|n| !n.is_empty()).map(str::to_string).or_else(|| svg.as_ref().map(|s| s.1.clone())).unwrap_or_else(|| "Master".to_string());
                let opened = if full.exists() {
                    let bytes = std::fs::read(&full).map_err(|e| e.to_string())?;
                    // an old binary or XML stencil is converted when read; it is never written over
                    if !bytes.is_empty() && !bytes.starts_with(b"PK") {
                        return Err("this stencil is in an old format; give the new .vssx file another name".into());
                    }
                    self.engine.stencil_open(bytes)?
                } else {
                    self.engine.stencil_new()?
                };
                let opened: Value = serde_json::from_str(&opened).map_err(|e| e.to_string())?;
                let index = opened["index"].as_u64().ok_or("no such stencil")? as usize;
                let added = match &svg {
                    Some((bytes, _)) => self.engine.stencil_add_svg(index, bytes, &name),
                    None => self.engine.stencil_add_master(index, p, &ids, &name),
                };
                let added = added.and_then(|added| Ok((added, self.engine.stencil_export(index)?)));
                self.engine.stencil_close(index);
                let (added, bytes) = added?;
                if let Some(dir) = full.parent() {
                    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                }
                craft_atomic::atomic_write(&full, &bytes).map_err(|e| e.to_string())?;
                let added: Value = serde_json::from_str(&added).map_err(|e| e.to_string())?;
                let mut answer = json!({ "saved": a["path"], "master": added["id"], "name": added["name"], "masters": added["masters"].as_array().map_or(0, Vec::len) });
                if added["notes"].as_array().is_some_and(|notes| !notes.is_empty()) {
                    answer["notes"] = added["notes"].clone();
                }
                Ok(pretty(&answer))
            }
            "edit_stencil" => {
                let full = self.inside(a.get("path"))?;
                let ending = full.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).unwrap_or_default();
                if ending != "vssx" && ending != "vssm" {
                    return Err("only a .vssx stencil can be changed".into());
                }
                let what = a.get("change").and_then(Value::as_str).unwrap_or("");
                if !["rename", "delete", "duplicate", "move", "to_drawing", "from_drawing"].contains(&what) {
                    return Err("change must be rename, delete, duplicate, move, to_drawing or from_drawing".into());
                }
                let master = a.get("master").map(id_text).unwrap_or_default();
                // a master edited as a drawing of its own: written out, changed with the drawing tools, read back
                let drawing = match what {
                    "to_drawing" | "from_drawing" => {
                        let file = self.inside(a.get("drawing"))?;
                        if !file.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("vsdx")) {
                            return Err("\"drawing\" is a .vsdx file name".into());
                        }
                        Some(file)
                    }
                    _ => None,
                };
                let arg = match what {
                    "rename" => a.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
                    "move" => a.get("to").and_then(Value::as_u64).ok_or("give the place to move to as \"to\", 0 for the first")?.to_string(),
                    _ => String::new(),
                };
                let read = match (what, &drawing) {
                    ("from_drawing", Some(file)) => Some(std::fs::read(file).map_err(|e| e.to_string())?),
                    _ => None,
                };
                let opened: Value = serde_json::from_str(&self.engine.stencil_open(std::fs::read(&full).map_err(|e| e.to_string())?)?).map_err(|e| e.to_string())?;
                let index = opened["index"].as_u64().ok_or("no such stencil")? as usize;
                if let ("to_drawing", Some(file)) = (what, &drawing) {
                    let bytes = self.engine.stencil_master_drawing(index, &master);
                    self.engine.stencil_close(index);
                    craft_atomic::atomic_write(file, &bytes?).map_err(|e| e.to_string())?;
                    return Ok(format!("Wrote the master as {}. Open it, change it, save it, then call edit_stencil with from_drawing.", file.display()));
                }
                let changed = match &read {
                    Some(bytes) => self.engine.stencil_save_master(index, &master, bytes),
                    None => self.engine.stencil_change(index, what, &master, &arg),
                };
                let changed = changed.and_then(|changed| Ok((changed, self.engine.stencil_export(index)?)));
                self.engine.stencil_close(index);
                let (changed, bytes) = changed?;
                craft_atomic::atomic_write(&full, &bytes).map_err(|e| e.to_string())?;
                Ok(pretty(&serde_json::from_str::<Value>(&changed).map_err(|e| e.to_string())?))
            }
            "drop_master" => {
                let p = self.page(a)?;
                let stencil = a.get("stencil").and_then(Value::as_u64).ok_or("no such stencil")? as usize;
                let master = a.get("master").map(id_text).unwrap_or_default();
                let id = self.engine.stencil_drop(p, stencil, &master, num(a, "x")?, num(a, "y")?)?;
                Ok(pretty(&json!({ "id": id })))
            }
            "insert_picture" => {
                let p = self.page(a)?;
                let bytes = std::fs::read(self.inside(a.get("path"))?).map_err(|e| e.to_string())?;
                let (x0, y0, x1, y1) = (num(a, "x0")?, num(a, "y0")?, num(a, "x1")?, num(a, "y1")?);
                let id = match a.get("as").and_then(Value::as_str) {
                    Some("shapes") => self.engine.insert_svg_shapes(p, &bytes, x0, y0, x1, y1)?,
                    None | Some("picture") => self.engine.insert_picture(p, &bytes, x0, y0, x1, y1)?,
                    Some(other) => return Err(format!("\"as\" is picture or shapes, not {other}")),
                };
                let mut answer = json!({ "id": id });
                if let Some(notice) = self.engine.take_picture_notice() {
                    answer["notes"] = json!(notice);
                }
                Ok(pretty(&answer))
            }
            "check_diagram" => {
                let all = a.get("allPages").is_some_and(truthy);
                let count = self.engine.page_count().unwrap_or(0);
                let pages: Vec<usize> = if all { (0..count).collect() } else { vec![self.page(a)?] };
                let model = self.model();
                let alt = a.get("altText").is_some_and(truthy);
                let mut issues = Vec::new();
                for &p in &pages {
                    let size: Value = serde_json::from_str(&self.engine.page_size_json(p)?).map_err(|e| e.to_string())?;
                    let size = size["w"].as_f64().zip(size["h"].as_f64());
                    for mut i in layoutcraft_engine::check::check_page(&model, p, size, alt) {
                        i.page = Some(p);
                        issues.push(i);
                    }
                }
                if let Some(csv) = a.get("csv").filter(|c| !c.is_null()) {
                    let names: Vec<String> = model["pages"].as_array().map_or_else(Vec::new, |l| l.iter().enumerate().map(|(k, q)| q["name"].as_str().filter(|n| !n.is_empty()).map_or_else(|| format!("Page-{}", k + 1), str::to_string)).collect());
                    let text = format!("\u{feff}{}", layoutcraft_engine::check::issues_to_csv(&issues, &names));
                    std::fs::write(self.inside(Some(csv))?, text).map_err(|e| e.to_string())?;
                }
                let rows: Vec<Value> = issues
                    .iter()
                    .map(|i| {
                        let mut o = serde_json::Map::new();
                        o.insert("kind".into(), json!(i.kind));
                        o.insert("id".into(), json!(i.id));
                        o.insert("message".into(), json!(i.message));
                        if let Some(f) = &i.fix {
                            o.insert("fix".into(), json!(f));
                        }
                        if all {
                            o.insert("page".into(), json!(i.page));
                        }
                        Value::Object(o)
                    })
                    .collect();
                Ok(pretty(&Value::Array(rows)))
            }
            "compare_files" => {
                let load = |p: Option<&Value>| -> Result<Engine, String> {
                    let full = self.inside(p)?;
                    let bytes = std::fs::read(&full).map_err(|e| e.to_string())?;
                    let mut e = Engine::new();
                    match full.extension().and_then(|x| x.to_str()).map(str::to_ascii_lowercase).as_deref() {
                        Some("drawio") => {
                            e.new_blank(11.0, 8.5, false, "Page-1")?;
                            e.import_drawio(&bytes)?;
                        }
                        Some("excalidraw") => {
                            e.new_blank(11.0, 8.5, false, "Page-1")?;
                            e.import_excalidraw(&String::from_utf8_lossy(&bytes))?;
                        }
                        Some("dxf") => {
                            e.import_dxf(&bytes)?;
                        }
                        Some("json") => {
                            e.open_model_json(&bytes)?;
                        }
                        _ => e.open(bytes)?,
                    }
                    Ok(e)
                };
                let (new, old) = (load(a.get("file"))?, load(a.get("other"))?);
                let diffs = new.compare_with(&old)?;
                if let Some(csv) = a.get("csv").filter(|c| !c.is_null()) {
                    std::fs::write(self.inside(Some(csv))?, format!("\u{feff}{}", layoutcraft_engine::compare::diffs_to_csv(&diffs))).map_err(|e| e.to_string())?;
                }
                let rows: Vec<Value> = diffs.iter().map(|d| json!({ "page": d.page, "pageName": d.page_name, "kind": d.kind, "what": d.what, "id": d.id, "label": d.label, "detail": d.detail })).collect();
                Ok(pretty(&Value::Array(rows)))
            }
            "open_and_repair" => {
                let full = self.inside(a.get("path"))?;
                let bytes = std::fs::read(&full).map_err(|e| e.to_string())?;
                let extension = full.extension().and_then(|x| x.to_str()).map(str::to_ascii_lowercase);
                let report: Value = serde_json::from_str(&self.engine.open_repaired(bytes, extension.as_deref())?).map_err(|e| e.to_string())?;
                Ok(pretty(&report))
            }
            "import_dot" => {
                let text = match (a.get("text").and_then(Value::as_str), a.get("path")) {
                    (Some(text), None) => text.to_string(),
                    (None, Some(path)) => std::fs::read_to_string(self.inside(Some(path))?).map_err(|e| format!("could not read the text: {e}"))?,
                    _ => return Err("give the graph as either `text` or `path`".into()),
                };
                let name = a.get("name").and_then(Value::as_str).filter(|n| !n.trim().is_empty()).unwrap_or("Graph");
                Ok(pretty(&self.engine.import_dot(&text, name)?.to_json()))
            }
            "import_graphml" => {
                let text = match (a.get("text").and_then(Value::as_str), a.get("path")) {
                    (Some(text), None) => text.to_string(),
                    (None, Some(path)) => std::fs::read_to_string(self.inside(Some(path))?).map_err(|e| format!("could not read the text: {e}"))?,
                    _ => return Err("give the graph as either `text` or `path`".into()),
                };
                let name = a.get("name").and_then(Value::as_str).filter(|n| !n.trim().is_empty()).unwrap_or("Graph");
                Ok(pretty(&self.engine.import_graphml(&text, name)?.to_json()))
            }
            "import_bpmn" => {
                let full = self.inside(a.get("path"))?;
                let extension = full.extension().and_then(|x| x.to_str()).map(str::to_ascii_lowercase);
                if !extension.as_deref().is_some_and(|x| x == "bpmn" || x == "bpm" || x == "xpdl") {
                    return Err("give a .bpmn, .bpm or .xpdl file".into());
                }
                let bytes = std::fs::read(&full).map_err(|e| format!("could not read the file: {e}"))?;
                let fallback = if extension.as_deref() == Some("xpdl") { "XPDL" } else { "BPMN" };
                let stem = full.file_stem().and_then(|x| x.to_str()).unwrap_or(fallback);
                let name = a.get("name").and_then(Value::as_str).filter(|n| !n.trim().is_empty()).unwrap_or(stem);
                if extension.as_deref() == Some("xpdl") {
                    return Ok(pretty(&self.engine.import_xpdl(&bytes, name)?.to_json()));
                }
                // files the drawing imports are read beside or below it (the engine refuses any other location), so below the root too
                let folder = full.parent().map(Path::to_path_buf).unwrap_or_default();
                let mut load = |location: &str| std::fs::read(folder.join(location)).map_err(|e| e.to_string());
                Ok(pretty(&self.engine.import_bpmn_linked(&bytes, name, &mut load)?.to_json()))
            }
            "check_bpmn" => {
                let issues = self.engine.check_bpmn(self.page(a)?)?;
                Ok(pretty(&Value::Array(issues.iter().map(|i| i.to_json()).collect())))
            }
            "simulate_page" => {
                let p = self.page(a)?;
                let level = match a.get("level") {
                    None | Some(Value::Null) => SimulationLevel::Validation,
                    Some(Value::String(text)) if text == "validation" => SimulationLevel::Validation,
                    Some(Value::String(text)) if text == "time" => SimulationLevel::Time,
                    Some(Value::String(text)) if text == "resources" => SimulationLevel::Resources,
                    Some(Value::String(text)) if text == "calendars" => SimulationLevel::Calendars,
                    Some(other) => return Err(format!("level must be \"validation\", \"time\", \"resources\" or \"calendars\", not {other}")),
                };
                let mut options = match level {
                    SimulationLevel::Validation => SimulationOptions::validation(),
                    SimulationLevel::Time => SimulationOptions::time(),
                    SimulationLevel::Resources => SimulationOptions::resources(),
                    SimulationLevel::Calendars => SimulationOptions::calendars(),
                };
                if let Some(given) = a.get("seed").filter(|v| !v.is_null()) {
                    options.seed = given.as_u64().ok_or("seed must be a whole number, 0 or more")?;
                }
                if let Some(given) = a.get("maxSteps").filter(|v| !v.is_null()) {
                    options.max_steps = given.as_u64().filter(|n| *n > 0).ok_or("maxSteps must be a whole number, 1 or more")?;
                }
                if let Some(given) = a.get("maxTokens").filter(|v| !v.is_null()) {
                    options.max_tokens = given.as_u64().filter(|n| *n > 0).ok_or("maxTokens must be a whole number, 1 or more")?;
                }
                if let Some(given) = a.get("maxTime").filter(|v| !v.is_null()) {
                    options.max_time = given.as_f64().filter(|value| value.is_finite() && *value > 0.0).ok_or("maxTime must be a number greater than 0")?;
                }
                let scenario = match a.get("scenario") {
                    None | Some(Value::Null) => None,
                    Some(Value::String(text)) if text.trim().is_empty() => None,
                    Some(Value::String(text)) => Some(text.trim().to_string()),
                    Some(other) => return Err(format!("scenario must be a scenario id or name, not {other}")),
                };
                let replications = match a.get("replications").filter(|value| !value.is_null()) {
                    None => None,
                    Some(given) => Some(given.as_u64().filter(|count| *count >= 1 && *count <= 10_000).ok_or("replications must be a whole number from 1 to 10000")?),
                };
                if let Some(scenario) = scenario {
                    let multi = self.engine.simulate_scenario(p, &scenario, &options, replications)?;
                    if let Some(error) = multi.error() {
                        let shape = error.shape.as_deref().map(|shape| format!(" [shape {shape}]")).unwrap_or_default();
                        return Err(format!("{}: {}{shape}", error.rule, error.message));
                    }
                    return Ok(pretty(&multi.to_json()));
                }
                if let Some(count) = replications.filter(|count| *count > 1) {
                    let multi = self.engine.simulate_page_replications(p, &options, count)?;
                    if let Some(error) = multi.error() {
                        let shape = error.shape.as_deref().map(|shape| format!(" [shape {shape}]")).unwrap_or_default();
                        return Err(format!("{}: {}{shape}", error.rule, error.message));
                    }
                    return Ok(pretty(&multi.to_json()));
                }
                let run = self.engine.simulate_page(p, &options)?;
                if let Some(error) = run.error() {
                    let shape = error.shape.as_deref().map(|shape| format!(" [shape {shape}]")).unwrap_or_default();
                    return Err(format!("{}: {}{shape}", error.rule, error.message));
                }
                Ok(pretty(&run.to_json()))
            }
            "get_bpmn_docs" => {
                let p = self.page(a)?;
                let page = self.engine.bpmn_docs_page(p)?;
                Ok(pretty(&serde_json::from_str::<Value>(&serde_json::to_string(&page).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?))
            }
            "set_bpmn_documentation" => {
                let p = self.page(a)?;
                let text = a.get("text").and_then(Value::as_str).ok_or("text is required (it may be empty to clear the documentation)")?;
                let format = a.get("format").and_then(Value::as_str).unwrap_or("plain");
                if let Some(shape) = a.get("shape").and_then(Value::as_str).filter(|shape| !shape.is_empty()) {
                    self.engine.set_bpmn_element_documentation(p, shape, text, format)?;
                } else if let Some(process) = a.get("process").filter(|value| !value.is_null()) {
                    let process_id = match process {
                        Value::String(id) if !id.is_empty() && id != "*" => Some(id.as_str()),
                        Value::String(_) | Value::Bool(_) => None,
                        other => return Err(format!("process must be a process id or true (the first process), not {other}")),
                    };
                    self.engine.set_bpmn_process_documentation(p, process_id, text, format)?;
                } else {
                    return Err("give shape (an element) or process (a process id, or true for the first process)".into());
                }
                Ok("ok".into())
            }
            "define_bpmn_attribute" => {
                let mut spec = serde_json::Map::new();
                for key in ["id", "name", "description", "type", "options", "min", "max", "columns", "appliesTo"] {
                    if let Some(value) = a.get(key).filter(|value| !value.is_null()) {
                        spec.insert(key.to_string(), value.clone());
                    }
                }
                if spec.is_empty() {
                    return Err("give the attribute definition (name, type, appliesTo and the type's options, min, max or columns)".into());
                }
                let stored = self.engine.define_bpmn_attribute(&Value::Object(spec))?;
                let value: Value = serde_json::from_str(&stored).map_err(|e| e.to_string())?;
                Ok(pretty(&value))
            }
            "delete_bpmn_attribute" => {
                let key = required_text(a, "attribute")?;
                let removed = self.engine.remove_bpmn_attribute(&key)?;
                Ok(format!("removed {removed}"))
            }
            "move_bpmn_attribute" => {
                let key = required_text(a, "attribute")?;
                let delta = a.get("delta").and_then(Value::as_i64).filter(|delta| (i64::from(i32::MIN)..=i64::from(i32::MAX)).contains(delta)).ok_or("delta must be a whole number")?;
                self.engine.move_bpmn_attribute(&key, delta as i32)?;
                Ok("ok".into())
            }
            "set_bpmn_attribute_value" => {
                let p = self.page(a)?;
                let shape = required_text(a, "shape")?;
                let attribute = required_text(a, "attribute")?;
                let value = a.get("value").cloned().unwrap_or(Value::Null);
                self.engine.set_bpmn_attribute_value(p, &shape, &attribute, &value)?;
                Ok("ok".into())
            }
            "get_bpmn_properties" => {
                let p = self.page(a)?;
                let shape = required_text(a, "shape")?;
                Ok(pretty(&self.engine.get_bpmn_properties(p, &shape)?))
            }
            "set_bpmn_properties" => {
                let p = self.page(a)?;
                let shape = required_text(a, "shape")?;
                let properties = a.get("properties").filter(|value| value.is_object()).ok_or("properties is required and must be an object of BPMN property names and values")?;
                Ok(pretty(&self.engine.set_bpmn_properties(p, &shape, properties)?))
            }
            "transform_bpmn_element" => {
                let p = self.page(a)?;
                let shape = required_text(a, "shape")?;
                let action = required_text(a, "action")?;
                let value = match a.get("value") {
                    None | Some(Value::Null) => "",
                    Some(Value::String(text)) => text.as_str(),
                    Some(Value::Bool(true)) => "true",
                    Some(Value::Bool(false)) => "false",
                    Some(other) => return Err(format!("value must be a string (or true/false for the to* actions), not {other}")),
                };
                Ok(pretty(&self.engine.transform_bpmn_element(p, &shape, &action, value)?))
            }
            "get_bpmn_performers" => {
                let p = self.page(a)?;
                let page = self.engine.bpmn_performers_page(p)?;
                let value = serde_json::from_str::<Value>(&serde_json::to_string(&page).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
                Ok(pretty(&value))
            }
            "get_bpmn_calendars" => {
                let page = self.engine.bpmn_calendars_page();
                let value = serde_json::from_str::<Value>(&serde_json::to_string(&page).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
                Ok(pretty(&value))
            }
            "get_bpmn_scenarios" => {
                let page = self.engine.bpmn_scenarios_page();
                let value = serde_json::from_str::<Value>(&serde_json::to_string(&page).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
                Ok(pretty(&value))
            }
            "define_bpmn_scenario" => {
                let mut spec = serde_json::Map::new();
                for key in ["id", "name", "description", "level", "seed", "replications", "overrides"] {
                    if let Some(value) = a.get(key).filter(|value| !value.is_null()) {
                        spec.insert(key.to_string(), value.clone());
                    }
                }
                if spec.is_empty() {
                    return Err("give the scenario definition (name and optional description, level, seed, replications or overrides)".into());
                }
                let stored = self.engine.define_bpmn_scenario(&Value::Object(spec))?;
                let value: Value = serde_json::from_str(&stored).map_err(|e| e.to_string())?;
                Ok(pretty(&value))
            }
            "duplicate_bpmn_scenario" => {
                let key = required_text(a, "scenario")?;
                let name = match a.get("name") {
                    None | Some(Value::Null) => None,
                    Some(Value::String(text)) => Some(text.as_str()),
                    Some(other) => return Err(format!("name must be text, not {other}")),
                };
                let stored = self.engine.duplicate_bpmn_scenario(&key, name)?;
                let value: Value = serde_json::from_str(&stored).map_err(|e| e.to_string())?;
                Ok(pretty(&value))
            }
            "delete_bpmn_scenario" => {
                let key = required_text(a, "scenario")?;
                let removed = self.engine.remove_bpmn_scenario(&key)?;
                Ok(format!("removed {removed}"))
            }
            "define_bpmn_calendar" => {
                let mut spec = serde_json::Map::new();
                for key in ["id", "name", "description", "availability"] {
                    if let Some(value) = a.get(key).filter(|value| !value.is_null()) {
                        spec.insert(key.to_string(), value.clone());
                    }
                }
                if spec.is_empty() {
                    return Err("give the calendar definition (name and availability, optional id or description)".into());
                }
                let stored = self.engine.define_bpmn_calendar(&Value::Object(spec))?;
                let value: Value = serde_json::from_str(&stored).map_err(|e| e.to_string())?;
                Ok(pretty(&value))
            }
            "delete_bpmn_calendar" => {
                let key = required_text(a, "calendar")?;
                let removed = self.engine.remove_bpmn_calendar(&key)?;
                Ok(format!("removed {removed}"))
            }
            "set_bpmn_default_calendar" => {
                let key = a.get("calendar").and_then(Value::as_str).ok_or("calendar must be a calendar id or name (an empty string clears the default)")?;
                self.engine.set_bpmn_default_calendar(key)?;
                Ok("ok".into())
            }
            "define_bpmn_performer" => {
                let mut spec = serde_json::Map::new();
                for key in [
                    "id",
                    "name",
                    "kind",
                    "description",
                    "resourceCount",
                    "resourceFixedCost",
                    "resourceHourlyCost",
                    "calendar",
                ] {
                    if let Some(value) = a.get(key).filter(|value| !value.is_null()) {
                        spec.insert(key.to_string(), value.clone());
                    }
                }
                if spec.is_empty() {
                    return Err("give the performer definition (name, kind and optional id, description, resource settings or calendar)".into());
                }
                let stored = self.engine.define_bpmn_performer(&Value::Object(spec))?;
                let value: Value = serde_json::from_str(&stored).map_err(|e| e.to_string())?;
                Ok(pretty(&value))
            }
            "delete_bpmn_performer" => {
                let key = required_text(a, "performer")?;
                let removed = self.engine.remove_bpmn_performer(&key)?;
                Ok(format!("removed {removed}"))
            }
            "move_bpmn_performer" => {
                let key = required_text(a, "performer")?;
                let delta = a.get("delta").and_then(Value::as_i64).filter(|delta| (i64::from(i32::MIN)..=i64::from(i32::MAX)).contains(delta)).ok_or("delta must be a whole number")?;
                self.engine.move_bpmn_performer(&key, delta as i32)?;
                Ok("ok".into())
            }
            "set_bpmn_process_performers" => {
                let p = self.page(a)?;
                let process = a.get("process").and_then(Value::as_str).filter(|process| !process.trim().is_empty());
                let ids = performer_ids(a, "performers")?;
                self.engine.set_bpmn_process_performers(p, process, &ids)?;
                Ok("ok".into())
            }
            "set_bpmn_element_performers" => {
                let p = self.page(a)?;
                let shape = required_text(a, "shape")?;
                let ids = performer_ids(a, "performers")?;
                self.engine.set_bpmn_element_performers(p, &shape, &ids)?;
                Ok("ok".into())
            }
            "export_bpmn_attributes" => {
                let xml = self.engine.export_bpmn_attributes_xml()?;
                match a.get("path").filter(|value| !value.is_null()) {
                    None => Ok(xml),
                    Some(path) => {
                        let full = self.inside(Some(path))?;
                        if let Some(dir) = full.parent() {
                            std::fs::create_dir_all(dir).map_err(|e| format!("could not create the folder for the attributes file: {e}"))?;
                        }
                        std::fs::write(&full, xml.as_bytes()).map_err(|e| format!("could not write the attributes file: {e}"))?;
                        Ok(format!("wrote {} ({} bytes): the extended attribute definitions", a.get("path").and_then(Value::as_str).unwrap_or(""), xml.len()))
                    }
                }
            }
            "import_bpmn_attributes" => {
                let full = self.inside(a.get("path"))?;
                let bytes = std::fs::read(&full).map_err(|e| format!("could not read the attributes file: {e}"))?;
                let append = a.get("append").map(truthy).unwrap_or(true);
                let summary = self.engine.import_bpmn_attributes_xml(&bytes, append)?;
                Ok(pretty(&serde_json::from_str::<Value>(&summary).map_err(|e| e.to_string())?))
            }
            "import_bpsim" => {
                let full = self.inside(a.get("path"))?;
                let extension = full.extension().and_then(|x| x.to_str()).map(str::to_ascii_lowercase);
                if !extension.as_deref().is_some_and(|x| x == "bpsim" || x == "xml") {
                    return Err("give a .bpsim or .xml BPSim file".into());
                }
                let bytes = std::fs::read(&full).map_err(|e| format!("could not read the BPSim file: {e}"))?;
                let summary = self.engine.import_bpsim_xml(self.page(a)?, &bytes)?;
                Ok(pretty(&serde_json::from_str::<Value>(&summary).map_err(|e| e.to_string())?))
            }
            "check_spelling" => {
                let all = a.get("allPages").is_some_and(truthy);
                let p = if all { 0 } else { self.page(a)? };
                let extra: Vec<String> = match a.get("extraWords") {
                    None | Some(Value::Null) => Vec::new(),
                    Some(Value::Array(words)) => words
                        .iter()
                        .map(|word| word.as_str().map(str::to_string).ok_or_else(|| "extraWords must be a list of words".to_string()))
                        .collect::<Result<_, _>>()?,
                    _ => return Err("extraWords must be a list of words".into()),
                };
                let text = if all { self.engine.spellcheck_document_json(&extra)? } else { self.engine.spellcheck_page_json(p, &extra)? };
                let found: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
                Ok(pretty(&found))
            }
            "export_bpmn" => {
                let shown = a.get("path").and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or("an export needs a path")?;
                if !shown.to_ascii_lowercase().ends_with(".bpmn") {
                    return Err("the file must end in .bpmn".into());
                }
                let full = self.inside(Some(&json!(shown)))?;
                let made = self.engine.export_bpmn(self.page(a)?)?;
                if let Some(dir) = full.parent() {
                    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                }
                craft_atomic::atomic_write(&full, made.text.as_bytes()).map_err(|e| e.to_string())?;
                Ok(pretty(&json!({"path": shown, "bytes": made.text.len(), "notes": made.notes})))
            }
            "import_mermaid" => {
                let text = match (a.get("text").and_then(Value::as_str), a.get("path")) {
                    (Some(text), None) => text.to_string(),
                    (None, Some(path)) => std::fs::read_to_string(self.inside(Some(path))?).map_err(|e| format!("could not read the text: {e}"))?,
                    _ => return Err("give the diagram as either `text` or `path`".into()),
                };
                let name = a.get("name").and_then(Value::as_str).filter(|n| !n.trim().is_empty()).unwrap_or("Mermaid");
                Ok(pretty(&self.engine.import_mermaid(&text, name)?.to_json()))
            }
            "import_table" => {
                let text = self.table_text(a)?;
                let spec = layoutcraft_engine::table_import::TableSpec::from_json(&json!({
                    "idColumn": a.get("idColumn"), "labelColumn": a.get("labelColumn"), "parentColumn": a.get("parentColumn"), "hasHeader": a.get("hasHeader"), "delimiter": a.get("delimiter"),
                }).to_string())?;
                let p = if self.engine.page_count().is_some() { self.page(a)? } else { 0 };
                if a.get("preview").is_some_and(truthy) {
                    return Ok(pretty(&self.engine.table_preview_on_page(p, &text, &spec)?.to_json()));
                }
                Ok(pretty(&self.engine.import_table(p, &text, &spec)?.to_json()))
            }
            "link_data" => {
                let text = self.table_text(a)?;
                let table = layoutcraft_engine::table_import::parse_csv(&text, None)?;
                let key = a.get("keyColumn").and_then(Value::as_str).ok_or("keyColumn is the name of the table column that holds the key")?;
                let field = a.get("matchField").and_then(Value::as_str).filter(|f| !f.is_empty());
                let ids = if a.get("ids").is_some() { ids_of(a)? } else { Vec::new() };
                let p = self.page(a)?;
                let report = self.engine.link_data(p, &table, key, field, a.get("overwrite").is_some_and(truthy), &ids)?;
                Ok(pretty(&json!({ "linked": report.linked, "written": report.written, "refreshed": report.refreshed, "keptHandTyped": report.kept, "unmatchedShapes": report.unmatched_shapes, "unmatchedRows": report.unmatched_rows })))
            }
            "validate_package" => {
                let bytes = std::fs::read(self.inside(a.get("path"))?).map_err(|e| e.to_string())?;
                let report: Value = serde_json::from_str(&Engine::validate_package(&bytes)).map_err(|e| e.to_string())?;
                Ok(pretty(&report))
            }
            "inventory" => {
                let all = a.get("allPages").is_some_and(truthy);
                let names: Vec<String> = serde_json::from_str(&self.engine.page_names_json()?).map_err(|e| e.to_string())?;
                let model = self.model();
                let p = if all { 0 } else { self.page(a)? };
                let (rows, data_cols) = layoutcraft_engine::inventory::inventory_data(&model, &names, p, all);
                let columns: Vec<String> = match a.get("columns") {
                    None => ["page", "id", "text"].iter().map(|s| s.to_string()).chain(data_cols.iter().map(|c| c.key.clone())).collect(),
                    Some(list) => list.as_array().map_or_else(Vec::new, |l| l.iter().map(id_text).collect()),
                };
                if let Some(csv) = a.get("csv").filter(|c| !c.is_null()) {
                    std::fs::write(self.inside(Some(csv))?, format!("\u{feff}{}", layoutcraft_engine::inventory::inventory_csv(&model, &names, p, &columns, all))).map_err(|e| e.to_string())?;
                }
                let cols: Vec<Value> = columns.iter().map(|k| json!({ "key": k, "label": layoutcraft_engine::inventory::label(&data_cols, k) })).collect();
                let table: Vec<Value> = rows
                    .iter()
                    .map(|r| Value::Array(columns.iter().map(|k| match k.as_str() { "id" => r.id.clone(), other => json!(layoutcraft_engine::inventory::cell(r, other)) }).collect()))
                    .collect();
                Ok(pretty(&json!({ "columns": cols, "rows": table })))
            }
            "find_shapes" => {
                let query = a.get("query").map(id_text);
                if query.as_deref().is_none_or(str::is_empty) && a.get("dataName").is_none() {
                    return Err("give a query or a dataName".into());
                }
                if a.get("dataValue").is_some() && a.get("dataName").is_none() {
                    return Err("dataValue needs a dataName".into());
                }
                let q = query.unwrap_or_default().to_lowercase();
                let same = |x: &Value, y: &str| js_lower(x) == y.to_lowercase();
                let count = self.engine.page_count().unwrap_or(0);
                let pages: Vec<usize> = if a.get("allPages").is_some_and(truthy) { (0..count).collect() } else { vec![self.page(a)?] };
                let model = self.model();
                let mut out = Vec::new();
                for p in pages {
                    let size: Value = serde_json::from_str(&self.engine.page_size_json(p)?).map_err(|e| e.to_string())?;
                    let names: Value = serde_json::from_str(&self.engine.shape_names_json(p)?).map_err(|e| e.to_string())?;
                    for s in model["pages"][p]["shapes"].as_array().cloned().unwrap_or_default() {
                        let row = shape_row(&s, size["h"].as_f64().unwrap_or(0.0), &names);
                        let data = s["data"].as_array().cloned().unwrap_or_default();
                        let hay = [row["text"].clone(), row["altText"].clone(), row["name"].clone()].into_iter().chain(data.iter().map(|d| d["value"].clone()));
                        let text_hit = q.is_empty() || hay.into_iter().any(|v| js_lower(&v).contains(&q));
                        let data_hit = match a.get("dataName") {
                            None => true,
                            Some(n) => {
                                let n = id_text(n);
                                data.iter().any(|d| same(&d["name"], &n) && a.get("dataValue").is_none_or(|v| same(&d["value"], &id_text(v))))
                            }
                        };
                        if text_hit && data_hit {
                            let mut o = serde_json::Map::new();
                            o.insert("page".into(), json!(p));
                            o.extend(row.as_object().cloned().unwrap_or_default());
                            out.push(Value::Object(o));
                        }
                    }
                }
                Ok(pretty(&Value::Array(out)))
            }
            "add_border" => {
                let styles = layoutcraft_engine::borders::BORDER_STYLES;
                let style = a.get("style").map(id_text).unwrap_or_else(|| "undefined".into());
                if !styles.iter().any(|(n, _)| *n == style) {
                    return Err(format!("unknown border style: {style} (one of {})", styles.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ")));
                }
                let p = self.page(a)?;
                let id = self.engine.apply_border(p, &style, &a.get("title").map(id_text).unwrap_or_default())?;
                Ok(pretty(&json!({ "backgroundPage": id })))
            }
            "remove_border" => {
                let p = self.page(a)?;
                self.engine.remove_border(p)?;
                Ok("ok".into())
            }
            "shape_parts" => {
                let p = self.page(a)?;
                let id = a.get("id").map(id_text).unwrap_or_default();
                let parts: Value = serde_json::from_str(&self.engine.shape_parts_json(p, &id)?).map_err(|e| e.to_string())?;
                Ok(pretty(&json!({ "id": id, "parts": parts })))
            }
            "get_page" => {
                let p = self.page(a)?;
                let size: Value = serde_json::from_str(&self.engine.page_size_json(p)?).map_err(|e| e.to_string())?;
                let names: Vec<String> = serde_json::from_str(&self.engine.page_names_json()?).map_err(|e| e.to_string())?;
                let model = self.model();
                let pg = &model["pages"][p];
                let bg: Value = serde_json::from_str(&self.engine.background_info_json()?).map_err(|e| e.to_string())?;
                let assigned = bg["assigned"][p].clone();
                let background = if truthy(&assigned) {
                    let name = bg["backgrounds"].as_array().and_then(|l| l.iter().find(|b| b["id"] == assigned)).map_or(Value::Null, |b| b["name"].clone());
                    json!({ "id": assigned, "name": name })
                } else {
                    Value::Null
                };
                let layers: Vec<Value> = pg["layers"].as_array().map_or_else(Vec::new, |l| l.iter().map(|l| json!({ "name": l["name"], "visible": l["visible"] != json!(false), "locked": truthy(&l["locked"]) })).collect());
                Ok(pretty(&json!({ "index": p, "name": names[p], "width": size["w"], "height": size["h"], "shapes": pg["shapes"].as_array().map_or(0, Vec::len), "connectors": pg["connectors"].as_array().map_or(0, Vec::len), "layers": layers, "background": background })))
            }
            "apply_quick_style" => {
                let p = self.page(a)?;
                let ids = ids_of(a)?;
                let styles: Value = serde_json::from_str(&self.engine.quick_styles_json()).map_err(|e| e.to_string())?;
                let names: Vec<&str> = styles.as_array().map_or_else(Vec::new, |list| list.iter().filter_map(|s| s["name"].as_str()).collect());
                let want = a.get("style").map(id_text).unwrap_or_default();
                let index = names.iter().position(|n| n.eq_ignore_ascii_case(&want)).ok_or_else(|| format!("unknown quick style: {want} (one of {})", names.join(", ")))?;
                self.engine.apply_quick_style(p, &ids, index)?;
                Ok(format!("applied the {} quick style", names[index]))
            }
            "set_connector_ends" => {
                // the ranges of the BeginArrow / EndArrow and BeginArrowSize / EndArrowSize cells (Visio ShapeSheet reference)
                let mut ends = self.engine.connector_ends();
                for (key, value, max) in [("beginArrow", &mut ends.begin, 45), ("endArrow", &mut ends.end, 45), ("beginSize", &mut ends.begin_size, 6), ("endSize", &mut ends.end_size, 6)] {
                    if let Some(given) = a.get(key).filter(|v| !v.is_null()) {
                        *value = given.as_u64().filter(|n| *n <= max).ok_or_else(|| format!("{key} must be a whole number from 0 to {max}"))? as u32;
                    }
                }
                self.engine.set_connector_ends(ends);
                Ok(pretty(&json!({ "beginArrow": ends.begin, "endArrow": ends.end, "beginSize": ends.begin_size, "endSize": ends.end_size })))
            }
            "set_avoid_shapes" => {
                if let Some(given) = a.get("avoid").filter(|v| !v.is_null()) {
                    let avoid = given.as_bool().ok_or("avoid must be true or false")?;
                    self.engine.set_avoid_shapes(avoid);
                }
                Ok(pretty(&json!({ "avoidShapes": self.engine.avoid_shapes() })))
            }
            "set_connector_route_style" => {
                if let Some(given) = a.get("style").filter(|v| !v.is_null()) {
                    let style = match given.as_str() {
                        Some("right-angle") => ConnectorRouteStyle::RightAngle,
                        Some("straight") => ConnectorRouteStyle::Straight,
                        _ => return Err("style must be right-angle or straight".into()),
                    };
                    self.engine.set_connector_route_style(style);
                }
                let route_style = match self.engine.connector_route_style() {
                    ConnectorRouteStyle::RightAngle => "right-angle",
                    ConnectorRouteStyle::Straight => "straight",
                };
                Ok(pretty(&json!({ "routeStyle": route_style })))
            }
            "reverse_connector" => {
                let p = self.page(a)?;
                let id = a.get("id").map(id_text).ok_or("id is required")?;
                self.engine.reverse_ends(p, &id)?;
                Ok("ok".into())
            }
            "document_properties" => {
                const KEYS: [&str; 8] = ["title", "subject", "creator", "keywords", "description", "category", "manager", "company"];
                let mut props: Value = serde_json::from_str(&self.engine.doc_props_json()?).map_err(|e| e.to_string())?;
                let mut changed = false;
                for key in KEYS {
                    if let Some(given) = a.get(key).filter(|v| !v.is_null()) {
                        props[key] = Value::String(given.as_str().ok_or_else(|| format!("{key} must be text"))?.to_string());
                        changed = true;
                    }
                }
                if changed {
                    self.engine.page_op(11, 0, 0, &props.to_string())?;
                }
                Ok(pretty(&serde_json::from_str::<Value>(&self.engine.doc_props_json()?).map_err(|e| e.to_string())?))
            }
            "set_connector_route" => {
                let p = self.page(a)?;
                let mode = required_text(a, "mode")?;
                let pinned = match mode.as_str() {
                    "keep" => true,
                    "auto" => false,
                    _ => return Err("mode must be \"keep\" or \"auto\"".into()),
                };
                // no ids: every connector of the page
                let ids = if a.get("ids").is_some_and(|v| !v.is_null()) { ids_of(a)? } else { Vec::new() };
                let changed = self.engine.set_connectors_route_pinned(p, &ids, pinned)?;
                Ok(pretty(&json!({ "changed": changed })))
            }
            "move_connector_segment" => {
                let p = self.page(a)?;
                let id = required_text(a, "id")?;
                let segment = a.get("segment").and_then(Value::as_u64).ok_or("segment is required (0 = the first segment of the route)")? as usize;
                let offset = a.get("offset").and_then(Value::as_f64).ok_or("offset is required (inches)")?;
                self.engine.connector_move_segment(p, &id, segment, offset)?;
                Ok("ok".into())
            }
            "insert_container" => {
                let p = self.page(a)?;
                let id = self.engine.insert_container(p, &ids_of(a)?)?;
                Ok(pretty(&json!({ "id": id })))
            }
            "create_list" => {
                let p = self.page(a)?;
                let direction = match a.get("direction").and_then(Value::as_str).unwrap_or("down") {
                    "right" => 0,
                    "left" => 1,
                    "down" => 2,
                    "up" => 3,
                    _ => return Err("direction must be right, left, down or up".into()),
                };
                let id = self.engine.list_create(p, &ids_of(a)?, direction)?;
                Ok(pretty(&json!({ "id": id })))
            }
            "add_list_item" => {
                let p = self.page(a)?;
                let list = required_text(a, "list")?;
                let item = required_text(a, "item")?;
                let index = match a.get("index").filter(|v| !v.is_null()) {
                    None => None,
                    Some(value) => {
                        let number = value.as_u64().ok_or("index must be a whole number of at least 0")?;
                        Some(usize::try_from(number).map_err(|_| "index is too large")?)
                    }
                };
                self.engine.list_add_item(p, &list, &item, index)?;
                Ok(pretty(&json!({ "list": list, "item": item })))
            }
            "create_table" => {
                let p = self.page(a)?;
                let count = |key: &str| a.get(key).and_then(Value::as_u64).filter(|n| *n >= 1).map(|n| n as usize).ok_or_else(|| format!("{key} must be a whole number of at least 1"));
                let texts: Vec<Vec<String>> = a
                    .get("cells")
                    .and_then(Value::as_array)
                    .map(|rows| rows.iter().map(|row| row.as_array().map_or_else(Vec::new, |cells| cells.iter().map(id_text).collect())).collect())
                    .unwrap_or_default();
                let id = self.engine.table_create(
                    p,
                    num(a, "left")?,
                    num(a, "top")?,
                    count("rows")?,
                    count("columns")?,
                    num(a, "cellWidth").unwrap_or(1.5),
                    num(a, "cellHeight").unwrap_or(0.4),
                    a.get("header").and_then(Value::as_bool).unwrap_or(true),
                    &texts,
                )?;
                Ok(pretty(&json!({ "id": id })))
            }
            "set_line_jumps" => {
                let p = self.page(a)?;
                let mut jump = self.engine.line_jump(p)?;
                if let Some(code) = a.get("code") {
                    jump.code = code.as_i64().ok_or("code is a whole number from 0 to 7")? as i32;
                }
                if let Some(style) = a.get("style") {
                    jump.style = style.as_i64().ok_or("style is a whole number from 0 to 8")? as i32;
                }
                if let Some(x) = a.get("factorX") {
                    jump.factor_x = x.as_f64().ok_or("factorX is a number from 0.1 to 10")?;
                }
                if let Some(y) = a.get("factorY") {
                    jump.factor_y = y.as_f64().ok_or("factorY is a number from 0.1 to 10")?;
                }
                if a.get("code").is_some() || a.get("style").is_some() || a.get("factorX").is_some() || a.get("factorY").is_some() {
                    self.engine.set_line_jump(p, &jump)?;
                }
                Ok(pretty(&json!({ "code": jump.code, "style": jump.style, "factorX": jump.factor_x, "factorY": jump.factor_y })))
            }
            "shape_tip" => {
                let p = self.page(a)?;
                let shape = required_text(a, "shape")?;
                if let Some(text) = a.get("text").filter(|v| !v.is_null()) {
                    let text = text.as_str().ok_or("text must be text")?;
                    self.engine.page_op(46, p, 0, &format!("{shape}|{text}"))?;
                }
                let tip = self.engine.shape_tip(p, &shape)?;
                Ok(pretty(&json!({ "shape": shape, "tip": tip })))
            }
            "layout_page" => {
                let p = self.page(a)?;
                let ids = if a.get("ids").is_some() { ids_of(a)? } else { Vec::new() };
                let down = match a.get("direction").and_then(Value::as_str).unwrap_or("down") {
                    "down" => true,
                    "right" => false,
                    _ => return Err("direction must be down or right".into()),
                };
                let spacing = match a.get("spacing").and_then(Value::as_str).unwrap_or("normal") {
                    "tight" => 0,
                    "normal" => 1,
                    "loose" => 2,
                    _ => return Err("spacing must be tight, normal or loose".into()),
                };
                let tree = match a.get("layout").and_then(Value::as_str).unwrap_or("layers") {
                    "layers" => false,
                    "tree" => true,
                    _ => return Err("layout must be layers or tree".into()),
                };
                let root = a.get("root").and_then(Value::as_str).map(str::trim).filter(|root| !root.is_empty());
                if root.is_some() && !tree {
                    return Err("root is only used with layout tree".into());
                }
                let mut parents: Vec<(String, String)> = Vec::new();
                if let Some(given) = a.get("parents").filter(|v| !v.is_null()) {
                    if !tree {
                        return Err("parents is only used with layout tree".into());
                    }
                    for (child, parent) in given.as_object().ok_or("parents is an object of shape id to parent shape id")? {
                        parents.push((child.clone(), parent.as_str().ok_or("each parent is a shape id")?.to_string()));
                    }
                }
                if a.get("preview").and_then(Value::as_bool).unwrap_or(false) {
                    let moves = if tree { self.engine.layout_tree_plan_with(p, &ids, down, spacing, root, &parents)? } else { self.engine.layout_plan(p, &ids, down, spacing)? };
                    let list: Vec<Value> = moves.iter().map(|m| json!({ "id": m.id, "dx": inch(m.dx), "dy": inch(m.dy) })).collect();
                    return Ok(pretty(&json!({ "moves": list, "applied": false })));
                }
                let moved = if tree { self.engine.layout_tree_apply_with(p, &ids, down, spacing, root, &parents)? } else { self.engine.layout_apply(p, &ids, down, spacing)? };
                Ok(pretty(&json!({ "moved": moved, "applied": true })))
            }
            "fit_container" => {
                let p = self.page(a)?;
                self.engine.fit_container(p, &required_text(a, "id")?)?;
                Ok("ok".into())
            }
            "container_settings" => {
                let p = self.page(a)?;
                let id = required_text(a, "id")?;
                self.engine.container_settings(p, &id).ok_or_else(|| format!("shape {id} is not a container"))?;
                let given = |key: &str| a.get(key).filter(|v| !v.is_null());
                let margin = given("margin").map(|v| v.as_f64().filter(|m| (0.0..=5.0).contains(m)).ok_or("margin must be a number of inches from 0 to 5")).transpose()?;
                let grows = given("growAsNeeded").map(|v| v.as_bool().ok_or("growAsNeeded must be true or false")).transpose()?;
                let locked = given("lockMembership").map(|v| v.as_bool().ok_or("lockMembership must be true or false")).transpose()?;
                // the changes of one call are one undo step
                let depth = self.engine.undo_depth();
                let changed = (|| -> Result<(), String> {
                    if let Some(margin) = margin {
                        self.engine.set_container_margin(p, &id, margin)?;
                    }
                    if let Some(grows) = grows {
                        self.engine.set_container_resize(p, &id, grows)?;
                    }
                    if let Some(locked) = locked {
                        self.engine.set_container_lock(p, &id, locked)?;
                    }
                    Ok(())
                })();
                if let Err(error) = changed {
                    while self.engine.undo_depth() > depth && self.engine.undo()? {}
                    return Err(error);
                }
                self.engine.collapse_history(depth);
                let (margin, grows) = self.engine.container_settings(p, &id).ok_or("the container is gone")?;
                let members = self.engine.container_members(p, &id).unwrap_or_default();
                Ok(pretty(&json!({ "margin": margin, "growAsNeeded": grows, "lockMembership": self.engine.container_lock(p, &id).unwrap_or(false), "members": members })))
            }
            "disband_container" => {
                let p = self.page(a)?;
                self.engine.disband_container(p, &required_text(a, "id")?)?;
                Ok("ok".into())
            }
            "list_comments" => Ok(pretty(&serde_json::from_str::<Value>(&self.engine.comments_json()?).map_err(|e| e.to_string())?)),
            "comment_categories" => {
                let add = a.get("add").filter(|value| !value.is_null());
                let rename = a.get("rename").filter(|value| !value.is_null());
                let delete = a.get("delete").filter(|value| !value.is_null());
                let actions = usize::from(add.is_some()) + usize::from(rename.is_some()) + usize::from(delete.is_some());
                if actions > 1 {
                    return Err("give add, rename or delete, one at a time".into());
                }
                if let Some(add) = add {
                    let name = add.as_str().ok_or("add must be a category name")?;
                    self.engine.add_comment_category(name)?;
                } else if let Some(rename) = rename {
                    let object = rename.as_object().ok_or("rename must be {from, to}")?;
                    if object.keys().any(|key| key != "from" && key != "to") {
                        return Err("rename accepts only from and to".into());
                    }
                    let from = object.get("from").and_then(Value::as_str).ok_or("rename needs from and to category names")?;
                    let to = object.get("to").and_then(Value::as_str).ok_or("rename needs from and to category names")?;
                    self.engine.rename_comment_category(from, to)?;
                } else if let Some(delete) = delete {
                    let name = delete.as_str().ok_or("delete must be a category name")?;
                    self.engine.delete_comment_category(name)?;
                }
                Ok(pretty(&serde_json::from_str::<Value>(&self.engine.comment_categories_json()?).map_err(|e| e.to_string())?))
            }
            "add_comment" => {
                let p = self.page(a)?;
                let text = required_text(a, "text")?;
                let author = a.get("author").map(id_text).filter(|t| !t.trim().is_empty()).unwrap_or_else(|| "AI assistant".to_string());
                let initials = a.get("initials").map(id_text).filter(|t| !t.trim().is_empty()).unwrap_or_else(|| author.split_whitespace().filter_map(|w| w.chars().next()).flat_map(char::to_uppercase).collect());
                let shape = a.get("shape").map(id_text).unwrap_or_default();
                if [&shape, &author, &initials].iter().any(|field| field.contains('|')) {
                    return Err("shape, author and initials cannot contain |".into());
                }
                let before = self.comment_ids()?;
                // the text comes last in the engine's operation, so it may contain the separator
                self.engine.page_op(20, p, 0, &format!("{}|{author}|{initials}|{}|{text}", shape.trim(), now()))?;
                let id = self.comment_ids()?.into_iter().find(|id| !before.contains(id)).unwrap_or_default();
                Ok(pretty(&json!({ "id": id })))
            }
            "edit_comment" => {
                let id = required_text(a, "id")?;
                if id.contains('|') {
                    return Err("no comment has that id".into());
                }
                let text = a.get("text").and_then(Value::as_str);
                let author = a.get("author").and_then(Value::as_str).map(str::trim).filter(|name| !name.is_empty());
                let initials = a.get("initials").and_then(Value::as_str).map(str::trim).filter(|value| !value.is_empty());
                if author.is_none() && initials.is_some() {
                    return Err("initials need an author".into());
                }
                let resolved = match a.get("resolved") {
                    None | Some(Value::Null) => None,
                    Some(value) => Some(value.as_bool().ok_or("resolved must be true or false")?),
                };
                let category: Option<Option<String>> = match a.get("category") {
                    None => None,
                    Some(Value::Null) => Some(None),
                    Some(Value::String(text)) => {
                        let trimmed = text.trim();
                        Some((!trimmed.is_empty()).then(|| trimmed.to_string()))
                    }
                    Some(_) => return Err("category must be text or null".into()),
                };
                if text.is_none() && author.is_none() && resolved.is_none() && category.is_none() {
                    return Err("give text, author, resolved or category to change a comment".into());
                }
                let pair: Option<(String, String)> = author.map(|name| {
                    let derived = initials.map(str::to_string).unwrap_or_else(|| name.split_whitespace().filter_map(|word| word.chars().next()).flat_map(char::to_uppercase).collect());
                    (name.to_string(), derived)
                });
                if pair.as_ref().is_some_and(|(name, init)| name.contains('|') || init.contains('|')) {
                    return Err("author and initials cannot contain |".into());
                }
                self.engine.edit_comment_with_category(&id, text, pair.as_ref().map(|(name, init)| (name.as_str(), init.as_str())), resolved, category.as_ref().map(|category| category.as_deref()), &now())?;
                Ok("ok".into())
            }
            "review_begin" => {
                self.engine.review_begin()?;
                Ok("review started: the drawing as it is now is Before".into())
            }
            "review_changes" => {
                if let (Some(page), Some(shown)) = (a.get("page"), a.get("path").and_then(Value::as_str).filter(|s| !s.is_empty())) {
                    let page = page.as_u64().ok_or("page must be a page number")? as usize;
                    let svg = self.engine.review_before_svg(page)?;
                    let full = self.inside(Some(&json!(shown)))?;
                    if let Some(dir) = full.parent() {
                        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                    }
                    craft_atomic::atomic_write(&full, svg.as_bytes()).map_err(|e| e.to_string())?;
                    return Ok(format!("wrote the Before picture of page {page} to {shown}"));
                }
                Ok(pretty(&self.engine.review_changes()?.to_json()))
            }
            "review_accept" => match a.get("keep").filter(|v| !v.is_null()) {
                None => {
                    let made = self.engine.review_accept()?;
                    Ok(format!("kept {made} edit(s) as one undo step"))
                }
                Some(value) => {
                    let list = value.as_array().ok_or("keep must be an array of difference numbers from review_changes")?;
                    let mut keep = Vec::with_capacity(list.len());
                    for item in list {
                        let index = item.as_u64().ok_or("keep must be an array of difference numbers from review_changes")?;
                        let index = usize::try_from(index).map_err(|_| "keep holds a difference number that is too large")?;
                        keep.push(index);
                    }
                    let total = self.engine.review_changes()?.diffs.len();
                    let kept = self.engine.review_accept_partial(&keep)?;
                    Ok(format!("kept {kept} of {total} difference(s); one undo brings the whole batch back"))
                }
            },
            "review_reject" => {
                let made = self.engine.review_reject()?;
                Ok(format!("rejected {made} edit(s); one undo brings them back"))
            }
            "list_callouts" => {
                let p = self.page(a)?;
                Ok(pretty(&serde_json::from_str::<Value>(&self.engine.callouts_json(p)?).map_err(|e| e.to_string())?))
            }
            "add_callout" => {
                let p = self.page(a)?;
                let target = required_text(a, "target")?;
                let outline = a.get("shape").map(|value| value.as_str().ok_or("shape is rounded, box or oval")).transpose()?.unwrap_or("rounded");
                let id = self.engine.callout_add_outlined(p, &target, &required_text(a, "text")?, num(a, "width").unwrap_or(1.5), num(a, "height").unwrap_or(0.5), outline)?;
                Ok(pretty(&json!({ "id": id })))
            }
            "attach_callout" => {
                let p = self.page(a)?;
                self.engine.callout_attach(p, required_text(a, "callout")?.trim(), required_text(a, "target")?.trim())?;
                Ok("ok".into())
            }
            "detach_callout" => {
                let p = self.page(a)?;
                self.engine.callout_detach(p, required_text(a, "callout")?.trim())?;
                Ok("ok".into())
            }
            "reply_comment" => {
                let parent = required_text(a, "id")?;
                let text = required_text(a, "text")?;
                let author = a.get("author").map(id_text).filter(|t| !t.trim().is_empty()).unwrap_or_else(|| "AI assistant".to_string());
                let initials = a.get("initials").map(id_text).filter(|t| !t.trim().is_empty()).unwrap_or_else(|| author.split_whitespace().filter_map(|w| w.chars().next()).collect::<String>().to_uppercase());
                if [&parent, &author, &initials].iter().any(|field| field.contains('|')) {
                    return Err("id, author and initials cannot contain |".into());
                }
                let before = self.comment_ids()?;
                self.engine.page_op(47, 0, 0, &format!("{}|{author}|{initials}|{}|{text}", parent.trim(), now()))?;
                let id = self.comment_ids()?.into_iter().find(|id| !before.contains(id)).unwrap_or_default();
                Ok(pretty(&json!({ "id": id })))
            }
            "delete_comment" => {
                self.engine.page_op(22, 0, 0, &required_text(a, "id")?)?;
                Ok("ok".into())
            }
            "list_guides" => {
                let p = self.page(a)?;
                Ok(pretty(&serde_json::from_str::<Value>(&self.engine.guides_json(p)?).map_err(|e| e.to_string())?))
            }
            "add_guide" => {
                let p = self.page(a)?;
                let at = num(a, "at")?;
                let vertical = a.get("vertical").and_then(Value::as_bool).unwrap_or(true);
                let before = self.guide_ids(p)?;
                self.engine.page_op(16, p, usize::from(vertical), &at.to_string())?;
                let id = self.guide_ids(p)?.into_iter().find(|id| !before.contains(id)).unwrap_or_default();
                Ok(pretty(&json!({ "id": id })))
            }
            "move_guide" => {
                let p = self.page(a)?;
                let id = required_text(a, "id")?;
                if id.contains('|') {
                    return Err("no guide has that id".into());
                }
                self.engine.page_op(17, p, 0, &format!("{id}|{}", num(a, "at")?))?;
                Ok("ok".into())
            }
            "delete_guide" => {
                let p = self.page(a)?;
                self.engine.page_op(18, p, 0, &required_text(a, "id")?)?;
                Ok("ok".into())
            }
            "change_shape" => {
                let p = self.page(a)?;
                let (id, master) = (required_text(a, "id")?, required_text(a, "master")?);
                if id.contains('|') || master.contains('|') {
                    return Err("no shape or master has that id".into());
                }
                // the engine's stencil number: below 0 = a master of the drawing itself
                let stencil = match a.get("stencil").filter(|v| !v.is_null()) {
                    Some(v) => v.as_u64().and_then(|n| i32::try_from(n).ok()).ok_or("stencil must be the number of an open stencil")?,
                    None => -1,
                };
                let new_id = self.engine.replace_shape(p, stencil, &format!("{id}|{master}"))?;
                Ok(pretty(&json!({ "id": new_id })))
            }
            "tidy_spacing" => {
                let p = self.page(a)?;
                let moved = self.engine.tidy(p, &ids_of(a)?)?;
                Ok(pretty(&json!({ "moved": moved })))
            }
            "move_text_block" => {
                let p = self.page(a)?;
                let id = required_text(a, "id")?;
                if id.contains('|') {
                    return Err("no shape has that id".into());
                }
                self.engine.page_op(41, p, 0, &format!("{id}|{}|{}", num(a, "dx")?, num(a, "dy")?))?;
                Ok("ok".into())
            }
            "undo" => Ok(if self.engine.undo()? { "undone" } else { "nothing to undo" }.into()),
            "redo" => Ok(if self.engine.redo()? { "redone" } else { "nothing to redo" }.into()),
            _ if self.tool_exists(name) => Err(format!("the tool {name} is not in the native server yet")),
            _ => Err(format!("unknown tool {name}")),
        }
    }

    fn layer_index(&self, p: usize, name: Option<&Value>) -> Result<usize, String> {
        let model = self.model();
        let layers = model["pages"][p]["layers"].as_array().cloned().unwrap_or_default();
        let want = name.map(id_text).unwrap_or_else(|| "undefined".into());
        layers.iter().position(|l| l["name"].as_str() == Some(want.as_str())).ok_or_else(|| {
            let have: Vec<&str> = layers.iter().filter_map(|l| l["name"].as_str()).collect();
            format!("no layer named {want} (layers: {})", if have.is_empty() { "none".to_string() } else { have.join(", ") })
        })
    }

    fn comment_ids(&self) -> Result<Vec<String>, String> {
        let list: Value = serde_json::from_str(&self.engine.comments_json()?).map_err(|e| e.to_string())?;
        Ok(list.as_array().map_or_else(Vec::new, |l| l.iter().map(|c| id_text(&c["id"])).collect()))
    }

    fn guide_ids(&self, p: usize) -> Result<Vec<String>, String> {
        let list: Value = serde_json::from_str(&self.engine.guides_json(p)?).map_err(|e| e.to_string())?;
        Ok(list.as_array().map_or_else(Vec::new, |l| l.iter().map(|g| id_text(&g["id"])).collect()))
    }

    fn tool_exists(&self, name: &str) -> bool {
        let list: Value = serde_json::from_str(TOOLS_LIST).unwrap_or(Value::Null);
        list["tools"].as_array().is_some_and(|t| t.iter().any(|x| x["name"] == name))
    }
}

fn shape_row(s: &Value, page_h: f64, names: &Value) -> Value {
    let f = |k: &str| s[k].as_f64().unwrap_or(0.0);
    let id = match &s["visioId"] {
        Value::String(t) => t.clone(),
        other => other.to_string(),
    };
    let rot = f("rot");
    let rotation = if rot != 0.0 { (-rot * 1e6).round() / 1e6 } else { 0.0 };
    json!({
        "id": id, "type": s["type"], "x": inch(f("x")), "y": inch(page_h * PX_PER_INCH - f("y") - f("h")), "w": inch(f("w")), "h": inch(f("h")),
        "rotation": rotation, "text": s["label"].as_str().unwrap_or(""), "name": names[&id].as_str().unwrap_or(""), "altText": s["altText"].as_str().unwrap_or(""),
        "fill": s["fill"], "line": s["stroke"],
    })
}


/// Run the server on this process's stdin and stdout until stdin closes: one JSON-RPC 2.0 message per line in, the answers one per line out.
/// `layoutcraft-mcp --root <folder>` and `layoutcraft-app --mcp --root <folder>` both call this.
pub fn serve_stdio(root: std::path::PathBuf) {
    use std::io::{BufRead, Write};
    let mut server = Server::new(root);
    let stdout = std::io::stdout();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let mut out = stdout.lock();
        for answer in server.handle_line(&line) {
            let _ = writeln!(out, "{answer}");
        }
        let _ = out.flush();
    }
}

/// The folder after `--root` in `args` (the current folder without it).
pub fn root_from_args(args: &[String]) -> std::path::PathBuf {
    std::path::PathBuf::from(args.iter().position(|a| a == "--root").and_then(|i| args.get(i + 1)).cloned().unwrap_or_else(|| ".".to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_list_is_the_checked_in_one() {
        let mut s = Server::new(std::env::temp_dir());
        let got = s.handle(&json!({"jsonrpc":"2.0","id":1,"method":"tools/list"})).unwrap()["result"].clone();
        let want: Value = serde_json::from_str(TOOLS_LIST).unwrap();
        assert_eq!(got, want);
        assert_eq!(want["tools"].as_array().unwrap().len(), 144);
        for tool in want["tools"].as_array().unwrap() {
            assert!(tool["inputSchema"]["properties"]["expectedRevision"]["type"] == "string", "{} accepts expectedRevision", tool["name"]);
        }
    }

    fn call(s: &mut Server, name: &str, args: Value) -> (bool, String) {
        let r = s.handle(&json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":args}})).unwrap()["result"].clone();
        (r["isError"] == json!(true), r["content"][0]["text"].as_str().unwrap_or("").to_string())
    }

    fn revision(s: &mut Server) -> String {
        let (err, text) = call(s, "document_revision", json!({}));
        assert!(!err, "{text}");
        serde_json::from_str::<Value>(&text).unwrap()["revision"].as_str().unwrap().to_string()
    }

    #[test]
    fn the_revision_changes_with_edits_and_expected_revision_refuses_a_stale_call() {
        let mut s = Server::new(std::env::temp_dir());
        assert!(!call(&mut s, "new_drawing", json!({})).0);
        let opened = revision(&mut s);
        assert_eq!(opened.len(), 16, "16 hex digits: {opened}");

        let id = |t: &str| serde_json::from_str::<Value>(t).unwrap()["id"].as_str().unwrap().to_string();
        let (err, shape) = call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":1,"x1":3,"y1":2,"text":"A"}));
        assert!(!err, "{shape}");
        let shape = id(&shape);
        let drawn = revision(&mut s);
        assert_ne!(drawn, opened, "an edit changes the revision");

        // a stale expectedRevision refuses the call before it runs and changes nothing
        let (err, text) = call(&mut s, "set_text", json!({"id": shape, "text": "B", "expectedRevision": opened}));
        assert!(err && text.contains(&drawn) && text.contains("nothing was changed"), "{text}");
        assert!(call(&mut s, "list_shapes", json!({})).1.contains("\"text\": \"A\""), "the refused call changed nothing");
        assert_eq!(revision(&mut s), drawn, "a refused call changes no revision");
        let (err, text) = call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":4,"y0":1,"x1":5,"y1":2,"expectedRevision": "not-a-revision"}));
        assert!(err && text.contains("changed since it was read"), "{text}");
        assert!(call(&mut s, "set_text", json!({"id": shape, "text": "B", "expectedRevision": 7})).0, "expectedRevision must be a string");
        let (err, text) = call(&mut s, "page_picture", json!({"scale":0.5,"expectedRevision": opened}));
        assert!(err && text.contains("changed since it was read"), "page_picture checks expectedRevision too: {text}");

        // the current revision lets the call run, and the call changes it
        let (err, text) = call(&mut s, "set_text", json!({"id": shape, "text": "B", "expectedRevision": drawn}));
        assert!(!err, "{text}");
        let edited = revision(&mut s);
        assert_ne!(edited, drawn, "the accepted edit changed the revision");
        assert!(call(&mut s, "list_shapes", json!({})).1.contains("\"text\": \"B\""));

        // undo returns to the earlier revision; redo returns to the later one
        let (err, text) = call(&mut s, "undo", json!({"expectedRevision": edited}));
        assert!(!err, "{text}");
        assert_eq!(revision(&mut s), drawn, "undo returns to the revision before the edit");
        let (err, text) = call(&mut s, "redo", json!({}));
        assert!(!err, "{text}");
        assert_eq!(revision(&mut s), edited, "redo returns to the edited revision");
    }

    #[test]
    fn a_batch_collects_shapes_text_and_connectors_as_one_undo_step() {
        let mut s = Server::new(std::env::temp_dir());
        let id = |t: &str| serde_json::from_str::<Value>(t).unwrap()["id"].as_str().unwrap().to_string();
        let (err, out) = call(&mut s, "begin_batch", json!({}));
        assert!(!err, "{out}");
        let a = id(&call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":1,"x1":3,"y1":2,"text":"A"})).1);
        let b = id(&call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":5,"y0":1,"x1":7,"y1":2})).1);
        assert!(!call(&mut s, "set_text", json!({"id":b.clone(),"text":"B"})).0);
        let line = id(&call(&mut s, "add_connector", json!({"from":{"id":a.clone()},"to":{"id":b.clone()}})).1);
        // other tools wait until the batch ends
        let (err, text) = call(&mut s, "list_shapes", json!({}));
        assert!(err && text.contains("batch is open"), "{text}");
        let (err, out) = call(&mut s, "end_batch", json!({}));
        assert!(!err, "{out}");
        let summary: Value = serde_json::from_str(&out).unwrap();
        assert_eq!((summary["shapes"].as_u64(), summary["connectors"].as_u64(), summary["operations"].as_u64()), (Some(2), Some(1), Some(5)), "{out}");
        let shapes: Value = serde_json::from_str(&call(&mut s, "list_shapes", json!({})).1).unwrap();
        assert_eq!(shapes.as_array().unwrap().len(), 2, "{shapes}");
        assert!(shapes.as_array().unwrap().iter().any(|shape| shape["id"] == a && shape["text"] == "A"), "{shapes}");
        let connectors: Value = serde_json::from_str(&call(&mut s, "list_connectors", json!({})).1).unwrap();
        assert_eq!(connectors.as_array().unwrap().len(), 1, "{connectors}");
        assert!(connectors.as_array().unwrap().iter().any(|c| c["id"] == line), "{connectors}");
        // one undo step takes the whole batch back
        assert!(s.engine.undo().unwrap());
        let shapes: Value = serde_json::from_str(&call(&mut s, "list_shapes", json!({})).1).unwrap();
        assert!(shapes.as_array().unwrap().is_empty(), "{shapes}");
        // a batch that is cancelled changes nothing
        assert!(!call(&mut s, "begin_batch", json!({})).0);
        call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":2,"y0":2,"x1":3,"y1":3}));
        let (err, out) = call(&mut s, "cancel_batch", json!({}));
        assert!(!err && serde_json::from_str::<Value>(&out).unwrap()["cancelled"] == 1, "{out}");
        let shapes: Value = serde_json::from_str(&call(&mut s, "list_shapes", json!({})).1).unwrap();
        assert!(shapes.as_array().unwrap().is_empty());
    }

    #[test]
    fn a_callout_is_drawn_attached_listed_and_let_go() {
        let mut s = Server::new(std::env::temp_dir());
        let id = |t: &str| serde_json::from_str::<Value>(t).unwrap()["id"].as_str().unwrap().to_string();
        let target = id(&call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":2,"y0":2,"x1":3,"y1":3})).1);
        let (err, text) = call(&mut s, "add_callout", json!({"target":target.clone(),"text":"check this"}));
        assert!(!err, "{text}");
        let callout = id(&text);
        let list: Value = serde_json::from_str(&call(&mut s, "list_callouts", json!({})).1).unwrap();
        assert_eq!(list.as_array().unwrap().len(), 1, "{list}");
        assert_eq!((id_text(&list[0]["callout"]), id_text(&list[0]["target"])), (callout.clone(), target.clone()));
        // up and to the right of its target, not on it
        let shapes: Value = serde_json::from_str(&call(&mut s, "list_shapes", json!({})).1).unwrap();
        let find = |wanted: &str| shapes.as_array().unwrap().iter().find(|r| r["id"] == wanted).unwrap().clone();
        assert!(find(&callout)["y"].as_f64().unwrap() > 3.0 && find(&callout)["x"].as_f64().unwrap() > 2.0);
        assert!(call(&mut s, "add_callout", json!({"target":"999","text":"x"})).0, "no such target");
        assert!(!call(&mut s, "detach_callout", json!({"callout":callout.clone()})).0);
        assert_eq!(call(&mut s, "list_callouts", json!({})).1.trim(), "[]");
        assert!(call(&mut s, "detach_callout", json!({"callout":callout.clone()})).0, "it has none now");
        assert!(!call(&mut s, "attach_callout", json!({"callout":callout,"target":target})).0);
        assert_eq!(serde_json::from_str::<Value>(&call(&mut s, "list_callouts", json!({})).1).unwrap().as_array().unwrap().len(), 1);
        // adding a callout (shape, text and attachment) is one undo step
        let before: Value = serde_json::from_str(&call(&mut s, "list_shapes", json!({})).1).unwrap();
        let (err, text) = call(&mut s, "add_callout", json!({"target":target,"text":"one step"}));
        assert!(!err, "{text}");
        assert_eq!(serde_json::from_str::<Value>(&call(&mut s, "list_callouts", json!({})).1).unwrap().as_array().unwrap().len(), 2);
        assert_eq!(call(&mut s, "undo", json!({})).1, "undone");
        assert_eq!(serde_json::from_str::<Value>(&call(&mut s, "list_callouts", json!({})).1).unwrap().as_array().unwrap().len(), 1, "one undo removes the new callout and its attachment");
        assert_eq!(serde_json::from_str::<Value>(&call(&mut s, "list_shapes", json!({})).1).unwrap().as_array().unwrap().len(), before.as_array().unwrap().len(), "the new shape is gone too");
    }

    #[test]
    fn a_list_lines_its_items_up_in_the_direction_given() {
        let mut s = Server::new(std::env::temp_dir());
        let id = |t: &str| serde_json::from_str::<Value>(t).unwrap()["id"].as_str().unwrap().to_string();
        let a = id(&call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":6,"x1":2,"y1":7})).1);
        let b = id(&call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":5,"y0":2,"x1":6,"y1":3})).1);
        let (err, text) = call(&mut s, "create_list", json!({"ids":[a.clone(), b.clone()],"direction":"right"}));
        assert!(!err, "{text}");
        let shapes: Value = serde_json::from_str(&call(&mut s, "list_shapes", json!({})).1).unwrap();
        let at = |wanted: &str| shapes.as_array().unwrap().iter().find(|r| r["id"] == wanted).unwrap().clone();
        let (first, second) = (at(&a), at(&b));
        assert!(second["x"].as_f64().unwrap() > first["x"].as_f64().unwrap() + first["w"].as_f64().unwrap(), "the second item follows on the right");
        assert_eq!(first["y"], second["y"], "the items line up on the first one's top");
        assert!(call(&mut s, "create_list", json!({"ids":[a],"direction":"sideways"})).0);
        // add an item at an index to the existing list: one undo step, in the order asked
        let list = serde_json::from_str::<Value>(&text).unwrap()["id"].as_str().unwrap().to_string();
        let c = id(&call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":1,"x1":2,"y1":2})).1);
        let (err, text) = call(&mut s, "add_list_item", json!({"list":list.clone(), "item":c.clone(), "index":1}));
        assert!(!err, "{text}");
        let shapes: Value = serde_json::from_str(&call(&mut s, "list_shapes", json!({})).1).unwrap();
        let at = |wanted: &str| shapes.as_array().unwrap().iter().find(|r| r["id"] == wanted).unwrap().clone();
        let (first, middle, last) = (at(&a), at(&c), at(&b));
        assert!(middle["x"].as_f64().unwrap() > first["x"].as_f64().unwrap() + first["w"].as_f64().unwrap(), "the new item is second");
        assert!(last["x"].as_f64().unwrap() > middle["x"].as_f64().unwrap() + middle["w"].as_f64().unwrap(), "the old second item moved on one place");
        assert_eq!(call(&mut s, "undo", json!({})).1, "undone");
        assert!(call(&mut s, "add_list_item", json!({"list":a.clone(),"item":c.clone()})).0, "a shape that is not a list");
        assert!(call(&mut s, "add_list_item", json!({"list":list.clone(),"item":c.clone(),"index":9})).0, "an index past the end");
        assert!(call(&mut s, "add_list_item", json!({"list":list.clone(),"item":a.clone()})).0, "an item already in the list");
        assert!(call(&mut s, "add_list_item", json!({"item":c})).0, "list is required");
    }

    #[test]
    fn a_table_is_drawn_with_its_texts_as_one_group() {
        let mut s = Server::new(std::env::temp_dir());
        let (err, text) = call(&mut s, "create_table", json!({"left":1,"top":6,"rows":2,"columns":2,"cells":[["Item","Qty"],["Bolt",4]]}));
        assert!(!err, "{text}");
        let shapes: Value = serde_json::from_str(&call(&mut s, "list_shapes", json!({})).1).unwrap();
        let texts: Vec<&str> = shapes.as_array().unwrap().iter().filter_map(|r| r["text"].as_str()).collect();
        for want in ["Item", "Qty", "Bolt", "4"] {
            assert!(texts.contains(&want), "{want} in {texts:?}");
        }
        assert!(call(&mut s, "create_table", json!({"left":1,"top":6,"rows":0,"columns":2})).0);
    }

    #[test]
    fn layout_page_previews_then_moves_shapes_into_layers_in_one_step() {
        let mut s = Server::new(std::env::temp_dir());
        let id = |t: &str| serde_json::from_str::<Value>(t).unwrap()["id"].as_str().unwrap().to_string();
        let a = id(&call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":1,"x1":2,"y1":1.5})).1);
        let b = id(&call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":6,"y0":5,"x1":7,"y1":5.5})).1);
        assert!(!call(&mut s, "add_connector", json!({"from":{"id":a.clone()},"to":{"id":b.clone()}})).0);
        let (err, preview) = call(&mut s, "layout_page", json!({"preview":true,"direction":"down"}));
        assert!(!err, "{preview}");
        let preview: Value = serde_json::from_str(&preview).unwrap();
        assert_eq!(preview["applied"], false);
        assert!(!preview["moves"].as_array().unwrap().is_empty());
        let shapes = |s: &mut Server| serde_json::from_str::<Value>(&call(s, "list_shapes", json!({})).1).unwrap();
        let before = shapes(&mut s);
        let (err, done) = call(&mut s, "layout_page", json!({"direction":"down","spacing":"tight"}));
        assert!(!err, "{done}");
        let after = shapes(&mut s);
        assert_ne!(before, after, "the shapes moved");
        let y = |list: &Value, wanted: &str| list.as_array().unwrap().iter().find(|r| r["id"] == wanted).unwrap()["y"].as_f64().unwrap();
        // a is the source, so it is above b (y of list_shapes is up)
        assert!(y(&after, &a) > y(&after, &b), "the source is above its target");
        assert!(call(&mut s, "layout_page", json!({"direction":"sideways"})).0);
        assert!(call(&mut s, "layout_page", json!({"spacing":"huge"})).0);
        // tree (org chart) layout with a chosen root, preview then apply
        let (err, preview) = call(&mut s, "layout_page", json!({"layout":"tree","root":a.clone(),"direction":"down","preview":true}));
        assert!(!err, "{preview}");
        let preview: Value = serde_json::from_str(&preview).unwrap();
        assert_eq!(preview["applied"], false);
        assert!(!preview["moves"].as_array().unwrap().is_empty());
        let (err, done) = call(&mut s, "layout_page", json!({"layout":"tree","root":a.clone(),"direction":"down"}));
        assert!(!err && serde_json::from_str::<Value>(&done).unwrap()["applied"] == true, "{done}");
        // with b as root the tree is turned: b is above a again
        let (err, done) = call(&mut s, "layout_page", json!({"layout":"tree","root":b.clone(),"direction":"down"}));
        assert!(!err, "{done}");
        let after = shapes(&mut s);
        assert!(y(&after, &b) > y(&after, &a), "with b chosen as root, b is above a");
        assert!(call(&mut s, "layout_page", json!({"layout":"tree","root":"999"})).0, "an unknown root is refused");
        assert!(call(&mut s, "layout_page", json!({"layout":"layers","root":a.clone()})).0, "root needs layout tree");
        let (err, done) = call(&mut s, "layout_page", json!({"layout":"tree","parents":{(b.clone()): a.clone()}}));
        assert!(!err, "{done}");
        assert!(call(&mut s, "layout_page", json!({"layout":"tree","parents":{(a.clone()): a.clone()}})).0, "a shape is not its own parent");
        assert!(call(&mut s, "layout_page", json!({"parents":{(b.clone()): a.clone()}})).0, "parents needs layout tree");
        assert!(call(&mut s, "layout_page", json!({"layout":"sunburst"})).0, "layout must be layers or tree");
    }

    #[test]
    fn link_data_fills_shape_data_by_key_and_keeps_hand_typed_values() {
        let mut s = Server::new(std::env::temp_dir());
        let id = |t: &str| serde_json::from_str::<Value>(t).unwrap()["id"].as_str().unwrap().to_string();
        let a = id(&call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":1,"x1":2,"y1":1.5})).1);
        assert!(!call(&mut s, "set_text", json!({"id":a.clone(),"text":"Web"})).0);
        let (err, out) = call(&mut s, "link_data", json!({"csv":"Name,Owner\nWeb,Ann\nDb,Bo","keyColumn":"Name"}));
        assert!(!err, "{out}");
        let out: Value = serde_json::from_str(&out).unwrap();
        assert_eq!((out["linked"].as_u64(), out["written"].as_u64()), (Some(1), Some(1)));
        assert_eq!(out["unmatchedRows"], json!(["Db"]));
        // refreshing the table replaces the value the table wrote before (counted as refreshed)
        let out: Value = serde_json::from_str(&call(&mut s, "link_data", json!({"csv":"Name,Owner\nWeb,Cy","keyColumn":"Name"})).1).unwrap();
        assert_eq!((out["written"].as_u64(), out["refreshed"].as_u64(), out["keptHandTyped"].as_u64()), (Some(1), Some(1), Some(0)), "{out}");
        assert!(!call(&mut s, "set_shape_data", json!({"id":a.clone(),"name":"Owner","value":"Zed"})).0);
        let out: Value = serde_json::from_str(&call(&mut s, "link_data", json!({"csv":"Name,Owner\nWeb,Cy","keyColumn":"Name"})).1).unwrap();
        assert_eq!((out["refreshed"].as_u64(), out["keptHandTyped"].as_u64()), (Some(0), Some(1)), "{out}");
        assert!(call(&mut s, "link_data", json!({"csv":"Name,Owner\nWeb,Cy","keyColumn":"Nope"})).0);
        assert!(call(&mut s, "link_data", json!({"path":"../outside.csv","keyColumn":"Name"})).0, "outside the root is refused");
    }

    #[test]
    fn bpmn_files_are_drawn_and_written_below_the_root_only() {
        let dir = std::env::temp_dir().join(format!("lc-bpmn-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/public/bpmn/order-process.bpmn"), dir.join("in.bpmn")).unwrap();
        let mut s = Server::new(dir.clone());
        let (err, out) = call(&mut s, "import_bpmn", json!({"path":"in.bpmn"}));
        assert!(!err, "{out}");
        let out: Value = serde_json::from_str(&out).unwrap();
        assert!(out["shapes"].as_u64().unwrap() > 10 && out["connectors"].as_u64() == Some(5), "{out}");
        let (err, out) = call(&mut s, "export_bpmn", json!({"path":"out/back.bpmn"}));
        assert!(!err, "{out}");
        let text = std::fs::read_to_string(dir.join("out/back.bpmn")).unwrap();
        assert!(text.contains("Process_Shop") && text.contains("P2D"), "the details of the opened file are kept");
        let (err, out) = call(&mut s, "check_bpmn", json!({}));
        assert!(!err, "{out}");
        assert!(serde_json::from_str::<Value>(&out).unwrap().is_array());
        assert!(call(&mut s, "export_bpmn", json!({"path":"back.txt"})).0, "wrong extension");
        assert!(call(&mut s, "export_bpmn", json!({"path":"../x.bpmn"})).0, "outside the root");
        assert!(call(&mut s, "import_bpmn", json!({"path":"../in.bpmn"})).0, "outside the root");
        assert!(call(&mut s, "import_bpmn", json!({"path":"out/back.txt"})).0, "wrong extension");
        // one page as process documentation HTML, returned or written below the root
        let (err, html) = call(&mut s, "export", json!({"format":"bpmn-doc","page":0}));
        assert!(!err, "{html}");
        assert!(html.starts_with("<!doctype html>") && html.contains("<svg") && html.contains("Check order") && html.contains("Glossary"), "the documentation is HTML with the diagram and its elements");
        let (err, out) = call(&mut s, "export", json!({"format":"bpmn-doc","page":0,"path":"out/process.html"}));
        assert!(!err, "{out}");
        assert!(std::fs::read_to_string(dir.join("out/process.html")).unwrap().contains("Process_Shop"), "the written documentation is under the root");
        assert!(call(&mut s, "export", json!({"format":"bpmn-doc","path":"../process.html"})).0, "outside the root is refused");
        let (err, csv) = call(&mut s, "export", json!({"format":"bpmn-csv","page":0}));
        assert!(!err && csv.starts_with("Name,Type,") && csv.contains("Check order,User task,"), "{csv}");
        let (err, out) = call(&mut s, "export", json!({"format":"bpmn-xlsx","page":0,"path":"out/elements.xlsx"}));
        assert!(!err && std::fs::read(dir.join("out/elements.xlsx")).unwrap().starts_with(b"PK"), "{out}");
        assert!(call(&mut s, "export", json!({"format":"bpmn-xlsx","page":0})).0, "a workbook needs a path");
        let (err, out) = call(&mut s, "export", json!({"format":"bpmn-docx","page":0,"path":"out/process.docx"}));
        assert!(!err && std::fs::read(dir.join("out/process.docx")).unwrap().starts_with(b"PK"), "{out}");
        assert!(call(&mut s, "export", json!({"format":"bpmn-docx","path":"../p.docx"})).0, "outside the root is refused");
        let (err, why) = call(&mut s, "export", json!({"format":"mermaid-sequence","page":0}));
        assert!(err && why.contains("no lifelines"), "{why}");
        let (err, why) = call(&mut s, "export", json!({"format":"mermaid-classes","page":0}));
        assert!(err && why.contains("no classes"), "{why}");
        let (err, xml) = call(&mut s, "export", json!({"format":"bpsim1","page":0}));
        assert!(!err && xml.contains("<BPSimData xmlns=\"http://www.bpsim.org/schemas/1.0\">") && xml.contains("<Scenario id=\"scenario_1\""), "{xml}");
        let (err, xml) = call(&mut s, "export", json!({"format":"bpsim2","page":0}));
        assert!(!err && xml.contains("http://www.bpsim.org/schemas/2.0"), "{xml}");
        let (err, out) = call(&mut s, "export", json!({"format":"bpsim2","page":0,"path":"out/sim.bpsim"}));
        assert!(!err && std::fs::read_to_string(dir.join("out/sim.bpsim")).unwrap().contains("<BPSimData"), "{out}");
        assert!(call(&mut s, "export", json!({"format":"bpsim2","path":"../sim.xml"})).0, "outside the root is refused");
        assert!(call(&mut s, "export", json!({"format":"bpmn-xlsx","path":"../e.xlsx"})).0, "outside the root is refused");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn every_built_in_template_is_offered_in_the_tool_list() {
        let listed: Value = serde_json::from_str(include_str!("../tests/oracle/tools-list.json")).unwrap();
        let tool = listed["tools"].as_array().unwrap().iter().find(|tool| tool["name"] == "new_from_template").expect("the tool is listed");
        let offered: Vec<&str> = tool["inputSchema"]["properties"]["template"]["enum"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        let built: Vec<&str> = layoutcraft_engine::BUILTIN_TEMPLATES.iter().map(|(id, ..)| *id).collect();
        assert!(built.iter().all(|id| offered.contains(id)) && offered.len() == built.len(), "offered {offered:?}, built {built:?}");
    }

    #[test]
    fn new_from_template_builds_a_built_in_template_drawing() {
        let mut s = Server::new(std::env::temp_dir());
        let (err, out) = call(&mut s, "new_from_template", json!({"template":"basic-electrical"}));
        assert!(!err, "{out}");
        let shapes: Value = serde_json::from_str(&call(&mut s, "list_shapes", json!({})).1).unwrap();
        let shapes = shapes.as_array().unwrap();
        let labels: Vec<&str> = shapes.iter().filter_map(|r| r["text"].as_str()).filter(|t| !t.is_empty()).collect();
        assert!(shapes.len() >= 5 && labels.contains(&"Ammeter") && labels.contains(&"Switch"), "the template's shapes and texts: {shapes:?}");
        let connectors: Value = serde_json::from_str(&call(&mut s, "list_connectors", json!({})).1).unwrap();
        assert!(connectors.as_array().unwrap().len() >= 5, "the template's connectors: {connectors}");
        assert!(!call(&mut s, "new_from_template", json!({"template":"flowchart","metric":true})).0);
        let size = s.engine.page_size_json(0).unwrap();
        assert!(size.contains("11.693"), "metric paper is A4: {size}");
        assert!(call(&mut s, "new_from_template", json!({"template":"no-such-template"})).0, "an unknown template is refused");
        assert!(call(&mut s, "new_from_template", json!({})).0, "a template id is required");
    }

    #[test]
    fn page_breaks_reports_cuts_for_a_page_larger_than_its_paper() {
        let mut s = Server::new(std::env::temp_dir());
        assert!(!call(&mut s, "new_drawing", json!({})).0);
        assert!(!call(&mut s, "set_page_size", json!({"width": 22, "height": 8.5})).0);
        let (err, out) = call(&mut s, "page_breaks", json!({}));
        assert!(!err, "{out}");
        let breaks: Value = serde_json::from_str(&out).unwrap();
        assert!(!breaks["x"].as_array().unwrap().is_empty(), "a wide page is cut across: {out}");
        assert!(breaks["sheets"][0].as_u64().unwrap() >= 2, "{out}");
        // a page that fits one sheet has no cuts
        assert!(!call(&mut s, "new_drawing", json!({"width": 8.5, "height": 11})).0);
        let fits: Value = serde_json::from_str(&call(&mut s, "page_breaks", json!({})).1).unwrap();
        assert!(fits["x"].as_array().unwrap().is_empty() && fits["y"].as_array().unwrap().is_empty(), "{fits}");
        assert!(call(&mut s, "page_breaks", json!({"page": 5})).0, "an unknown page is refused");
    }

    #[test]
    fn check_spelling_reports_misspellings_and_accepts_extra_words() {
        let mut s = Server::new(std::env::temp_dir());
        let id = |t: &str| serde_json::from_str::<Value>(t).unwrap()["id"].as_str().unwrap().to_string();
        let a = id(&call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":1,"x1":4,"y1":2})).1);
        assert!(!call(&mut s, "set_text", json!({"id":a.clone(),"text":"Backgroud recieve with BPMN"})).0);
        let (err, out) = call(&mut s, "check_spelling", json!({}));
        assert!(!err, "{out}");
        let found: Value = serde_json::from_str(&out).unwrap();
        let words: Vec<&str> = found.as_array().unwrap().iter().map(|i| i["word"].as_str().unwrap()).collect();
        assert_eq!(words, ["Backgroud", "recieve"], "{out}");
        assert_eq!(found[0]["owner"].as_str(), Some(a.as_str()));
        assert!(found[0]["suggestions"].as_array().unwrap().iter().any(|s| s == "Background"), "{out}");
        let (err, out) = call(&mut s, "check_spelling", json!({"extraWords": ["Backgroud"]}));
        assert!(!err, "{out}");
        assert_eq!(serde_json::from_str::<Value>(&out).unwrap().as_array().unwrap().len(), 1, "the added word is accepted");
        assert!(call(&mut s, "check_spelling", json!({"extraWords": "Backgroud"})).0, "extraWords must be a list");
        assert!(call(&mut s, "check_spelling", json!({"extraWords": [5]})).0, "extraWords must hold words");
        assert!(call(&mut s, "check_spelling", json!({"page": 9})).0, "an unknown page is refused");
        // every page: the issue on the second page carries its page index
        assert!(!call(&mut s, "add_page", json!({"name": "Second"})).0);
        assert!(!call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":1,"x1":4,"y1":2,"text":"recieve","page":1})).0);
        let (err, out) = call(&mut s, "check_spelling", json!({"allPages": true}));
        assert!(!err, "{out}");
        let all: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(all.as_array().unwrap().len(), 3, "{out}");
        assert_eq!((all[0]["page"].as_u64(), all[2]["page"].as_u64()), (Some(0), Some(1)));
        assert_eq!(all[2]["word"], "recieve");
    }

    #[test]
    fn simulate_page_runs_from_shape_data_and_changes_nothing() {
        let dir = std::env::temp_dir().join(format!("lc-sim-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/public/bpmn/minimal-no-diagram.bpmn"), dir.join("in.bpmn")).unwrap();
        let mut s = Server::new(dir.clone());
        let (err, out) = call(&mut s, "import_bpmn", json!({"path":"in.bpmn"}));
        assert!(!err, "{out}");
        let shapes = |s: &mut Server, bpmn: &str| -> String {
            let (err, out) = call(s, "find_shapes", json!({"dataName":"BPMN_Id","dataValue":bpmn}));
            assert!(!err, "{out}");
            let rows: Value = serde_json::from_str(&out).unwrap();
            rows.as_array().and_then(|rows| rows.first()).expect("the BPMN shape is found")["id"].as_str().expect("a shape id").to_string()
        };
        let start = shapes(&mut s, "s");
        let task = shapes(&mut s, "t");
        let before = revision(&mut s);

        // missing parameters are an error result that names the shape
        let (err, text) = call(&mut s, "simulate_page", json!({}));
        assert!(err && text.contains("no trigger count") && text.contains(&format!("[shape {start}]")), "{text}");
        assert_eq!(revision(&mut s), before, "a refused simulation changes nothing");

        assert!(!call(&mut s, "set_shape_data", json!({"id":start,"name":"SIM_TriggerCount","value":"3"})).0);
        let after_rows = revision(&mut s);
        let (err, out) = call(&mut s, "simulate_page", json!({"level":"validation","expectedRevision": after_rows}));
        assert!(!err, "{out}");
        let out: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(out["level"], "validation");
        assert_eq!(out["seed"], 1);
        assert_eq!(out["results"]["triggerTokens"], 3);
        assert_eq!(out["results"]["finishedTokens"], 3);
        assert_eq!(out["results"]["allFinished"], true);
        assert_eq!(out["results"]["activities"][0]["id"], "t");
        assert_eq!(out["results"]["activities"][0]["tokens"], 3);
        assert_eq!(revision(&mut s), after_rows, "simulating returns to the same revision");

        // level time needs the task's duration: still an error naming the task shape
        let (err, text) = call(&mut s, "simulate_page", json!({"level":"time"}));
        assert!(err && text.contains("no service time") && text.contains(&format!("[shape {task}]")), "{text}");
        assert!(!call(&mut s, "set_shape_data", json!({"id":task,"name":"SIM_Duration","value":"5 min"})).0);
        let (err, out) = call(&mut s, "simulate_page", json!({"level":"time","seed":7}));
        assert!(!err, "{out}");
        let out: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(out["level"], "time");
        assert_eq!(out["seed"], 7);
        assert_eq!(out["results"]["makespan"], 5.0);
        assert_eq!(out["results"]["throughput"]["mean"], 5.0);
        assert_eq!(out["results"]["activities"][0]["service"]["min"], 5.0);
        assert_eq!(out["results"]["activities"][0]["wait"]["max"], 0.0);

        // level resources queues the three tokens on one defined performer/resource with a capacity of one
        let (err, made) = call(
            &mut s,
            "define_bpmn_performer",
            json!({"name": "Doctor", "kind": "role", "resourceCount": 1, "resourceFixedCost": 10, "resourceHourlyCost": 60, "calendar": "Mo-Fr 08:00-17:00"}),
        );
        assert!(!err, "{made}");
        let made: Value = serde_json::from_str(&made).unwrap();
        assert_eq!(made["calendar"], "Mo-Fr 08:00-17:00", "the calendar is stored on the performer definition");
        let doctor_id = made["id"].as_str().expect("performer id").to_string();
        assert!(!call(&mut s, "set_shape_data", json!({"id":task,"name":"SIM_Resource","value":"Doctor"})).0);
        assert!(!call(&mut s, "set_shape_data", json!({"id":task,"name":"SIM_ActivityCost","value":"2"})).0);
        let before_resource_run = revision(&mut s);
        let (err, out) = call(&mut s, "simulate_page", json!({"level":"resources","seed":7}));
        assert!(!err, "{out}");
        let out: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(out["level"], "resources");
        assert_eq!(out["results"]["makespan"], 15.0, "three 5-minute services on one resource");
        assert_eq!(out["results"]["activities"][0]["wait"]["max"], 10.0);
        assert_eq!(out["results"]["totalWait"], 15.0, "0 + 5 + 10 minutes waiting for the doctor");
        let doctor_wait_std = out["results"]["activities"][0]["wait"]["stdDev"].as_f64().expect("wait std dev");
        assert!((doctor_wait_std - (50.0_f64 / 3.0).sqrt()).abs() < 1e-6, "{doctor_wait_std}");
        assert_eq!(out["results"]["resources"][0]["name"], "Doctor");
        assert_eq!(out["results"]["resources"][0]["capacity"], 1);
        assert_eq!(out["results"]["resources"][0]["busyTime"], 15.0);
        assert_eq!(out["results"]["resources"][0]["utilization"], 100.0);
        assert_eq!(out["results"]["resources"][0]["acquisitions"], 3);
        assert_eq!(out["results"]["resources"][0]["bottleneckRank"], 1);
        assert_eq!(out["results"]["resources"][0]["activities"][0], "t");
        assert_eq!(out["results"]["resources"][0]["wait"]["max"], 10.0);
        let resource_wait_std = out["results"]["resources"][0]["wait"]["stdDev"].as_f64().expect("resource wait std dev");
        assert!((resource_wait_std - (50.0_f64 / 3.0).sqrt()).abs() < 1e-6, "{resource_wait_std}");
        assert_eq!(out["results"]["resources"][0]["fixedCost"], 10.0);
        assert_eq!(out["results"]["resources"][0]["hourlyCost"], 60.0);
        assert_eq!(out["results"]["resources"][0]["unitCost"], 15.0);
        assert_eq!(out["results"]["resources"][0]["totalCost"], 25.0);
        assert_eq!(out["results"]["cost"]["activityFixed"], 6.0);
        assert_eq!(out["results"]["cost"]["resourceFixed"], 10.0);
        assert_eq!(out["results"]["cost"]["resourceUnit"], 15.0);
        assert_eq!(out["results"]["cost"]["totalFixed"], 16.0);
        assert_eq!(out["results"]["cost"]["totalUnit"], 15.0);
        assert_eq!(out["results"]["cost"]["total"], 31.0);
        assert_eq!(revision(&mut s), before_resource_run, "resource analysis changes nothing");

        // SIM_Resource `|` alternatives and `xN` quantity: Doctor or two units of a two-unit Nurse pool
        let (err, made) = call(&mut s, "define_bpmn_performer", json!({"name": "Nurse", "kind": "role", "resourceCount": 2}));
        assert!(!err, "{made}");
        assert!(!call(&mut s, "set_shape_data", json!({"id":task,"name":"SIM_Resource","value":"Doctor | Nurse x2"})).0);
        let before_or_run = revision(&mut s);
        let (err, out) = call(&mut s, "simulate_page", json!({"level":"resources","seed":7}));
        assert!(!err, "{out}");
        let out: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(out["results"]["makespan"], 10.0, "one token takes Doctor and one two-unit Nurse; the third waits for Doctor");
        assert_eq!(out["results"]["totalWait"], 5.0, "the third token waits 5 minutes for Doctor");
        let resources = out["results"]["resources"].as_array().unwrap();
        let doctor = resources.iter().find(|resource| resource["name"] == "Doctor").expect("Doctor");
        assert_eq!((doctor["acquisitions"].as_u64(), doctor["busyTime"].as_f64()), (Some(2), Some(10.0)));
        assert_eq!(doctor["bottleneckRank"], 1, "Doctor is busy 100% of the run, Nurse 50%");
        assert_eq!(doctor["activities"][0], "t");
        let nurse = resources.iter().find(|resource| resource["name"] == "Nurse").expect("Nurse");
        assert_eq!((nurse["capacity"].as_u64(), nurse["acquisitions"].as_u64(), nurse["busyTime"].as_f64()), (Some(2), Some(1), Some(10.0)));
        assert_eq!(nurse["bottleneckRank"], 2);
        assert_eq!(nurse["activities"][0], "t");
        assert_eq!(revision(&mut s), before_or_run, "resource analysis changes nothing");

        // level calendars applies the Doctor calendar: the three 5-minute services start Monday 08:00 (480) and finish at 495
        assert!(!call(&mut s, "set_shape_data", json!({"id":task,"name":"SIM_Resource","value":"Doctor"})).0);
        let before_calendar_run = revision(&mut s);
        let (err, out) = call(&mut s, "simulate_page", json!({"level":"calendars","seed":7}));
        assert!(!err, "{out}");
        let out: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(out["level"], "calendars");
        assert_eq!(out["results"]["makespan"], 495.0, "Monday 08:00 (480) plus three 5-minute services");
        assert_eq!(out["results"]["totalWait"], 1455.0, "480 + 485 + 490 minutes waiting for the next open time and the queue");
        let doctor = &out["results"]["resources"][0];
        assert_eq!(doctor["name"], "Doctor");
        assert_eq!(doctor["calendar"], "Mo-Fr 08:00-17:00");
        assert_eq!(doctor["availableTime"], 15.0, "only the 15 open minutes Monday 08:00-08:15");
        assert_eq!(doctor["busyTime"], 15.0);
        assert_eq!(doctor["idleTime"], 0.0);
        assert_eq!(doctor["utilization"], 100.0);
        assert_eq!(out["results"]["cost"]["total"], 31.0, "calendar work keeps the same busy time and cost");
        assert_eq!(revision(&mut s), before_calendar_run, "calendar analysis changes nothing");

        // SIM_StartDate anchors the week to Friday 2024-01-05 16:00; the Monday holiday pushes the remaining hour to Tuesday 09:00 (5340).
        assert!(!call(&mut s, "set_shape_data", json!({"id":start,"name":"SIM_TriggerCount","value":"1"})).0);
        assert!(!call(&mut s, "set_shape_data", json!({"id":task,"name":"SIM_Duration","value":"2 h"})).0);
        assert!(!call(&mut s, "set_shape_data", json!({"id":start,"name":"SIM_StartDate","value":"2024-01-05 16:00"})).0);
        let (err, updated) = call(
            &mut s,
            "define_bpmn_performer",
            json!({"id": doctor_id, "calendar": "Mo-Fr 08:00-17:00; Holidays 2024-01-08"}),
        );
        assert!(!err, "{updated}");
        let before_dated_run = revision(&mut s);
        let (err, out) = call(&mut s, "simulate_page", json!({"level":"calendars","seed":7}));
        assert!(!err, "{out}");
        let out: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(out["results"]["makespan"], 5340.0, "Friday 16:00-17:00 plus Tuesday 08:00-09:00");
        assert_eq!(out["results"]["totalWait"], 0.0);
        let doctor = &out["results"]["resources"][0];
        assert_eq!(doctor["calendar"], "Mo-Fr 08:00-17:00; Holidays 2024-01-08");
        assert_eq!(doctor["availableTime"], 120.0);
        assert_eq!(doctor["busyTime"], 120.0);
        assert_eq!(doctor["utilization"], 100.0);
        assert_eq!(revision(&mut s), before_dated_run, "dated calendar analysis changes nothing");
        assert!(!call(&mut s, "set_shape_data", json!({"id":start,"name":"SIM_StartDate","value":"2024-02-30 00:00"})).0);
        let (err, text) = call(&mut s, "simulate_page", json!({"level":"calendars"}));
        assert!(err && text.contains("not valid") && text.contains(&format!("[shape {start}]")), "a bad start date names the start shape: {text}");

        assert!(call(&mut s, "simulate_page", json!({"level":"speed"})).0, "an unknown level is refused");
        assert!(call(&mut s, "simulate_page", json!({"maxSteps":0})).0, "maxSteps must be at least 1");
        assert!(call(&mut s, "simulate_page", json!({"maxTokens":-1})).0, "maxTokens must be a whole number");
        assert!(call(&mut s, "simulate_page", json!({"maxTime":0})).0, "maxTime must be greater than 0");
        assert!(call(&mut s, "simulate_page", json!({"seed":-1})).0, "seed must be a whole number");
        assert!(call(&mut s, "simulate_page", json!({"page":3})).0, "a page that does not exist is refused");

        assert!(!call(&mut s, "new_drawing", json!({})).0);
        let (err, text) = call(&mut s, "simulate_page", json!({}));
        assert!(err && text.contains("no BPMN process"), "a page without a BPMN process is explained: {text}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_plain_xpdl_file_is_imported_over_mcp_and_exported_as_bpmn() {
        let dir = std::env::temp_dir().join(format!("lc-xpdlmcp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/public/xpdl/minimal.xpdl"), dir.join("in.xpdl")).unwrap();
        let mut s = Server::new(dir.clone());
        assert!(call(&mut s, "import_bpmn", json!({"path":"in.txt"})).0, "a plain text file is refused");
        let (err, out) = call(&mut s, "import_bpmn", json!({"path":"in.xpdl"}));
        assert!(!err, "{out}");
        let imported: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(imported["pages"], 1);
        assert!(imported["shapes"].as_u64().unwrap_or(0) >= 5 && imported["connectors"].as_u64() == Some(2), "{out}");
        let losses = imported["losses"].as_array().unwrap().iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" ");
        assert!(losses.contains("XPDL") && losses.contains("report.pdf") && !losses.contains("C:\\Models"), "{losses}");
        let (err, saved) = call(&mut s, "export_bpmn", json!({"path":"out/model.bpmn"}));
        assert!(!err, "{saved}");
        let written = std::fs::read_to_string(dir.join("out/model.bpmn")).unwrap();
        assert!(written.contains("<bpmn:definitions") && written.contains("Do the work"), "{}", &written[..written.len().min(400)]);
        let (err, xpdl) = call(&mut s, "export", json!({"format":"xpdl"}));
        assert!(!err && xpdl.starts_with("<?xml version=\"1.0\"") && xpdl.contains("http://www.wfmc.org/2009/XPDL2.2") && xpdl.contains("Do the work") && xpdl.contains("<Pool "), "{xpdl:.400}");
        let (err, out) = call(&mut s, "export", json!({"format":"xpdl","path":"out/model.xpdl"}));
        assert!(!err && std::fs::read_to_string(dir.join("out/model.xpdl")).unwrap().contains("<WorkflowProcess "), "{out}");
        assert!(call(&mut s, "export", json!({"format":"xpdl","path":"../model.xpdl"})).0, "outside the root is refused");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn comment_categories_work_over_mcp() {
        let dir = std::env::temp_dir().join(format!("lc-commentcats-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Server::new(dir.clone());
        assert!(!call(&mut s, "new_drawing", json!({"name":"Categories"})).0);
        let (err, added) = call(&mut s, "add_comment", json!({"text":"Check this","shape":""}));
        assert!(!err, "{added}");
        let id: Value = serde_json::from_str(&added).unwrap();
        let id = id["id"].as_str().unwrap().to_string();
        assert_eq!(call(&mut s, "comment_categories", json!({})).1.trim(), "[]");
        let (err, listed) = call(&mut s, "comment_categories", json!({"add":"Urgent"}));
        assert!(!err && listed.contains("Urgent"), "{listed}");
        let (err, listed) = call(&mut s, "comment_categories", json!({"add":"Review"}));
        assert!(!err && listed.contains("Review"), "{listed}");
        assert!(call(&mut s, "comment_categories", json!({"add":"urgent"})).0, "a duplicate category without case is refused");
        assert!(!call(&mut s, "edit_comment", json!({"id":id,"category":"Urgent"})).0);
        let list: Value = serde_json::from_str(&call(&mut s, "list_comments", json!({})).1).unwrap();
        assert_eq!(list[0]["category"], "Urgent", "{list}");
        assert!(call(&mut s, "edit_comment", json!({"id":id,"category":"Missing"})).0, "an unknown category is refused");
        assert!(call(&mut s, "edit_comment", json!({"id":id,"category":5})).0, "category must be text or null");
        assert!(!call(&mut s, "edit_comment", json!({"id":id,"category":null})).0);
        let list: Value = serde_json::from_str(&call(&mut s, "list_comments", json!({})).1).unwrap();
        assert!(list[0].get("category").is_none(), "null clears the tag: {list}");
        let (err, listed) = call(&mut s, "comment_categories", json!({"rename":{"from":"Review","to":"Peer review"}}));
        assert!(!err && listed.contains("Peer review") && !listed.contains("Review"), "{listed}");
        let (err, listed) = call(&mut s, "comment_categories", json!({"delete":"Urgent"}));
        assert!(!err && !listed.contains("Urgent") && listed.contains("Peer review"), "{listed}");
        assert!(call(&mut s, "comment_categories", json!({"add":"X","delete":"Y"})).0, "one action at a time");
        assert!(call(&mut s, "comment_categories", json!({"rename":{"from":"Peer review"}})).0, "rename needs both names");
        assert!(call(&mut s, "comment_categories", json!({"delete":"Missing"})).0, "an unknown category is refused");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn bpmn_model_documentation_exports_over_mcp() {
        let dir = std::env::temp_dir().join(format!("lc-bpmnmodeldocs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/public/bpmn/order-process.bpmn"), dir.join("in.bpmn")).unwrap();
        std::fs::write(dir.join("brand-style.json"), r##"{"name":"Brand","basedOn":"classic","serif":false,"heading":"#0B57A4","paper":"#FFFDF7"}"##).unwrap();
        let mut s = Server::new(dir.clone());
        assert!(!call(&mut s, "import_bpmn", json!({"path":"in.bpmn"})).0);
        let (err, html) = call(&mut s, "export", json!({"format":"bpmn-model-doc","title":"Orders & Stock","pages":[0]}));
        assert!(!err, "{html}");
        assert!(html.contains("<h1>Orders &amp; Stock</h1>") && html.contains("id=\"doc-search\"") && html.contains("id=\"page-1\"") && html.contains("class=\"element\" id=\"page-1-el-"), "{html:.600}");
        assert!(html.contains("Process documentation") || html.contains("Orders"));
        let (err, csv) = call(&mut s, "export", json!({"format":"bpmn-model-csv"}));
        assert!(!err && csv.starts_with("Page,Name,Type,Pool / lane,Documentation\r\n"), "{csv}");
        assert!(csv.contains("Check order,User task,"), "{csv}");
        let (err, picked) = call(&mut s, "export", json!({"format":"bpmn-model-csv","pages":[0],"elements":[{"page":0,"ids":["Task_Check"]}]}));
        assert!(!err && picked.lines().count() == 2 && picked.contains("Check order,User task,") && !picked.contains("Place order,"), "{picked}");
        let (err, picked_html) = call(&mut s, "export", json!({"format":"bpmn-model-doc","elements":[{"page":0,"ids":["Task_Check"]}]}));
        assert!(!err && picked_html.contains("Task_Check") && !picked_html.contains("Place order"), "{picked_html:.500}");
        assert!(call(&mut s, "export", json!({"format":"bpmn-model-doc","elements":[{"page":0,"ids":["No_Such"]}]})).0, "an unknown element id is refused");
        assert!(call(&mut s, "export", json!({"format":"bpmn-model-doc","elements":[{"page":0,"ids":[5]}]})).0, "element ids must be text");
        assert!(call(&mut s, "export", json!({"format":"bpmn-model-doc","elements":[{"page":0}]})).0, "an elements item needs ids");
        assert!(call(&mut s, "export", json!({"format":"bpmn-model-doc","elements":[{"page":0,"ids":["Task_Check"],"x":1}]})).0, "unknown keys in an elements item are refused");
        assert!(call(&mut s, "export", json!({"format":"bpmn-model-doc","elements":"all"})).0, "elements must be a list");
        assert!(call(&mut s, "export", json!({"format":"bpmn-model-xlsx"})).0, "a model-wide workbook needs a path");
        let (err, out) = call(&mut s, "export", json!({"format":"bpmn-model-xlsx","path":"out/model.xlsx"}));
        assert!(!err && std::fs::read(dir.join("out/model.xlsx")).unwrap().starts_with(b"PK"), "{out}");
        let (err, out) = call(&mut s, "export", json!({"format":"bpmn-model-docx","path":"out/model.docx","title":"Model"}));
        assert!(!err && std::fs::read(dir.join("out/model.docx")).unwrap().starts_with(b"PK"), "{out}");
        let (err, styled) = call(&mut s, "export", json!({"format":"bpmn-model-doc","style":"classic"}));
        assert!(!err && styled.contains("font-family:Georgia") && styled.contains("id=\"doc-search\""), "{styled:.400}");
        let (err, out) = call(&mut s, "export", json!({"format":"bpmn-model-docx","path":"out/classic.docx","style":"classic"}));
        assert!(!err, "{out}");
        let (err, out) = call(&mut s, "export", json!({"format":"bpmn-model-pdf","path":"out/model.pdf","title":"Model PDF","style":"classic"}));
        assert!(!err, "{out}");
        let pdf = std::fs::read(dir.join("out/model.pdf")).unwrap();
        assert!(pdf.starts_with(b"%PDF-1.4") && String::from_utf8_lossy(&pdf).contains("(Model PDF) Tj"), "{out}");
        assert!(call(&mut s, "export", json!({"format":"bpmn-model-pdf"})).0, "a model-wide PDF needs a path");
        assert!(call(&mut s, "export", json!({"format":"bpmn-model-doc","style":"neon"})).0, "an unknown style is refused");
        assert!(call(&mut s, "export", json!({"format":"bpmn-model-doc","style":5})).0, "style must be text or an object");
        let (err, custom) = call(&mut s, "export", json!({"format":"bpmn-model-doc","style":{"name":"Brand","serif":false,"heading":"#0B57A4","paper":"#FFFDF7"}}));
        assert!(!err && custom.contains("color:#0b57a4") && custom.contains("background:#fffdf7") && custom.contains("font-family:system-ui,sans-serif"), "{custom:.500}");
        let (err, custom_file) = call(&mut s, "export", json!({"format":"bpmn-model-doc","styleFile":"brand-style.json"}));
        assert!(!err && custom_file.contains("color:#0b57a4") && custom_file.contains("background:#fffdf7"), "{custom_file:.500}");
        assert!(call(&mut s, "export", json!({"format":"bpmn-model-doc","style":{"heading":"red"}})).0, "a bad style colour is refused");
        assert!(call(&mut s, "export", json!({"format":"bpmn-model-doc","style":{"wat":1}})).0, "an unknown style field is refused");
        assert!(call(&mut s, "export", json!({"format":"bpmn-model-doc","styleFile":"../brand-style.json"})).0, "a style file outside the root is refused");
        assert!(call(&mut s, "export", json!({"format":"bpmn-model-doc","styleFile":"missing-style.json"})).0, "a missing style file is refused");
        assert!(call(&mut s, "export", json!({"format":"bpmn-model-doc","style":"classic","styleFile":"brand-style.json"})).0, "style and styleFile together are refused");
        assert!(call(&mut s, "export", json!({"format":"bpmn-model-docx"})).0, "a model-wide Word document needs a path");
        assert!(call(&mut s, "export", json!({"format":"bpmn-model-doc","pages":[0,0]})).0, "a page selected twice is refused");
        assert!(call(&mut s, "export", json!({"format":"bpmn-model-doc","pages":[9]})).0, "a page that does not exist is refused");
        assert!(call(&mut s, "export", json!({"format":"bpmn-model-doc","pages":"all"})).0, "pages must be a list");
        assert!(call(&mut s, "export", json!({"format":"bpmn-model-doc","path":"../model.html"})).0, "outside the root is refused");
        assert!(!call(&mut s, "export", json!({"format":"bpmn-model-doc","path":"out/model.html"})).0);
        assert!(std::fs::read_to_string(dir.join("out/model.html")).unwrap().contains("id=\"doc-search\""));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn bpmn_documentation_and_typed_attributes_work_over_mcp() {
        let dir = std::env::temp_dir().join(format!("lc-bpmndocs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/public/bpmn/order-process.bpmn"), dir.join("in.bpmn")).unwrap();
        let mut s = Server::new(dir.clone());
        assert!(!call(&mut s, "import_bpmn", json!({"path":"in.bpmn"})).0);
        let (err, out) = call(&mut s, "get_bpmn_docs", json!({}));
        assert!(!err, "{out}");
        let docs: Value = serde_json::from_str(&out).unwrap();
        assert!(docs["processes"].as_array().unwrap().iter().any(|p| p["id"] == "Process_Shop" && p["documentation"].as_str().unwrap_or("").contains("Handles one order")), "{out}");
        let task = docs["elements"].as_array().unwrap().iter().find(|e| e["id"] == "Task_Check").unwrap()["shape"].as_str().unwrap().to_string();
        let lane = docs["elements"].as_array().unwrap().iter().find(|e| e["id"] == "Lane_Sales").unwrap()["shape"].as_str().unwrap().to_string();

        // documentation: process and element, rich HTML subset and plain; clearing works; refused calls leave the revision
        assert!(!call(&mut s, "set_bpmn_documentation", json!({"process":"Process_Shop","text":"The <strong>shop</strong> process.","format":"html"})).0);
        assert!(!call(&mut s, "set_bpmn_documentation", json!({"shape":task,"text":"Check the order."})).0);
        let after_docs = revision(&mut s);
        let (err, out) = call(&mut s, "get_bpmn_docs", json!({"expectedRevision":after_docs}));
        assert!(!err, "{out}");
        let docs: Value = serde_json::from_str(&out).unwrap();
        assert!(docs["processes"].as_array().unwrap().iter().find(|p| p["id"] == "Process_Shop").unwrap()["documentation"].as_str().is_some_and(|text| text.contains("<strong>shop</strong>") && text.contains("process.")));
        assert_eq!(docs["elements"].as_array().unwrap().iter().find(|e| e["id"] == "Task_Check").unwrap()["documentation"], "Check the order.");
        let (err, out) = call(&mut s, "export", json!({"format":"bpmn-doc"}));
        assert!(!err && out.contains("<strong>shop</strong>") && out.contains("Check the order."), "{out}");
        let before_refusal = revision(&mut s);
        assert!(call(&mut s, "set_bpmn_documentation", json!({"text":"nowhere"})).0, "needs shape or process");
        assert!(call(&mut s, "set_bpmn_documentation", json!({"shape":task,"text":"<a href=\"javascript:alert(1)\">x</a>","format":"html"})).0, "unsafe link refused");
        assert_eq!(revision(&mut s), before_refusal, "a refused documentation call changes nothing");
        assert!(!call(&mut s, "set_bpmn_documentation", json!({"shape":task,"text":""})).0);

        // typed attributes: define, sharing, values, validation, errors
        let (err, out) = call(&mut s, "define_bpmn_attribute", json!({"name":"Cost centre","type":"choice","options":["A","B"],"appliesTo":["anyTask"],"description":"Booked to"}));
        assert!(!err, "{out}");
        let cost: Value = serde_json::from_str(&out).unwrap();
        let cost_id = cost["id"].as_str().unwrap().to_string();
        let (err, out) = call(&mut s, "define_bpmn_attribute", json!({"name":"Days","type":"number","min":0,"max":10,"appliesTo":["anyTask"]}));
        assert!(!err, "{out}");
        let days = serde_json::from_str::<Value>(&out).unwrap();
        assert!(!call(&mut s, "define_bpmn_attribute", json!({"name":"Reviewer","type":"text","appliesTo":["lane"]})).0);
        assert!(!call(&mut s, "set_bpmn_attribute_value", json!({"shape":task,"attribute":cost_id,"value":"B"})).0);
        assert!(!call(&mut s, "set_bpmn_attribute_value", json!({"shape":task,"attribute":"Days","value":7.5})).0);
        assert!(!call(&mut s, "set_bpmn_attribute_value", json!({"shape":lane,"attribute":"Reviewer","value":"Ada"})).0);
        assert!(call(&mut s, "set_bpmn_attribute_value", json!({"shape":task,"attribute":"Reviewer","value":"Ada"})).0, "Reviewer does not apply to a task");
        assert!(call(&mut s, "set_bpmn_attribute_value", json!({"shape":task,"attribute":cost_id,"value":"Z"})).0, "not an option");
        assert!(call(&mut s, "set_bpmn_attribute_value", json!({"shape":task,"attribute":"Days","value":11})).0, "above the maximum");
        assert!(call(&mut s, "define_bpmn_attribute", json!({"id":days["id"],"name":"Days","type":"number","max":5,"appliesTo":["anyTask"]})).0, "the stored 7.5 would be invalid");
        let (err, out) = call(&mut s, "get_bpmn_docs", json!({}));
        assert!(!err, "{out}");
        let docs: Value = serde_json::from_str(&out).unwrap();
        let element = docs["elements"].as_array().unwrap().iter().find(|e| e["id"] == "Task_Check").unwrap();
        assert_eq!(element["attributes"][&cost_id], "B");
        assert_eq!(element["attributes"][days["id"].as_str().unwrap()], "7.5");
        assert_eq!(docs["elements"].as_array().unwrap().iter().find(|e| e["id"] == "Lane_Sales").unwrap()["attributes"]["attr_3"], "Ada");

        // export the attribute XML (returned and written), import into another drawing, move and delete
        let (err, xml) = call(&mut s, "export_bpmn_attributes", json!({}));
        assert!(!err && xml.contains("Cost centre") && xml.contains("type=\"number\""), "{xml}");
        let (err, out) = call(&mut s, "export_bpmn_attributes", json!({"path":"out/attributes.xml"}));
        assert!(!err && std::fs::read_to_string(dir.join("out/attributes.xml")).unwrap().contains("Reviewer"), "{out}");
        assert!(call(&mut s, "export_bpmn_attributes", json!({"path":"../attributes.xml"})).0, "outside the root");
        assert!(!call(&mut s, "move_bpmn_attribute", json!({"attribute":cost_id,"delta":1})).0);
        let (err, out) = call(&mut s, "get_bpmn_docs", json!({}));
        assert!(!err, "{out}");
        let docs: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(docs["attributes"][0]["name"], "Days");
        let before_delete = revision(&mut s);
        let (err, out) = call(&mut s, "delete_bpmn_attribute", json!({"attribute":"Reviewer"}));
        assert!(!err && out.contains("Reviewer"), "{out}");
        assert_ne!(revision(&mut s), before_delete);
        let (err, out) = call(&mut s, "get_bpmn_docs", json!({}));
        assert!(!err && !out.contains("Reviewer"), "{out}");
        assert!(call(&mut s, "delete_bpmn_attribute", json!({"attribute":"No such"})).0);

        assert!(!call(&mut s, "new_drawing", json!({})).0);
        assert!(!call(&mut s, "import_bpmn", json!({"path":"in.bpmn"})).0);
        let (err, out) = call(&mut s, "import_bpmn_attributes", json!({"path":"out/attributes.xml"}));
        assert!(!err, "{out}");
        let summary: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(summary["added"], 3, "{out}");
        assert!(call(&mut s, "import_bpmn_attributes", json!({"path":"../attributes.xml"})).0, "outside the root");
        assert!(call(&mut s, "import_bpmn_attributes", json!({"path":"out/missing.xml"})).0, "a missing file is refused");
        // the BPMN file keeps the definitions and values in the extension; the documentation table gains attribute columns
        assert!(!call(&mut s, "set_bpmn_attribute_value", json!({"shape":task,"attribute":"Days","value":3})).0);
        let (err, out) = call(&mut s, "export", json!({"format":"bpmn-csv"}));
        assert!(!err && out.starts_with("Name,Type,Pool / lane,Documentation,Cost centre,Days,Reviewer"), "{out}");
        assert!(!call(&mut s, "export_bpmn", json!({"path":"out/back.bpmn"})).0);
        let text = std::fs::read_to_string(dir.join("out/back.bpmn")).unwrap();
        assert!(text.contains("AttributeDefinitions") && text.contains("AttributeValues") && text.contains("Cost centre"), "{text:.500}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn bpmn_properties_transforms_and_markers_work_over_mcp() {
        const SAMPLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" xmlns:bpmndi="http://www.omg.org/spec/BPMN/20100524/DI" xmlns:dc="http://www.omg.org/spec/DD/20100524/DC" xmlns:di="http://www.omg.org/spec/DD/20100524/DI" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" id="Definitions_1" targetNamespace="https://layoutcraft.invalid/tests/properties">
  <bpmn:message id="Message_Order" name="Order"/>
  <bpmn:process id="Process_Test" name="Test process" isExecutable="false">
    <bpmn:startEvent id="Start" name="Order arrives">
      <bpmn:outgoing>F1</bpmn:outgoing>
      <bpmn:messageEventDefinition id="MessageEventDefinition_1" messageRef="Message_Order"/>
    </bpmn:startEvent>
    <bpmn:userTask id="Task_A" name="Check order">
      <bpmn:incoming>F1</bpmn:incoming>
      <bpmn:outgoing>F2</bpmn:outgoing>
    </bpmn:userTask>
    <bpmn:exclusiveGateway id="Gateway_A" name="In stock?" default="F4">
      <bpmn:incoming>F2</bpmn:incoming>
      <bpmn:outgoing>F3</bpmn:outgoing>
      <bpmn:outgoing>F4</bpmn:outgoing>
    </bpmn:exclusiveGateway>
    <bpmn:serviceTask id="Task_B" name="Pack goods">
      <bpmn:incoming>F3</bpmn:incoming>
      <bpmn:outgoing>F5</bpmn:outgoing>
      <bpmn:standardLoopCharacteristics/>
    </bpmn:serviceTask>
    <bpmn:boundaryEvent id="Timer_B" name="2 days" attachedToRef="Task_B" cancelActivity="false">
      <bpmn:timerEventDefinition id="TimerEventDefinition_1">
        <bpmn:timeDuration xsi:type="bpmn:tFormalExpression">P2D</bpmn:timeDuration>
      </bpmn:timerEventDefinition>
    </bpmn:boundaryEvent>
    <bpmn:endEvent id="End_1" name="Done"><bpmn:incoming>F5</bpmn:incoming></bpmn:endEvent>
    <bpmn:endEvent id="End_2" name="Rejected"><bpmn:incoming>F4</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="F1" sourceRef="Start" targetRef="Task_A"/>
    <bpmn:sequenceFlow id="F2" sourceRef="Task_A" targetRef="Gateway_A"/>
    <bpmn:sequenceFlow id="F3" name="yes" sourceRef="Gateway_A" targetRef="Task_B">
      <bpmn:conditionExpression xsi:type="bpmn:tFormalExpression">stock &gt; 0</bpmn:conditionExpression>
    </bpmn:sequenceFlow>
    <bpmn:sequenceFlow id="F4" name="no" sourceRef="Gateway_A" targetRef="End_2"/>
    <bpmn:sequenceFlow id="F5" sourceRef="Task_B" targetRef="End_1"/>
  </bpmn:process>
  <bpmndi:BPMNDiagram id="Diagram_1" name="Test">
    <bpmndi:BPMNPlane id="Plane_1" bpmnElement="Process_Test">
      <bpmndi:BPMNShape id="Shape_Start" bpmnElement="Start"><dc:Bounds x="70" y="140" width="36" height="36"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_Task_A" bpmnElement="Task_A"><dc:Bounds x="160" y="120" width="100" height="80"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_Gateway_A" bpmnElement="Gateway_A" isMarkerVisible="true"><dc:Bounds x="300" y="130" width="50" height="50"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_Task_B" bpmnElement="Task_B"><dc:Bounds x="420" y="120" width="100" height="80"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_Timer_B" bpmnElement="Timer_B"><dc:Bounds x="452" y="192" width="36" height="36"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_End_1" bpmnElement="End_1"><dc:Bounds x="600" y="140" width="36" height="36"/></bpmndi:BPMNShape>
      <bpmndi:BPMNShape id="Shape_End_2" bpmnElement="End_2"><dc:Bounds x="600" y="40" width="36" height="36"/></bpmndi:BPMNShape>
      <bpmndi:BPMNEdge id="Edge_F1" bpmnElement="F1"><di:waypoint x="106" y="158"/><di:waypoint x="160" y="160"/></bpmndi:BPMNEdge>
      <bpmndi:BPMNEdge id="Edge_F2" bpmnElement="F2"><di:waypoint x="260" y="160"/><di:waypoint x="300" y="155"/></bpmndi:BPMNEdge>
      <bpmndi:BPMNEdge id="Edge_F3" bpmnElement="F3"><di:waypoint x="325" y="180"/><di:waypoint x="420" y="160"/></bpmndi:BPMNEdge>
      <bpmndi:BPMNEdge id="Edge_F4" bpmnElement="F4"><di:waypoint x="325" y="130"/><di:waypoint x="600" y="58"/></bpmndi:BPMNEdge>
      <bpmndi:BPMNEdge id="Edge_F5" bpmnElement="F5"><di:waypoint x="520" y="160"/><di:waypoint x="600" y="158"/></bpmndi:BPMNEdge>
    </bpmndi:BPMNPlane>
  </bpmndi:BPMNDiagram>
</bpmn:definitions>
"#;
        let dir = std::env::temp_dir().join(format!("lc-bpmnprops-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("in.bpmn"), SAMPLE).unwrap();
        let mut s = Server::new(dir.clone());
        assert!(!call(&mut s, "import_bpmn", json!({"path":"in.bpmn"})).0);
        let (err, out) = call(&mut s, "get_bpmn_docs", json!({}));
        assert!(!err, "{out}");
        let docs: Value = serde_json::from_str(&out).unwrap();
        let shape = |id: &str| docs["elements"].as_array().unwrap().iter().find(|e| e["id"] == id).unwrap()["shape"].as_str().unwrap().to_string();
        let task = shape("Task_A");
        let gateway = shape("Gateway_A");
        let flow_s3 = shape("F3");
        let flow_s4 = shape("F4");
        let start = shape("Start");

        let (err, out) = call(&mut s, "get_bpmn_properties", json!({"shape":task}));
        assert!(!err, "{out}");
        let task_props: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(task_props["category"], "task");
        assert_eq!(task_props["values"]["taskKind"], "userTask");
        assert_eq!(task_props["outgoing"][0]["id"], "F2");
        let before = revision(&mut s);
        assert!(call(&mut s, "get_bpmn_properties", json!({"shape":task,"expectedRevision":"not-a-revision"})).0, "a stale revision is refused");
        assert_eq!(revision(&mut s), before);

        // set properties and transform in one call; the result has the new shape id and changed
        let (err, out) = call(&mut s, "set_bpmn_properties", json!({"shape":task,"properties":{"taskKind":"serviceTask"}}));
        assert!(!err, "{out}");
        let changed: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(changed["changed"], true);
        assert_eq!(changed["values"]["taskKind"], "serviceTask");
        let service = changed["shape"].as_str().unwrap().to_string();
        assert_ne!(service, task);
        let (err, out) = call(&mut s, "transform_bpmn_element", json!({"shape":service,"action":"loop","value":"parallel"}));
        assert!(!err, "{out}");
        let looped: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(looped["changed"], true);
        assert_eq!(looped["values"]["loop"], "parallel");
        let service = looped["shape"].as_str().unwrap().to_string();
        let (err, out) = call(&mut s, "transform_bpmn_element", json!({"shape":service,"action":"toCallActivity"}));
        assert!(!err, "{out}");
        let call_activity: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(call_activity["category"], "callActivity");
        assert_eq!(call_activity["changed"], true);
        let call_shape = call_activity["shape"].as_str().unwrap().to_string();
        let (err, out) = call(&mut s, "set_bpmn_properties", json!({"shape":call_shape,"properties":{"callTarget":"Process_Test"}}));
        assert!(!err, "{out}");
        let called: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(called["values"]["callTarget"], "Process_Test");
        assert!(called["callTargets"].as_array().unwrap().iter().any(|target| target["id"] == "Process_Test"));

        // the reference picker and event transform over MCP
        let (err, out) = call(&mut s, "get_bpmn_properties", json!({"shape":start}));
        assert!(!err, "{out}");
        let start_props: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(start_props["values"]["eventSign"], "message");
        assert_eq!(start_props["values"]["reference"], "Message_Order");
        assert!(start_props["references"]["message"].as_array().unwrap().iter().any(|r| r["name"] == "Order"));
        let (err, out) = call(&mut s, "transform_bpmn_element", json!({"shape":start,"action":"eventPosition","value":"intermediateThrow"}));
        assert!(!err, "{out}");
        let thrown: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(thrown["values"]["eventPosition"], "intermediateThrow");
        let thrown_shape = thrown["shape"].as_str().unwrap().to_string();
        let (err, out) = call(&mut s, "transform_bpmn_element", json!({"shape":thrown_shape,"action":"eventSign","value":"timer"}));
        assert!(err, "a timer sign is not available on a throw event: {out}");
        let before_refusal = revision(&mut s);
        assert!(call(&mut s, "set_bpmn_properties", json!({"shape":thrown_shape,"properties":{"eventSign":"timer"}})).0);
        assert!(call(&mut s, "transform_bpmn_element", json!({"shape":thrown_shape,"action":"nonsense"})).0);
        assert!(call(&mut s, "transform_bpmn_element", json!({"shape":thrown_shape,"action":"eventSign","value":"timer"})).0);
        assert_eq!(revision(&mut s), before_refusal, "a refused transform leaves nothing changed");

        // the default flow and condition, and Check Process sees the rows
        let (err, out) = call(&mut s, "set_bpmn_properties", json!({"shape":flow_s3,"properties":{"condition":"stock >= 1","default":true}}));
        assert!(!err, "{out}");
        let flow: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(flow["values"]["condition"], "stock >= 1");
        assert_eq!(flow["values"]["default"], true);
        let (err, out) = call(&mut s, "get_bpmn_properties", json!({"shape":gateway}));
        assert!(!err, "{out}");
        let gateway_props: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(gateway_props["values"]["defaultFlow"], "F3");
        let (err, out) = call(&mut s, "get_bpmn_properties", json!({"shape":flow_s4}));
        assert!(!err, "{out}");
        let old_default: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(old_default["values"]["default"], false, "the previous default flow lost the mark");
        let (err, out) = call(&mut s, "check_bpmn", json!({}));
        assert!(!err, "{out}");
        let issues: Value = serde_json::from_str(&out).unwrap();
        assert!(!issues.as_array().unwrap().iter().any(|issue| issue["rule"] == "default-flow"), "{out}");
        assert!(!issues.as_array().unwrap().iter().any(|issue| issue["rule"] == "gateway-condition" && issue["message"].as_str().unwrap_or("").contains("F3")), "F3 is now the default flow and is not reported: {out}");
        assert!(call(&mut s, "set_bpmn_properties", json!({"shape":task,"properties":{"condition":"x > 1"}})).0, "a task cannot have a condition");
        assert!(call(&mut s, "set_bpmn_properties", json!({"shape":gateway,"properties":{"loop":"standard"}})).0, "a gateway has no loop");
        assert!(call(&mut s, "set_bpmn_properties", json!({"shape":gateway,"properties":{"unknown":"x"}})).0, "unknown property refused");

        assert!(!call(&mut s, "new_drawing", json!({})).0);
        let (err, out) = call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":1,"x1":2,"y1":2}));
        assert!(!err, "{out}");
        let other_id = serde_json::from_str::<Value>(&out).unwrap()["id"].as_str().unwrap().to_string();
        let (err, out) = call(&mut s, "get_bpmn_properties", json!({"shape":other_id}));
        assert!(!err && out.contains("\"bpmn\": false"), "{out}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn bpmn_performers_work_over_mcp() {
        let dir = std::env::temp_dir().join(format!("lc-bpmnperformers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/public/bpmn/order-process.bpmn"), dir.join("in.bpmn")).unwrap();
        let mut s = Server::new(dir.clone());
        assert!(!call(&mut s, "import_bpmn", json!({"path":"in.bpmn"})).0);
        let (err, out) = call(&mut s, "get_bpmn_docs", json!({}));
        assert!(!err, "{out}");
        let docs: Value = serde_json::from_str(&out).unwrap();
        let shape = |id: &str| docs["elements"].as_array().unwrap().iter().find(|e| e["id"] == id).unwrap()["shape"].as_str().unwrap().to_string();
        let task = shape("Task_Check");
        let gateway = shape("Gateway_Stock");
        let (err, out) = call(&mut s, "get_bpmn_performers", json!({}));
        assert!(!err, "{out}");
        let page: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(page["definitions"].as_array().unwrap().len(), 0);
        assert!(page["processes"].as_array().unwrap().iter().any(|p| p["id"] == "Process_Shop"), "{out}");
        assert!(page["elements"].as_array().unwrap().iter().any(|e| e["id"] == "Task_Check" && e["activity"] == true), "{out}");
        assert!(page["elements"].as_array().unwrap().iter().any(|e| e["id"] == "Gateway_Stock" && e["activity"] == false), "{out}");

        let (err, out) = call(&mut s, "define_bpmn_performer", json!({"name":"Buyer","kind":"role","description":"Places orders"}));
        assert!(!err, "{out}");
        let buyer: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(buyer["kind"], "role");
        let (err, out) = call(&mut s, "define_bpmn_performer", json!({"name":"Warehouse","kind":"entity"}));
        assert!(!err, "{out}");
        let warehouse: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(warehouse["kind"], "entity");
        let before = revision(&mut s);
        assert!(call(&mut s, "define_bpmn_performer", json!({"name":"buyer","kind":"role"})).0, "names are unique without case");
        assert!(call(&mut s, "define_bpmn_performer", json!({"name":"Team","kind":"group"})).0, "kind must be role or entity");
        assert_eq!(revision(&mut s), before, "refused definitions change nothing");

        let buyer_id = buyer["id"].as_str().unwrap();
        let warehouse_id = warehouse["id"].as_str().unwrap();
        assert!(!call(&mut s, "set_bpmn_process_performers", json!({"process":"Process_Shop","performers":[buyer_id, warehouse_id]})).0);
        assert!(!call(&mut s, "set_bpmn_element_performers", json!({"shape":task,"performers":[buyer_id]})).0);
        let (err, out) = call(&mut s, "get_bpmn_performers", json!({}));
        assert!(!err, "{out}");
        let page: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(page["defaultResources"].as_array().unwrap().len(), 2, "definitions are the default simulation resources");
        assert_eq!(page["processes"].as_array().unwrap().iter().find(|p| p["id"] == "Process_Shop").unwrap()["performers"], json!([buyer_id, warehouse_id]));
        assert_eq!(page["elements"].as_array().unwrap().iter().find(|e| e["id"] == "Task_Check").unwrap()["performers"], json!([buyer_id]));
        let before = revision(&mut s);
        assert!(call(&mut s, "set_bpmn_element_performers", json!({"shape":gateway,"performers":[buyer_id]})).0, "a gateway is not an activity");
        assert!(call(&mut s, "set_bpmn_element_performers", json!({"shape":task,"performers":["missing"]})).0, "unknown performer");
        assert!(call(&mut s, "set_bpmn_process_performers", json!({"performers":7})).0, "performers must be a list");
        assert_eq!(revision(&mut s), before, "refused assignments change nothing");

        // the documentation table and the BPMN file carry performers
        let (err, out) = call(&mut s, "export", json!({"format":"bpmn-csv"}));
        assert!(!err && out.starts_with("Name,Type,Pool / lane,Documentation,Performers\r\n") && out.contains("Buyer (Role)"), "{out}");
        assert!(!call(&mut s, "export_bpmn", json!({"path":"out/back.bpmn"})).0);
        let text = std::fs::read_to_string(dir.join("out/back.bpmn")).unwrap();
        assert!(text.contains(&format!("resource id=\"{buyer_id}\"")) && text.contains("resourceRef") && text.contains("lcd:kind=\"role\""), "{text:.600}");

        // order and removal
        assert!(!call(&mut s, "move_bpmn_performer", json!({"performer":buyer_id,"delta":1})).0);
        assert!(call(&mut s, "move_bpmn_performer", json!({"performer":buyer_id,"delta":"x"})).0, "delta must be a number");
        let (err, out) = call(&mut s, "get_bpmn_performers", json!({}));
        assert!(!err, "{out}");
        let page: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(page["definitions"][0]["id"], warehouse_id);
        let (err, out) = call(&mut s, "delete_bpmn_performer", json!({"performer":buyer_id}));
        assert!(!err && out.contains("Buyer"), "{out}");
        let (err, out) = call(&mut s, "get_bpmn_performers", json!({}));
        assert!(!err, "{out}");
        let page: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(page["definitions"].as_array().unwrap().len(), 1);
        assert_eq!(page["elements"].as_array().unwrap().iter().find(|e| e["id"] == "Task_Check").unwrap()["performers"], json!([]));
        assert!(call(&mut s, "delete_bpmn_performer", json!({"performer":"No such"})).0);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn bpmn_calendars_work_over_mcp() {
        let mut s = Server::new(std::env::temp_dir());
        assert!(!call(&mut s, "new_drawing", json!({})).0);
        let (err, out) = call(&mut s, "get_bpmn_calendars", json!({}));
        assert!(!err, "{out}");
        let page: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(page["definitions"].as_array().unwrap().len(), 0);
        assert!(page["defaultCalendar"].is_null());
        let (err, out) = call(
            &mut s,
            "define_bpmn_calendar",
            json!({"name": "Day shift", "description": "Office hours", "availability": "Mo-Fr 08:00-17:00"}),
        );
        assert!(!err, "{out}");
        let day: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(day["name"], "Day shift");
        assert_eq!(day["availability"], "Mo-Fr 08:00-17:00");
        let day_id = day["id"].as_str().expect("calendar id").to_string();
        let (err, out) = call(&mut s, "define_bpmn_calendar", json!({"name": "Night shift", "availability": "Mo-Su 18:00-23:00"}));
        assert!(!err, "{out}");
        let night: Value = serde_json::from_str(&out).unwrap();
        let night_id = night["id"].as_str().expect("calendar id").to_string();
        let before = revision(&mut s);
        assert!(call(&mut s, "define_bpmn_calendar", json!({"name": "day shift", "availability": "Daily 09:00-12:00"})).0, "names are unique without case");
        assert!(call(&mut s, "define_bpmn_calendar", json!({"name": "Broken", "availability": "Mo 25:00-26:00"})).0, "invalid availability is refused");
        assert!(call(&mut s, "define_bpmn_calendar", json!({"name": "Missing"})).0, "availability is required");
        assert!(call(&mut s, "set_bpmn_default_calendar", json!({"calendar": "No such"})).0, "an unknown default is refused");
        assert_eq!(revision(&mut s), before, "refused calendar calls change nothing");

        assert!(!call(&mut s, "set_bpmn_default_calendar", json!({"calendar": "Day shift"})).0);
        let (err, out) = call(&mut s, "get_bpmn_calendars", json!({}));
        assert!(!err, "{out}");
        let page: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(page["defaultCalendar"], day_id);
        let (err, out) = call(&mut s, "define_bpmn_performer", json!({"name": "Doctor", "kind": "role", "calendar": "Day shift"}));
        assert!(!err, "{out}");
        let (err, out) = call(
            &mut s,
            "define_bpmn_calendar",
            json!({"id": day_id, "name": "Day shift", "availability": "Mo-Fr 08:00-17:00; Holidays 2026-12-25"}),
        );
        assert!(!err, "{out}");
        let updated: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(updated["availability"], "Mo-Fr 08:00-17:00; Holidays 2026-12-25");
        let (err, out) = call(&mut s, "delete_bpmn_calendar", json!({"calendar": day_id}));
        assert!(!err && out.contains("Day shift"), "{out}");
        let (err, out) = call(&mut s, "get_bpmn_calendars", json!({}));
        assert!(!err, "{out}");
        let page: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(page["definitions"].as_array().unwrap().len(), 1);
        assert_eq!(page["definitions"][0]["id"], night_id);
        assert!(page["defaultCalendar"].is_null(), "deleting the default clears it");
        let (err, out) = call(&mut s, "get_bpmn_performers", json!({}));
        assert!(!err, "{out}");
        let performers: Value = serde_json::from_str(&out).unwrap();
        assert!(performers["definitions"][0].get("calendar").is_none(), "deleting the calendar clears the performer reference");
        assert!(!call(&mut s, "set_bpmn_default_calendar", json!({"calendar": "Night shift"})).0);
        assert!(!call(&mut s, "set_bpmn_default_calendar", json!({"calendar": ""})).0);
        let (err, out) = call(&mut s, "get_bpmn_calendars", json!({}));
        assert!(!err, "{out}");
        assert!(serde_json::from_str::<Value>(&out).unwrap()["defaultCalendar"].is_null());
        assert!(call(&mut s, "delete_bpmn_calendar", json!({"calendar": "No such"})).0);
        assert!(call(&mut s, "set_bpmn_default_calendar", json!({"calendar": 7})).0, "calendar must be text");
    }

    #[test]
    fn bpmn_scenarios_and_replications_work_over_mcp() {
        let dir = std::env::temp_dir().join(format!("lc-bpmnscenarios-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let bpmn = r#"<?xml version="1.0" encoding="UTF-8"?>
<bpmn:definitions xmlns:bpmn="http://www.omg.org/spec/BPMN/20100524/MODEL" id="defs" targetNamespace="http://example.test/sim">
  <bpmn:process id="p1" isExecutable="false">
    <bpmn:startEvent id="start"><bpmn:outgoing>f0</bpmn:outgoing></bpmn:startEvent>
    <bpmn:task id="work"><bpmn:incoming>f0</bpmn:incoming><bpmn:outgoing>f1</bpmn:outgoing></bpmn:task>
    <bpmn:endEvent id="end"><bpmn:incoming>f1</bpmn:incoming></bpmn:endEvent>
    <bpmn:sequenceFlow id="f0" sourceRef="start" targetRef="work"/>
    <bpmn:sequenceFlow id="f1" sourceRef="work" targetRef="end"/>
  </bpmn:process>
</bpmn:definitions>
"#;
        std::fs::write(dir.join("in.bpmn"), bpmn).unwrap();
        let mut s = Server::new(dir.clone());
        assert!(!call(&mut s, "import_bpmn", json!({"path":"in.bpmn"})).0);
        let docs: Value = serde_json::from_str(&call(&mut s, "get_bpmn_docs", json!({})).1).unwrap();
        let shape = |id: &str| docs["elements"].as_array().unwrap().iter().find(|e| e["id"] == id).unwrap()["shape"].as_str().unwrap().to_string();
        let start = shape("start");
        let task = shape("work");
        assert!(!call(&mut s, "set_shape_data", json!({"id":start,"name":"SIM_TriggerCount","value":"1"})).0);
        assert!(!call(&mut s, "set_shape_data", json!({"id":task,"name":"SIM_Duration","value":"10 min"})).0);
        assert!(!call(&mut s, "set_shape_data", json!({"id":task,"name":"SIM_Resource","value":"Doctor"})).0);
        let (err, made) = call(
            &mut s,
            "define_bpmn_performer",
            json!({"name": "Doctor", "kind": "role", "resourceCount": 1, "resourceFixedCost": 10, "resourceHourlyCost": 60}),
        );
        assert!(!err, "{made}");

        let (err, out) = call(&mut s, "get_bpmn_scenarios", json!({}));
        assert!(!err, "{out}");
        assert_eq!(serde_json::from_str::<Value>(&out).unwrap()["definitions"].as_array().unwrap().len(), 0);
        let (err, out) = call(
            &mut s,
            "define_bpmn_scenario",
            json!({
                "name": "Fast",
                "description": "Shorter work",
                "level": "resources",
                "seed": 5,
                "replications": 2,
                "overrides": {"work": {"SIM_Duration": "5 min"}}
            }),
        );
        assert!(!err, "{out}");
        let fast: Value = serde_json::from_str(&out).unwrap();
        let fast_id = fast["id"].as_str().unwrap().to_string();
        assert_eq!(fast["overrides"]["work"]["SIM_Duration"], "5 min");
        let (err, out) = call(
            &mut s,
            "define_bpmn_scenario",
            json!({"name": "Slow", "level": "resources", "overrides": {"work": {"SIM_Duration": "8 min"}}}),
        );
        assert!(!err, "{out}");
        let slow: Value = serde_json::from_str(&out).unwrap();
        let slow_id = slow["id"].as_str().unwrap().to_string();
        let before = revision(&mut s);
        assert!(call(&mut s, "define_bpmn_scenario", json!({"name": "fast"})).0, "names are unique without case");
        assert!(call(&mut s, "define_bpmn_scenario", json!({"name": "Bad", "level": "speed"})).0, "level is validated");
        assert!(call(&mut s, "define_bpmn_scenario", json!({"name": "Bad", "overrides": {"work": {"SIM_Speed": "x"}}})).0, "override rows are validated");
        assert!(call(&mut s, "duplicate_bpmn_scenario", json!({"scenario": "Fast", "name": "slow"})).0, "copy names are unique");
        assert!(call(&mut s, "simulate_page", json!({"scenario": "No such"})).0, "an unknown scenario is refused");
        assert!(call(&mut s, "simulate_page", json!({"replications": 0})).0, "replications must be at least 1");
        assert_eq!(revision(&mut s), before, "refused scenario calls change nothing");

        // The scenario supplies level, seed, replications and the duration override: two runs at seed 5 and 6.
        let (err, out) = call(&mut s, "simulate_page", json!({"scenario": "Fast"}));
        assert!(!err, "{out}");
        let out: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(out["level"], "resources");
        assert_eq!(out["seed"], 5);
        assert_eq!(out["scenario"], "Fast");
        assert_eq!(out["replications"], 2);
        assert_eq!(out["runs"].as_array().unwrap().iter().map(|run| run["seed"].as_u64().unwrap()).collect::<Vec<_>>(), vec![5, 6]);
        assert!(out["runs"].as_array().unwrap().iter().all(|run| run["results"]["makespan"] == 5.0));
        assert_eq!(out["aggregate"]["runs"], 2);
        assert_eq!(out["aggregate"]["makespan"]["mean"], 5.0);
        assert_eq!(out["aggregate"]["makespan"]["sum"], 10.0);
        assert_eq!(out["aggregate"]["throughputMean"]["mean"], 5.0);
        assert_eq!(out["aggregate"]["totalWait"]["sum"], 0.0);
        assert_eq!(out["aggregate"]["totalCost"]["mean"], 15.0);
        assert_eq!(out["aggregate"]["totalCost"]["sum"], 30.0);
        assert_eq!(out["aggregate"]["activities"]["work"]["serviceMean"]["mean"], 5.0);
        assert_eq!(out["aggregate"]["resources"]["perf_1"]["utilization"]["mean"], 100.0);

        let (err, out) = call(&mut s, "simulate_page", json!({"scenario": "Slow"}));
        assert!(!err, "{out}");
        let out: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(out["replications"], 1);
        assert_eq!(out["runs"][0]["results"]["makespan"], 8.0);
        assert_eq!(out["aggregate"]["totalCost"]["mean"], 18.0);

        // Replications without a scenario run the base drawing at seeds 3 and 4.
        let (err, out) = call(&mut s, "simulate_page", json!({"level":"time","seed":3,"replications":2}));
        assert!(!err, "{out}");
        let out: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(out["level"], "time");
        assert_eq!(out["replications"], 2);
        assert_eq!(out["runs"][0]["seed"], 3);
        assert_eq!(out["runs"][1]["seed"], 4);
        assert_eq!(out["aggregate"]["makespan"]["mean"], 10.0);
        assert!(out["aggregate"]["totalCost"].is_null());
        assert_eq!(out["aggregate"]["resources"].as_object().unwrap().len(), 0);

        // Duplicate copies the overrides; update keeps the id; delete removes the scenario.
        let (err, out) = call(&mut s, "duplicate_bpmn_scenario", json!({"scenario": fast_id}));
        assert!(!err, "{out}");
        let copy: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(copy["name"], "Fast copy");
        assert_eq!(copy["overrides"]["work"]["SIM_Duration"], "5 min");
        let (err, out) = call(&mut s, "define_bpmn_scenario", json!({"id": slow_id.clone(), "name": "Slow", "overrides": {"work": {"SIM_Duration": "7 min"}}}));
        assert!(!err, "{out}");
        assert_eq!(serde_json::from_str::<Value>(&out).unwrap()["id"], slow_id);
        let (err, out) = call(&mut s, "simulate_page", json!({"scenario": slow_id}));
        assert!(!err, "{out}");
        assert_eq!(serde_json::from_str::<Value>(&out).unwrap()["runs"][0]["results"]["makespan"], 7.0);
        let (err, out) = call(&mut s, "get_bpmn_scenarios", json!({}));
        assert!(!err, "{out}");
        assert_eq!(serde_json::from_str::<Value>(&out).unwrap()["definitions"].as_array().unwrap().len(), 3);
        let (err, out) = call(&mut s, "delete_bpmn_scenario", json!({"scenario": "Fast copy"}));
        assert!(!err && out.contains("Fast copy"), "{out}");
        assert!(call(&mut s, "delete_bpmn_scenario", json!({"scenario": "Fast copy"})).0);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_bizagi_bpm_file_is_drawn_through_import_bpmn() {
        let dir = std::env::temp_dir().join(format!("lc-bpm-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/public/bpm/minimal.bpm"), dir.join("in.bpm")).unwrap();
        let mut s = Server::new(dir.clone());
        let (err, out) = call(&mut s, "import_bpmn", json!({"path":"in.bpm"}));
        assert!(!err, "{out}");
        let out: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(out["pages"].as_u64(), Some(1), "{out}");
        assert!(out["shapes"].as_u64().unwrap() >= 4 && out["connectors"].as_u64() == Some(2), "{out}");
        assert!(out["losses"].as_array().is_some_and(|l| l.iter().any(|line| line.as_str().is_some_and(|t| t.contains("Bizagi")))), "the version note is in losses: {out}");
        let (err, out) = call(&mut s, "export_bpmn", json!({"path":"out/from-bpm.bpmn"}));
        assert!(!err, "{out}");
        let text = std::fs::read_to_string(dir.join("out/from-bpm.bpmn")).unwrap();
        assert!(text.contains("Do the work"), "the task name is in the exported .bpmn");
        assert!(call(&mut s, "import_bpmn", json!({"path":"../in.bpm"})).0, "outside the root");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn import_dot_draws_a_new_page_reports_losses_and_stays_below_the_root() {
        let mut s = Server::new(std::env::temp_dir());
        let (err, out) = call(&mut s, "import_dot", json!({"text":"digraph { a -> b [color=red]; b -> c }","name":"G"}));
        assert!(!err, "{out}");
        let out: Value = serde_json::from_str(&out).unwrap();
        assert_eq!((out["nodes"].as_u64(), out["connectors"].as_u64()), (Some(3), Some(2)));
        assert!(out["losses"].as_array().is_some_and(|l| !l.is_empty()), "the colour is reported");
        assert!(call(&mut s, "import_dot", json!({"text":"flowchart TD\nA-->B"})).0, "other text is refused");
        assert!(call(&mut s, "import_dot", json!({"path":"../g.dot"})).0, "outside the root");
        assert!(call(&mut s, "import_dot", json!({})).0);
    }

    #[test]
    fn export_mermaid_writes_the_page_as_flowchart_text_or_a_file_below_the_root() {
        let dir = std::env::temp_dir().join(format!("lc-mcp-mermaid-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Server::new(dir.clone());
        let (err, out) = call(&mut s, "import_mermaid", json!({"text":"flowchart TD\nA[Start] --> B[End]"}));
        assert!(!err, "{out}");
        let (err, text) = call(&mut s, "export", json!({"format":"mermaid","page":1}));
        assert!(!err, "{text}");
        assert!(text.starts_with("flowchart TD") && text.contains("Start") && text.contains("End"), "{text}");
        let (err, out) = call(&mut s, "export", json!({"format":"mermaid","page":1,"path":"flow.mmd"}));
        assert!(!err && out.starts_with("wrote flow.mmd"), "{out}");
        let text = std::fs::read_to_string(dir.join("flow.mmd")).unwrap();
        assert!(text.starts_with("flowchart TD") && text.contains("Start"), "{text}");
        // DOT and GraphML write the same page: nodes with their labels and shapes, glued connectors as edges
        let (err, dot) = call(&mut s, "export", json!({"format":"dot","page":1}));
        assert!(!err && dot.starts_with("digraph G {") && dot.contains("Start") && dot.contains("->"), "{dot}");
        let (err, out) = call(&mut s, "export", json!({"format":"dot","page":1,"path":"flow.dot"}));
        assert!(!err && out.starts_with("wrote flow.dot"), "{out}");
        assert!(std::fs::read_to_string(dir.join("flow.dot")).unwrap().starts_with("digraph G {"));
        let (err, graphml) = call(&mut s, "export", json!({"format":"graphml","page":1}));
        assert!(!err && graphml.contains("<graphml") && graphml.contains(">Start<") && graphml.contains("<edge "), "{graphml}");
        let (err, out) = call(&mut s, "export", json!({"format":"graphml","page":1,"path":"flow.graphml"}));
        assert!(!err && out.starts_with("wrote flow.graphml"), "{out}");
        assert!(std::fs::read_to_string(dir.join("flow.graphml")).unwrap().contains("<graphml"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_graphml_draws_a_new_page_reports_losses_and_stays_below_the_root() {
        let graphml = r##"<graphml xmlns="http://graphml.graphdrawing.org/xmlns"><key id="d0" for="node" attr.name="label"/><key id="d1" for="node" attr.name="colour"/><graph edgedefault="directed"><node id="a"><data key="d0">Start</data><data key="d1">red</data></node><node id="b"/><edge source="a" target="b"/></graph></graphml>"##;
        let mut s = Server::new(std::env::temp_dir());
        let (err, out) = call(&mut s, "import_graphml", json!({"text":graphml,"name":"G"}));
        assert!(!err, "{out}");
        let out: Value = serde_json::from_str(&out).unwrap();
        assert_eq!((out["nodes"].as_u64(), out["connectors"].as_u64()), (Some(2), Some(1)));
        assert!(out["losses"].as_array().is_some_and(|l| l.iter().any(|line| line.as_str().is_some_and(|t| t.contains("colour")))), "the colour data is reported: {out}");
        assert!(call(&mut s, "import_graphml", json!({"text":"digraph { a -> b }"})).0, "other text is refused");
        assert!(call(&mut s, "import_graphml", json!({"path":"../g.graphml"})).0, "outside the root");
        assert!(call(&mut s, "import_graphml", json!({})).0);
    }

    #[test]
    fn export_pptx_writes_a_presentation_below_the_root_only() {
        let dir = std::env::temp_dir().join(format!("lc-mcp-pptx-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Server::new(dir.clone());
        let (err, out) = call(&mut s, "export", json!({"format":"pptx","path":"talk.pptx"}));
        assert!(!err, "{out}");
        assert!(out.contains("one slide per page"), "{out}");
        assert_eq!(&std::fs::read(dir.join("talk.pptx")).unwrap()[..2], b"PK");
        assert!(call(&mut s, "export", json!({"format":"pptx"})).0, "needs a path");
        assert!(call(&mut s, "export", json!({"format":"pptx","path":"../x.pptx"})).0, "outside the root");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn set_line_jumps_reads_and_changes_the_page_settings() {
        let mut s = Server::new(std::env::temp_dir());
        let read: Value = serde_json::from_str(&call(&mut s, "set_line_jumps", json!({})).1).unwrap();
        let (err, out) = call(&mut s, "set_line_jumps", json!({"code":2,"style":3,"factorX":1.5}));
        assert!(!err, "{out}");
        let now: Value = serde_json::from_str(&out).unwrap();
        assert_eq!((now["code"].as_i64(), now["style"].as_i64(), now["factorX"].as_f64()), (Some(2), Some(3), Some(1.5)));
        assert_eq!(now["factorY"], read["factorY"], "what is not named stays");
        assert!(call(&mut s, "set_line_jumps", json!({"code":9})).0, "out of range is refused");
        let again: Value = serde_json::from_str(&call(&mut s, "set_line_jumps", json!({})).1).unwrap();
        assert_eq!(again["code"], 2, "the refused change changed nothing");
    }

    #[test]
    fn shape_tip_reads_writes_and_removes_the_hover_tip() {
        let mut s = Server::new(std::env::temp_dir());
        let (err, out) = call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":1,"x1":3,"y1":2,"text":"Box"}));
        assert!(!err, "{out}");
        let id = serde_json::from_str::<Value>(&out).unwrap()["id"].as_str().unwrap().to_string();
        let call_tip = |s: &mut Server, args: Value| -> (bool, Value) {
            let (err, out) = call(s, "shape_tip", args);
            (err, serde_json::from_str(&out).unwrap_or(Value::String(out)))
        };
        let (err, read) = call_tip(&mut s, json!({"shape": id}));
        assert!(!err && read["tip"] == "", "{read}");
        let (err, set) = call_tip(&mut s, json!({"shape": id, "text": "Opens the form"}));
        assert!(!err && set["tip"] == "Opens the form", "{set}");
        let (_, read) = call_tip(&mut s, json!({"shape": id}));
        assert_eq!(read["tip"], "Opens the form", "the tip is read back");
        let (err, cleared) = call_tip(&mut s, json!({"shape": id, "text": ""}));
        assert!(!err && cleared["tip"] == "", "an empty text removes the tip: {cleared}");
        assert!(call(&mut s, "shape_tip", json!({"shape": "no-such-shape"})).0, "an unknown shape is refused");
        assert!(call(&mut s, "shape_tip", json!({"shape": id, "text": 5})).0, "a number is not text");
        assert!(call(&mut s, "shape_tip", json!({})).0, "shape is required");
    }

    #[test]
    fn every_listed_tool_is_implemented() {
        let list: Value = serde_json::from_str(TOOLS_LIST).unwrap();
        let mut s = Server::new(std::env::temp_dir());
        for t in list["tools"].as_array().unwrap() {
            let (_, text) = call(&mut s, t["name"].as_str().unwrap(), json!({}));
            assert!(!text.contains("not in the native server yet") && !text.starts_with("unknown tool"), "{}: {text}", t["name"]);
        }
        assert!(call(&mut s, "no_such_tool", json!({})).1.starts_with("unknown tool"));
    }

    /// The model JSON is LayoutCraft's own file: saved, it opens again with the shape and its text.
    #[test]
    fn a_model_json_file_saves_and_opens_again() {
        let root = std::env::temp_dir().join(format!("lcmcp-model-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let mut s = Server::new(root.clone());
        assert!(!call(&mut s, "new_drawing", json!({})).0);
        assert!(!call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":1,"x1":3,"y1":2,"text":"Kept"})).0);
        let (err, text) = call(&mut s, "save", json!({"path":"plan.layoutcraft.json"}));
        assert!(!err, "{text}");
        assert!(!call(&mut s, "new_drawing", json!({})).0);
        let (err, text) = call(&mut s, "open", json!({"path":"plan.layoutcraft.json"}));
        assert!(!err && text.contains("model JSON"), "{text}");
        assert!(call(&mut s, "list_shapes", json!({})).1.contains("Kept"));
        assert!(call(&mut s, "save", json!({"path":"package.json"})).0, "another .json file is not written over");
        assert!(call(&mut s, "save", json!({"path":"../plan.layoutcraft.json"})).0, "outside the root");
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// A .dxf below the root opens as a new drawing; one outside the root is refused like any other file.
    #[test]
    fn a_dxf_file_opens_as_a_new_drawing() {
        let root = std::env::temp_dir().join(format!("lcmcp-dxf-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let line = "0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nWalls\n10\n0\n20\n0\n11\n2\n21\n0\n0\nENDSEC\n0\nEOF\n";
        std::fs::write(root.join("plan.dxf"), line).unwrap();
        let mut s = Server::new(root.clone());
        let (err, text) = call(&mut s, "open", json!({"path":"plan.dxf"}));
        assert!(!err && text.contains("DXF") && text.contains("1 shape(s)"), "{text}");
        let shapes: Value = serde_json::from_str(&call(&mut s, "list_shapes", json!({})).1).unwrap();
        assert_eq!(shapes.as_array().unwrap().len(), 1);
        assert!(call(&mut s, "open", json!({"path":"../plan.dxf"})).0, "outside the root");
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// A .vsdx below the root with Visio BPMN Shape Data is mapped to the BPMN stencil when opened, and says so.
    #[test]
    fn a_visio_bpmn_stencil_drawing_is_mapped_when_opened() {
        let root = std::env::temp_dir().join(format!("lcmcp-visio-bpmn-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let mut source = Engine::new();
        source.new_blank(11.0, 8.5, false, "Visio BPMN").unwrap();
        let task = source.draw(0, 1, 2.0, 2.0, 4.0, 3.0).unwrap();
        let row = |name: &str, value: &str| json!({"name": name, "label": name, "value": value, "type": 0}).to_string();
        for (name, value) in [("BpmnElementType", "Sub-Process"), ("BpmnActivityType", "Task"), ("BpmnTaskType", "User")] {
            source.edit(0, 17, &format!("{task}\n{}", row(name, value)), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        }
        source.edit(0, 8, &format!("{task}\nCheck order"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        std::fs::write(root.join("visio.vsdx"), source.export().unwrap()).unwrap();
        let mut s = Server::new(root.clone());
        let (err, text) = call(&mut s, "open", json!({"path": "visio.vsdx"}));
        assert!(!err && text.contains("mapped 1 Visio BPMN shape(s)"), "{text}");
        let (err, exported) = call(&mut s, "export_bpmn", json!({"path": "out/visio.bpmn"}));
        assert!(!err, "{exported}");
        let xml = std::fs::read_to_string(root.join("out/visio.bpmn")).unwrap();
        assert!(xml.contains("userTask"), "{xml}");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn fit_curve_and_background_page_tools() {
        let root = std::env::temp_dir().join(format!("lcmcp-curve-bg-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let mut s = Server::new(root.clone());
        // fit_curve smooths an open polyline in one step; other shapes are refused
        let (err, text) = call(&mut s, "draw_path", json!({"kind":"polyline","points":[[1,1],[3,2],[5,1],[7,2]]}));
        assert!(!err, "{text}");
        let id = serde_json::from_str::<Value>(&text).unwrap()["id"].as_str().unwrap().to_string();
        let before = call(&mut s, "export", json!({"format":"svg"})).1;
        let (err, text) = call(&mut s, "fit_curve", json!({"id":id}));
        assert!(!err, "{text}");
        let after = call(&mut s, "export", json!({"format":"svg"})).1;
        assert_ne!(before, after, "the outline is now a smooth spline");
        assert!(call(&mut s, "fit_curve", json!({"id":"nope"})).0, "no such shape");
        assert!(call(&mut s, "fit_curve", json!({})).0, "an id is required");

        // background pages: list, make, assign, clear, restore
        let info: Value = serde_json::from_str(&call(&mut s, "background_pages", json!({})).1).unwrap();
        assert!(info["backgrounds"].as_array().unwrap().is_empty() && info["assigned"][0].is_null(), "{info}");
        let (err, text) = call(&mut s, "add_page", json!({"name":"Border"}));
        assert!(!err, "{text}");
        let (err, text) = call(&mut s, "make_background_page", json!({"page":1}));
        assert!(!err, "{text}");
        let info: Value = serde_json::from_str(&call(&mut s, "background_pages", json!({})).1).unwrap();
        let backgrounds = info["backgrounds"].as_array().unwrap();
        assert_eq!(backgrounds.len(), 1, "{info}");
        assert_eq!(backgrounds[0]["name"], "Border");
        let bg = backgrounds[0]["id"].as_str().unwrap().to_string();
        assert!(call(&mut s, "set_background_page", json!({"page":0,"background":"nope"})).0, "unknown background page");
        let (err, text) = call(&mut s, "set_background_page", json!({"page":0,"background":bg}));
        assert!(!err, "{text}");
        let info: Value = serde_json::from_str(&call(&mut s, "background_pages", json!({})).1).unwrap();
        assert_eq!(info["assigned"][0], bg, "{info}");
        let page: Value = serde_json::from_str(&call(&mut s, "get_page", json!({"page":0})).1).unwrap();
        assert_eq!(page["background"]["name"], "Border", "{page}");
        let (err, text) = call(&mut s, "set_background_page", json!({"page":0,"background":""}));
        assert!(!err, "{text}");
        let info: Value = serde_json::from_str(&call(&mut s, "background_pages", json!({})).1).unwrap();
        assert!(info["assigned"][0].is_null(), "{info}");
        let (err, text) = call(&mut s, "set_background_page", json!({"page":0,"background":bg}));
        assert!(!err, "{text}");
        let (err, text) = call(&mut s, "make_foreground_page", json!({"background":bg}));
        assert!(!err, "{text}");
        let restored: Value = serde_json::from_str(&text).unwrap();
        assert!(restored["page"].is_number(), "{text}");
        let info: Value = serde_json::from_str(&call(&mut s, "background_pages", json!({})).1).unwrap();
        assert!(info["backgrounds"].as_array().unwrap().is_empty(), "{info}");
        assert!(call(&mut s, "make_foreground_page", json!({"background":bg})).0, "it is no longer a background page");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn paths_points_and_a_png() {
        let root = std::env::temp_dir().join(format!("lcmcp-path-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let mut s = Server::new(root.clone());
        let (err, text) = call(&mut s, "draw_path", json!({"kind":"polyline","points":[[1,1],[3,1],[3,3]]}));
        assert!(!err, "{text}");
        let id = serde_json::from_str::<Value>(&text).unwrap()["id"].clone();
        let points = |s: &mut Server| serde_json::from_str::<Value>(&call(s, "edit_points", json!({"id":id,"action":"list"})).1).unwrap()["points"].as_array().unwrap().len();
        assert_eq!(points(&mut s), 3);
        let (err, text) = call(&mut s, "edit_points", json!({"id":id,"action":"insert","index":0,"x":2,"y":0.5}));
        assert!(!err, "{text}");
        assert_eq!(points(&mut s), 4);
        for kind in [json!({"kind":"curve","points":[[1,4],[2,5],[3,4],[4,5]]}), json!({"kind":"arc","points":[[5,1],[7,1]],"bow":0.5})] {
            let (err, text) = call(&mut s, "draw_path", kind);
            assert!(!err, "{text}");
        }
        assert!(call(&mut s, "draw_path", json!({"kind":"polyline","points":[[1,1]]})).0, "one point is no line");

        let (err, text) = call(&mut s, "export", json!({"format":"png","path":"out/page.png"}));
        assert!(!err, "{text}");
        assert!(std::fs::read(root.join("out/page.png")).unwrap().starts_with(b"\x89PNG"));
        assert!(call(&mut s, "export", json!({"format":"png"})).0, "a png needs a path");
        assert!(call(&mut s, "export", json!({"format":"png","path":"../escape.png"})).0, "outside the root");
        let (err, text) = call(&mut s, "export", json!({"format":"png","path":"out/clear.png","dpi":96,"transparent":true}));
        assert!(!err, "{text}");
        assert!(std::fs::read(root.join("out/clear.png")).unwrap().starts_with(b"\x89PNG"));
        assert!(call(&mut s, "export", json!({"format":"png","path":"out/x.png","scale":1,"dpi":96})).0, "scale and dpi together are refused");
        assert!(call(&mut s, "export", json!({"format":"png","path":"out/x.png","dpi":1000})).0, "a dpi out of range is refused");
        assert!(call(&mut s, "export", json!({"format":"png","path":"out/x.png","transparent":"yes"})).0, "transparent must be a flag");
        // insert a shape on a connector: split in two, one undo step, refusals
        let (_, ta) = call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":1,"x1":2,"y1":2}));
        let a = serde_json::from_str::<Value>(&ta).unwrap()["id"].as_str().unwrap().to_string();
        let (_, tb) = call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":6,"y0":1,"x1":7,"y1":2}));
        let b = serde_json::from_str::<Value>(&tb).unwrap()["id"].as_str().unwrap().to_string();
        let (err, line_text) = call(&mut s, "add_connector", json!({"from":{"id":a.clone()},"to":{"id":b.clone()}}));
        assert!(!err, "{line_text}");
        let line_id = serde_json::from_str::<Value>(&line_text).unwrap()["id"].as_str().unwrap().to_string();
        assert!(call(&mut s, "insert_shape_on_connector", json!({"connector":line_id,"kind":"line"})).0, "a line cannot be inserted");
        assert!(call(&mut s, "insert_shape_on_connector", json!({"connector":a,"kind":"ellipse"})).0, "a shape is not a connector");
        let (err, text) = call(&mut s, "insert_shape_on_connector", json!({"connector":line_id,"kind":"ellipse"}));
        assert!(!err, "{text}");
        let made = serde_json::from_str::<Value>(&text).unwrap()["id"].as_str().unwrap().to_string();
        let doc = s.engine.document().unwrap();
        assert!(doc.pages[0].shapes.iter().any(|sh| sh.visio_id.as_deref() == Some(made.as_str())), "the shape is on the page");
        assert!(doc.pages[0].connectors.iter().all(|c| c.visio_id.as_deref() != Some(line_id.as_str())), "the old connector is gone");
        assert_eq!(doc.pages[0].connectors.len(), 2, "two connectors replace it");
        assert!(!call(&mut s, "undo", json!({})).0, "one undo puts it back");
        let doc = s.engine.document().unwrap();
        assert!(doc.pages[0].connectors.iter().any(|c| c.visio_id.as_deref() == Some(line_id.as_str())), "the original connector is back");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn draw_list_and_the_root_folder() {
        let root = std::env::temp_dir().join(format!("lcmcp-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let mut s = Server::new(root.clone());
        let (err, text) = call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":1,"x1":3,"y1":2,"text":"Hi"}));
        assert!(!err, "{text}");
        let shapes: Value = serde_json::from_str(&call(&mut s, "list_shapes", json!({})).1).unwrap();
        assert_eq!(shapes.as_array().unwrap().len(), 1);
        assert_eq!(shapes[0]["text"], "Hi");
        assert!((shapes[0]["w"].as_f64().unwrap() - 2.0).abs() < 1e-6);
        assert!(call(&mut s, "export", json!({"format":"svg","path":"../escape.svg"})).0);
        let (err, text) = call(&mut s, "export", json!({"format":"drawio","path":"out/a.drawio"}));
        assert!(!err && text.starts_with("wrote out/a.drawio"), "{text}");
        assert!(root.join("out/a.drawio").exists());
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn document_properties_are_read_and_set_and_kept_in_the_saved_file() {
        let mut s = Server::new(std::env::temp_dir());
        let (err, text) = call(&mut s, "document_properties", json!({"title":"Plan","company":"Acme"}));
        assert!(!err, "{text}");
        let props: Value = serde_json::from_str(&text).unwrap();
        assert!(props["title"] == "Plan" && props["company"] == "Acme", "{text}");
        let (err, text) = call(&mut s, "document_properties", json!({"keywords":"a, b"}));
        let props: Value = serde_json::from_str(&text).unwrap();
        assert!(!err && props["keywords"] == "a, b" && props["title"] == "Plan", "a field not given keeps its value: {text}");
        assert!(call(&mut s, "document_properties", json!({"title":5})).0, "a number is not text");
    }

    /// A grouped stencil shape is recoloured part by part: `shape_parts` names the parts, `style_shapes` on one part's id changes that part
    /// and no other part and no other instance of the same stencil shape.
    #[test]
    fn one_part_of_a_stencil_shape_is_recoloured_alone() {
        let root = std::env::temp_dir().join(format!("lcmcp-parts-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let mut s = Server::new(root.clone());
        let drawn = |s: &mut Server, args: Value| {
            let (err, text) = call(s, "draw_shape", args);
            assert!(!err, "{text}");
            let value: Value = serde_json::from_str(&text).unwrap();
            id_text(&value["id"])
        };
        let body = drawn(&mut s, json!({"kind":"rectangle","x0":1,"y0":1,"x1":3,"y1":3}));
        let lamp = drawn(&mut s, json!({"kind":"rectangle","x0":1.2,"y0":1.2,"x1":1.6,"y1":1.6}));
        assert!(!call(&mut s, "style_shapes", json!({"ids":[body.clone()],"style":{"fill":"#336699","line":"none"}})).0);
        assert!(!call(&mut s, "style_shapes", json!({"ids":[lamp.clone()],"style":{"fill":"#ffcc00","line":"none"}})).0);
        let (err, text) = call(&mut s, "group_shapes", json!({"ids":[body, lamp]}));
        assert!(!err, "{text}");
        let group = id_text(&serde_json::from_str::<Value>(&text).unwrap()["id"]);
        let (err, text) = call(&mut s, "save_to_stencil", json!({"path":"own.vssx","ids":[group],"name":"Server"}));
        assert!(!err, "{text}");
        let master = serde_json::from_str::<Value>(&text).unwrap()["master"].clone();
        let (err, text) = call(&mut s, "open_stencil", json!({"path":"own.vssx"}));
        assert!(!err, "{text}");
        let stencil = serde_json::from_str::<Value>(&text).unwrap()["stencil"].clone();
        assert!(!call(&mut s, "new_drawing", json!({})).0);
        let mut instances = Vec::new();
        for x in [2.0, 5.0, 8.0] {
            let (err, text) = call(&mut s, "drop_master", json!({"stencil":stencil,"master":master,"x":x,"y":3}));
            assert!(!err, "{text}");
            instances.push(id_text(&serde_json::from_str::<Value>(&text).unwrap()["id"]));
        }
        let parts_of = |s: &mut Server, id: &str| {
            let (err, text) = call(s, "shape_parts", json!({"id":id}));
            assert!(!err, "{text}");
            serde_json::from_str::<Value>(&text).unwrap()["parts"].as_array().cloned().unwrap()
        };
        let fills = |parts: &[Value]| parts.iter().map(|part| part["fill"].as_str().unwrap_or("").to_string()).collect::<Vec<_>>();
        let before = parts_of(&mut s, &instances[0]);
        assert!(before.len() >= 2 && before.iter().all(|part| part["editable"] == json!(true)), "{before:?}");
        let target = before.iter().find(|part| part["fill"].as_str().is_some_and(|f| f.eq_ignore_ascii_case("#ffcc00"))).expect("the lamp part");
        let (err, text) = call(&mut s, "style_shapes", json!({"ids":[target["id"].clone()],"style":{"fill":"#cc0000"}}));
        assert!(!err, "{text}");
        let after = parts_of(&mut s, &instances[0]);
        let (was, now) = (fills(&before), fills(&after));
        assert_eq!(was.iter().zip(&now).filter(|(a, b)| a != b).count(), 1, "exactly one part changed: {was:?} -> {now:?}");
        assert!(now.iter().any(|f| f.eq_ignore_ascii_case("#cc0000")), "{now:?}");
        for other in &instances[1..] {
            assert_eq!(fills(&parts_of(&mut s, other)), was, "the other instances keep their colours");
        }
        assert!(call(&mut s, "shape_parts", json!({"id":"9999"})).0, "no such shape");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn page_picture_returns_a_bounded_png_image_and_refuses_the_rest() {
        let mut s = Server::new(std::env::temp_dir());
        call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":0.5,"y0":0.5,"x1":10.5,"y1":8.0}));
        let r = s.handle(&json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"page_picture","arguments":{"scale":0.5}}})).unwrap()["result"].clone();
        assert_ne!(r["isError"], json!(true), "{r}");
        assert_eq!(r["content"][1]["mimeType"], "image/png");
        let data = r["content"][1]["data"].as_str().unwrap();
        assert!(data.starts_with("iVBORw0KGgo"), "a base64 PNG: {}", &data[..20.min(data.len())]);
        let (err, text) = call(&mut s, "page_picture", json!({"scale":4}));
        assert!(err && text.contains("Use a smaller scale"), "a picture past the bound is refused: {text}");
        assert!(call(&mut s, "page_picture", json!({"scale":50})).0, "a scale out of range is refused");
        assert!(call(&mut s, "page_picture", json!({"page":9})).0, "no such page");
        // a selection draws just its window, smaller than the page at the same scale
        let small = serde_json::from_str::<Value>(&call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":2,"y0":6,"x1":3,"y1":7})).1).unwrap()["id"].as_str().unwrap().to_string();
        let picture = |s: &mut Server, args: Value| s.handle(&json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"page_picture","arguments":args}})).unwrap()["result"].clone();
        let size = |result: &Value| -> (u32, u32) {
            let text = result["content"][0]["text"].as_str().unwrap();
            let mut numbers = text.split_whitespace().filter_map(|word| word.parse::<u32>().ok());
            (numbers.next().unwrap_or(0), numbers.next().unwrap_or(0))
        };
        let full = picture(&mut s, json!({"scale":1}));
        let cropped = picture(&mut s, json!({"scale":1,"selection":[small]}));
        assert_ne!(cropped["isError"], json!(true), "{cropped}");
        let ((full_w, full_h), (crop_w, crop_h)) = (size(&full), size(&cropped));
        assert!(crop_w > 0 && crop_w < full_w && crop_h < full_h, "the selection window is smaller: {crop_w} x {crop_h} against {full_w} x {full_h}");
        assert!(cropped["content"][1]["data"].as_str().unwrap().starts_with("iVBORw0KGgo"), "still a base64 PNG");
        let (err, text) = call(&mut s, "page_picture", json!({"selection":["9999"]}));
        assert!(err && text.contains("none of the shapes"), "a selection with nothing on the page is refused: {text}");
        assert!(call(&mut s, "page_picture", json!({"selection":[]})).0, "an empty selection is refused");
        assert!(call(&mut s, "page_picture", json!({"selection":"x"})).0, "a selection is a list of ids");
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
    }

    #[test]
    fn a_connector_route_is_kept_moved_by_a_segment_and_given_back() {
        let mut s = Server::new(std::env::temp_dir());
        let shape = |s: &mut Server, x: f64, y: f64| serde_json::from_str::<Value>(&call(s, "draw_shape", json!({"kind":"rectangle","x0":x,"y0":y,"x1":x + 1.0,"y1":y + 1.0})).1).unwrap()["id"].clone();
        let (a, b) = (shape(&mut s, 1.0, 6.0), shape(&mut s, 5.0, 2.0));
        let (_, text) = call(&mut s, "add_connector", json!({"from":{"id":a.clone()},"to":{"id":b.clone()}}));
        let line = serde_json::from_str::<Value>(&text).unwrap()["id"].as_str().unwrap().to_string();
        // a shape that is not a connector is passed over, so nothing changes
        let (err, text) = call(&mut s, "set_connector_route", json!({"mode":"keep","ids":[a.clone()]}));
        assert!(!err && serde_json::from_str::<Value>(&text).unwrap()["changed"] == 0, "{text}");
        let (err, text) = call(&mut s, "set_connector_route", json!({"mode":"sideways"}));
        assert!(err && text.contains("keep"), "{text}");
        // moving a segment keeps the route; "auto" for the whole page gives it back
        let (err, text) = call(&mut s, "move_connector_segment", json!({"id":line.clone(),"segment":0,"offset":0.5}));
        assert!(!err, "{text}");
        let (err, text) = call(&mut s, "set_connector_route", json!({"mode":"keep"}));
        assert!(!err && serde_json::from_str::<Value>(&text).unwrap()["changed"] == 0, "it was kept already: {text}");
        let (err, text) = call(&mut s, "set_connector_route", json!({"mode":"auto"}));
        assert!(!err && serde_json::from_str::<Value>(&text).unwrap()["changed"] == 1, "{text}");
        assert!(call(&mut s, "move_connector_segment", json!({"id":a.clone(),"segment":0,"offset":0.5})).0, "a rectangle is not a connector");
    }

    #[test]
    fn quick_styles_connector_ends_reversing_and_lock() {
        let mut s = Server::new(std::env::temp_dir());
        let shape = |s: &mut Server, x: f64| serde_json::from_str::<Value>(&call(s, "draw_shape", json!({"kind":"rectangle","x0":x,"y0":1,"x1":x + 2.0,"y1":2})).1).unwrap()["id"].clone();
        let (a, b) = (shape(&mut s, 1.0), shape(&mut s, 5.0));
        let fill = |s: &mut Server| serde_json::from_str::<Value>(&call(s, "list_shapes", json!({})).1).unwrap()[0]["fill"].clone();
        let before = fill(&mut s);
        let (err, text) = call(&mut s, "apply_quick_style", json!({"ids":[a.clone()],"style":"Dark"}));
        assert!(!err, "{text}");
        assert_ne!(fill(&mut s), before, "the quick style changed the fill");
        let (err, text) = call(&mut s, "apply_quick_style", json!({"ids":[a.clone()],"style":"Neon"}));
        assert!(err && text.contains("Plain"), "an unknown style names the ones there are: {text}");
        // line ends for new connectors: a session choice, checked, and taken by the next connector
        let (err, text) = call(&mut s, "set_connector_ends", json!({"beginArrow":13,"endArrow":0}));
        assert!(!err && serde_json::from_str::<Value>(&text).unwrap()["beginArrow"] == 13, "{text}");
        assert!(call(&mut s, "set_connector_ends", json!({"endSize":9})).0, "a size past 6 is refused");
        let (err, text) = call(&mut s, "add_connector", json!({"from":{"id":a.clone()},"to":{"id":b.clone()}}));
        assert!(!err, "{text}");
        let line = serde_json::from_str::<Value>(&text).unwrap()["id"].as_str().unwrap().to_string();
        let cell = |s: &Server, name: &str| -> String {
            let sheet: Value = serde_json::from_str(&s.engine.shape_sheet_json(0, &line).unwrap()).unwrap();
            sheet["cells"].as_array().unwrap().iter().find(|c| c["name"] == name).and_then(|c| c["value"].as_str()).unwrap_or("").to_string()
        };
        assert_eq!((cell(&s, "BeginArrow"), cell(&s, "EndArrow")), ("13".to_string(), "0".to_string()));
        // obstacle avoidance: a session switch, off unless asked, read back and checked
        let (err, text) = call(&mut s, "set_avoid_shapes", json!({}));
        assert!(!err && serde_json::from_str::<Value>(&text).unwrap()["avoidShapes"] == false, "{text}");
        let (err, text) = call(&mut s, "set_avoid_shapes", json!({"avoid":true}));
        assert!(!err && serde_json::from_str::<Value>(&text).unwrap()["avoidShapes"] == true, "{text}");
        assert!(s.engine.avoid_shapes());
        assert!(call(&mut s, "set_avoid_shapes", json!({"avoid":"yes"})).0, "only true or false is accepted");
        assert!(call(&mut s, "set_avoid_shapes", json!({"avoid":false})).0 == false && !s.engine.avoid_shapes());
        // route style of new connectors: right-angle unless asked, straight is written with ShapeRouteStyle 2
        let (err, text) = call(&mut s, "set_connector_route_style", json!({}));
        assert!(!err && serde_json::from_str::<Value>(&text).unwrap()["routeStyle"] == "right-angle", "{text}");
        let (err, text) = call(&mut s, "set_connector_route_style", json!({"style":"straight"}));
        assert!(!err && serde_json::from_str::<Value>(&text).unwrap()["routeStyle"] == "straight", "{text}");
        assert!(s.engine.connector_route_style() == ConnectorRouteStyle::Straight);
        assert!(call(&mut s, "set_connector_route_style", json!({"style":"wavy"})).0, "only right-angle or straight is accepted");
        let (err, text) = call(&mut s, "add_connector", json!({"from":{"id":a.clone()},"to":{"id":b.clone()},"page":0}));
        assert!(!err, "{text}");
        let made = serde_json::from_str::<Value>(&text).unwrap()["id"].as_str().unwrap().to_string();
        let straight = s.engine.document().unwrap().pages[0].connectors.iter().any(|c| c.visio_id.as_deref() == Some(made.as_str()) && c.route_style == Some(2));
        assert!(straight, "the connector made under the straight style has ShapeRouteStyle 2");
        let (err, _) = call(&mut s, "set_connector_route_style", json!({"style":"right-angle"}));
        assert!(!err && s.engine.connector_route_style() == ConnectorRouteStyle::RightAngle);
        // reversing: the glued begin goes to the other shape
        let begin_x = |s: &mut Server| -> f64 {
            let all: Value = serde_json::from_str(&s.engine.connectors_json(0).unwrap()).unwrap();
            all.as_array().unwrap().iter().find(|c| c["id"] == line.as_str()).unwrap()["begin"]["x"].as_f64().unwrap()
        };
        let was = begin_x(&mut s);
        let (err, text) = call(&mut s, "reverse_connector", json!({"id":line.clone()}));
        assert!(!err, "{text}");
        assert!(begin_x(&mut s) > was + 1.0, "the begin is now at the right shape");
        assert!(call(&mut s, "reverse_connector", json!({"id":a.clone()})).0, "a rectangle is not a connector");
        // lock through style_shapes: the lock cells are set, and cleared again
        let locks = |s: &Server| -> Vec<String> {
            let sheet: Value = serde_json::from_str(&s.engine.shape_sheet_json(0, b.as_str().unwrap()).unwrap()).unwrap();
            ["LockMoveX", "LockMoveY", "LockDelete"].iter().map(|n| sheet["cells"].as_array().unwrap().iter().find(|c| c["name"] == *n).and_then(|c| c["value"].as_str()).unwrap_or("0").to_string()).collect()
        };
        let (err, text) = call(&mut s, "style_shapes", json!({"ids":[b.clone()],"style":{"lock":true}}));
        assert!(!err, "{text}");
        assert!(locks(&s).iter().all(|v| v == "1"), "{:?}", locks(&s));
        let (err, text) = call(&mut s, "style_shapes", json!({"ids":[b.clone()],"style":{"lock":false}}));
        assert!(!err && locks(&s).iter().all(|v| v != "1"), "{text} {:?}", locks(&s));
    }

    #[test]
    fn containers_comments_and_guides() {
        let mut s = Server::new(std::env::temp_dir());
        let id = |text: &str| serde_json::from_str::<Value>(text).map(|v| id_text(&v["id"])).unwrap_or_default();
        let a = id(&call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":1,"x1":3,"y1":2})).1);
        let b = id(&call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":4,"y0":1,"x1":6,"y1":2})).1);
        // a container round both, its settings changed in one undo step, fitted, and disbanded
        let (err, text) = call(&mut s, "insert_container", json!({"ids":[a.clone(), b.clone()]}));
        assert!(!err, "{text}");
        let box_id = id(&text);
        let settings = |s: &mut Server, args: Value| serde_json::from_str::<Value>(&call(s, "container_settings", args).1).unwrap_or(Value::Null);
        let first = settings(&mut s, json!({"id":box_id}));
        assert_eq!(first["members"].as_array().map(Vec::len), Some(2), "{first}");
        let depth = s.engine.undo_depth();
        let changed = settings(&mut s, json!({"id":box_id,"margin":0.5,"growAsNeeded":false,"lockMembership":true}));
        assert!((changed["margin"].as_f64().unwrap() - 0.5).abs() < 1e-9 && changed["growAsNeeded"] == false && changed["lockMembership"] == true, "{changed}");
        assert_eq!(s.engine.undo_depth(), depth + 1, "three settings, one undo step");
        assert!(call(&mut s, "container_settings", json!({"id":box_id,"margin":9})).0, "a margin past 5 in is refused");
        assert!(call(&mut s, "container_settings", json!({"id":a.clone()})).0, "a rectangle is not a container");
        assert!(!call(&mut s, "fit_container", json!({"id":box_id})).0);
        assert!(!call(&mut s, "disband_container", json!({"id":box_id})).0);
        let shapes: Value = serde_json::from_str(&call(&mut s, "list_shapes", json!({})).1).unwrap();
        assert!(shapes.as_array().unwrap().iter().all(|r| id_text(&r["id"]) != box_id), "the container is gone, its members stay");
        assert_eq!(shapes.as_array().unwrap().len(), 2);
        // comments: on a shape, with a date, changed and deleted
        let (err, text) = call(&mut s, "add_comment", json!({"text":"check | this","shape":a.clone()}));
        assert!(!err, "{text}");
        let note = id(&text);
        assert!(!note.is_empty(), "{text}");
        let list: Value = serde_json::from_str(&call(&mut s, "list_comments", json!({})).1).unwrap();
        let entry = list.as_array().unwrap().iter().find(|c| id_text(&c["id"]) == note).unwrap().clone();
        assert_eq!((entry["text"].as_str(), entry["author"].as_str(), entry["initials"].as_str(), id_text(&entry["shape"])), (Some("check | this"), Some("AI assistant"), Some("AA"), a.clone()));
        assert!(entry["date"].as_str().is_some_and(|d| d.len() == 19 && d.as_bytes()[10] == b'T'), "{entry}");
        assert!(!call(&mut s, "edit_comment", json!({"id":note,"text":"done"})).0);
        let list: Value = serde_json::from_str(&call(&mut s, "list_comments", json!({})).1).unwrap();
        assert!(list.as_array().unwrap().iter().any(|c| c["text"] == "done"));
        // resolve, reopen, and change the author, each in one undo step
        assert!(!call(&mut s, "edit_comment", json!({"id":note,"resolved":true})).0);
        let list: Value = serde_json::from_str(&call(&mut s, "list_comments", json!({})).1).unwrap();
        assert!(list.as_array().unwrap().iter().any(|c| id_text(&c["id"]) == note && c["resolved"] == true));
        assert!(!call(&mut s, "edit_comment", json!({"id":note,"author":"Bo Li","resolved":false})).0);
        let list: Value = serde_json::from_str(&call(&mut s, "list_comments", json!({})).1).unwrap();
        let entry = list.as_array().unwrap().iter().find(|c| id_text(&c["id"]) == note).unwrap().clone();
        assert_eq!((entry["author"].as_str(), entry["initials"].as_str()), (Some("Bo Li"), Some("BL")), "{entry}");
        assert!(entry.get("resolved").is_none(), "reopened: the flag is gone: {entry}");
        assert!(call(&mut s, "edit_comment", json!({"id":note})).0, "nothing to change is refused");
        assert!(call(&mut s, "edit_comment", json!({"id":note,"resolved":"yes"})).0, "resolved must be a flag");
        assert!(call(&mut s, "edit_comment", json!({"id":note,"initials":"X"})).0, "initials need an author");
        // a reply names its parent and goes with it
        let (err, text) = call(&mut s, "reply_comment", json!({"id":note.clone(),"text":"agreed","author":"Bo Li"}));
        assert!(!err, "{text}");
        let reply = id(&text);
        let list: Value = serde_json::from_str(&call(&mut s, "list_comments", json!({})).1).unwrap();
        let entry = list.as_array().unwrap().iter().find(|c| id_text(&c["id"]) == reply).unwrap().clone();
        assert_eq!((id_text(&entry["parent"]), entry["initials"].as_str(), id_text(&entry["shape"])), (note.clone(), Some("BL"), a.clone()));
        assert!(call(&mut s, "reply_comment", json!({"id":"999","text":"x"})).0, "no such comment");
        assert!(call(&mut s, "reply_comment", json!({"id":note.clone(),"text":"x","author":"A|B"})).0, "a separator in the author is refused");
        assert!(!call(&mut s, "delete_comment", json!({"id":note})).0);
        assert!(call(&mut s, "list_comments", json!({})).1.trim() == "[]", "the reply went with its comment");
        assert!(call(&mut s, "add_comment", json!({"text":"x","author":"A|B"})).0, "a separator in the author is refused");
        // guides
        let (err, text) = call(&mut s, "add_guide", json!({"vertical":true,"at":2.5}));
        assert!(!err, "{text}");
        let guide = id(&text);
        assert!(!call(&mut s, "add_guide", json!({"vertical":false,"at":4})).0);
        let guides: Value = serde_json::from_str(&call(&mut s, "list_guides", json!({})).1).unwrap();
        let list = guides.as_array().unwrap();
        assert_eq!(list.len(), 2);
        let vertical = list.iter().find(|g| id_text(&g["id"]) == guide).unwrap();
        assert!(vertical["vertical"] == true && (vertical["x"].as_f64().unwrap() - 2.5).abs() < 1e-6, "{vertical}");
        assert!(list.iter().any(|g| g["vertical"] == false && (g["y"].as_f64().unwrap() - 4.0).abs() < 1e-6), "{guides}");
        assert!(!call(&mut s, "move_guide", json!({"id":guide,"at":3})).0);
        let guides: Value = serde_json::from_str(&call(&mut s, "list_guides", json!({})).1).unwrap();
        assert!(guides.as_array().unwrap().iter().any(|g| id_text(&g["id"]) == guide && (g["x"].as_f64().unwrap() - 3.0).abs() < 1e-6));
        assert!(!call(&mut s, "delete_guide", json!({"id":guide})).0);
        let guides: Value = serde_json::from_str(&call(&mut s, "list_guides", json!({})).1).unwrap();
        assert_eq!(guides.as_array().unwrap().len(), 1);
    }

    #[test]
    fn change_shape_tidy_spacing_and_the_text_block() {
        let mut s = Server::new(std::env::temp_dir());
        let id = |text: &str| serde_json::from_str::<Value>(text).map(|v| id_text(&v["id"])).unwrap_or_default();
        let shapes = |s: &mut Server| serde_json::from_str::<Value>(&call(s, "list_shapes", json!({})).1).unwrap().as_array().unwrap().clone();
        // three shapes in a rough row with uneven gaps
        let a = id(&call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":1,"x1":2,"y1":2,"text":"A"})).1);
        let b = id(&call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":2.5,"y0":1.1,"x1":3.5,"y1":2.1})).1);
        let c = id(&call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":6,"y0":0.9,"x1":7,"y1":1.9})).1);
        let (err, text) = call(&mut s, "tidy_spacing", json!({"ids":[a.clone(), b.clone(), c.clone()]}));
        assert!(!err && serde_json::from_str::<Value>(&text).unwrap()["moved"].as_u64().unwrap() > 0, "{text}");
        let rows = shapes(&mut s);
        let at = |id: &str| rows.iter().find(|r| id_text(&r["id"]) == id).map(|r| (r["x"].as_f64().unwrap(), r["y"].as_f64().unwrap())).unwrap();
        let (pa, pb, pc) = (at(&a), at(&b), at(&c));
        assert!(((pb.0 - pa.0) - (pc.0 - pb.0)).abs() < 1e-6, "even gaps: {pa:?} {pb:?} {pc:?}");
        assert!((pa.1 - pb.1).abs() < 1e-6 && (pb.1 - pc.1).abs() < 1e-6, "one row: {pa:?} {pb:?} {pc:?}");
        assert!(call(&mut s, "tidy_spacing", json!({"ids":[a.clone()]})).0, "one shape is refused");
        // the text block moves inside the shape
        let block = |s: &Server| {
            let doc = s.engine.document().unwrap();
            let shape = doc.pages[0].shapes.iter().find(|shape| shape.visio_id.as_deref() == Some(a.as_str())).unwrap();
            let tb = shape.text_box.as_ref().unwrap();
            (tb["x"].as_f64().unwrap(), tb["y"].as_f64().unwrap())
        };
        let before = block(&s);
        let (err, text) = call(&mut s, "move_text_block", json!({"id":a.clone(),"dx":0.25,"dy":0}));
        assert!(!err, "{text}");
        assert!(block(&s).0 > before.0, "the block moved right: {before:?} -> {:?}", block(&s));
        // Change Shape with a master of the built-in stencil: a new shape in the old one's place
        let stencil: Value = serde_json::from_str(&call(&mut s, "open_stencil", json!({})).1).unwrap();
        let master = id_text(&stencil["masters"][1]["id"]);
        let count = shapes(&mut s).len();
        let (err, text) = call(&mut s, "change_shape", json!({"id":c.clone(),"stencil":stencil["stencil"],"master":master}));
        assert!(!err, "{text}");
        let replaced = id(&text);
        let rows = shapes(&mut s);
        assert_eq!(rows.len(), count, "one shape for one");
        assert!(rows.iter().all(|r| id_text(&r["id"]) != c) && rows.iter().any(|r| id_text(&r["id"]) == replaced), "{rows:?}");
        assert!(call(&mut s, "change_shape", json!({"id":"999","master":master})).0, "no such shape");
    }

    #[test]
    fn connector_ends_are_glued_or_loose() {
        let mut s = Server::new(std::env::temp_dir());
        let (err, text) = call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":1,"x1":3,"y1":2}));
        assert!(!err, "{text}");
        let shape = serde_json::from_str::<Value>(&text).unwrap()["id"].clone();
        let mut connect = |from: Value, to: Value| call(&mut s, "add_connector", json!({"from":from,"to":to}));
        let (err, loose) = connect(json!({"x":1,"y":5}), json!({"x":4,"y":6}));
        assert!(!err, "{loose}");
        let (err, half) = connect(json!({"id":shape}), json!({"x":6,"y":4}));
        assert!(!err, "{half}");
        // refused: both kinds at once, half a position, a side without a shape, text for a number, ends on top of each other
        for end in [json!({"id":shape,"x":1,"y":1}), json!({"x":1}), json!({"x":1,"y":1,"side":2}), json!({"x":"1","y":1}), json!({})] {
            let (err, text) = connect(end.clone(), json!({"x":7,"y":7}));
            assert!(err && text.starts_with("from"), "{end}: {text}");
        }
        assert!(connect(json!({"x":2,"y":2}), json!({"x":2,"y":2})).0);
        let list: Value = serde_json::from_str(&call(&mut s, "list_connectors", json!({})).1).unwrap();
        let list = list.as_array().unwrap();
        assert_eq!(list.len(), 2, "{list:?}");
        let id = |text: &str| serde_json::from_str::<Value>(text).unwrap()["id"].clone();
        let find = |wanted: &Value| list.iter().find(|c| c["id"] == *wanted).unwrap();
        let loose = find(&id(&loose));
        assert!(loose["begin"]["glue"].is_null() && loose["end"]["glue"].is_null(), "{loose}");
        assert!(loose["end"]["x"].as_f64() > loose["begin"]["x"].as_f64(), "{loose}");
        let half = find(&id(&half));
        assert_eq!(half["begin"]["glue"]["sheet"], shape, "{half}");
        assert!(half["end"]["glue"].is_null(), "{half}");
    }

    #[test]
    fn a_path_outside_the_root_is_refused() {
        let s = Server::new(std::env::temp_dir().join("lcroot"));
        assert!(s.inside(Some(&json!("../x"))).is_err());
        assert!(s.inside(Some(&json!("a/../../x"))).is_err());
        assert!(s.inside(Some(&json!("a/b.vsdx"))).is_ok());
        assert!(s.inside(None).is_err());
    }

    /// The package check reads only below the root, changes nothing, and tells a healthy file from a damaged one.
    #[test]
    fn import_mermaid_draws_a_new_page_reports_losses_and_stays_below_the_root() {
        let dir = std::env::temp_dir().join(format!("lc-mcp-mermaid-import-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("f.mmd"), "flowchart LR\nA[One] --> B{Two}\nstyle A fill:#f00").unwrap();
        let mut s = Server::new(dir.clone());
        call(&mut s, "new_drawing", json!({}));
        let (bad, text) = call(&mut s, "import_mermaid", json!({"path":"f.mmd","name":"Flow"}));
        assert!(!bad, "{text}");
        let made: Value = serde_json::from_str(&text).unwrap();
        assert_eq!((made["page"].as_u64(), made["nodes"].as_u64(), made["connectors"].as_u64()), (Some(1), Some(2), Some(1)), "{text}");
        assert!(made["losses"].to_string().contains("style"), "{text}");
        assert!(call(&mut s, "import_mermaid", json!({"text":"sequenceDiagram\nA->>B: x"})).0, "other diagrams are refused");
        assert!(call(&mut s, "import_mermaid", json!({"path":"../f.mmd"})).0, "outside the root");
        assert!(call(&mut s, "import_mermaid", json!({})).0 && call(&mut s, "import_mermaid", json!({"text":"a","path":"f.mmd"})).0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn export_share_writes_one_read_only_page_below_the_root() {
        let dir = std::env::temp_dir().join(format!("lc-mcp-share-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Server::new(dir.clone());
        call(&mut s, "new_drawing", json!({}));
        let (bad, text) = call(&mut s, "export", json!({"format":"share","path":"look.html"}));
        assert!(!bad, "{text}");
        let html = std::fs::read_to_string(dir.join("look.html")).unwrap();
        assert!(html.contains("Content-Security-Policy") && html.contains("id=\"share-data\""), "a share file");
        assert!(call(&mut s, "export", json!({"format":"share","path":"../look.html"})).0, "outside the root");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_review_lists_the_changes_and_keeps_or_rejects_them() {
        let dir = std::env::temp_dir().join(format!("lc-mcp-review-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Server::new(dir.clone());
        call(&mut s, "new_drawing", json!({}));
        assert!(call(&mut s, "review_changes", json!({})).0, "no review yet");
        assert!(!call(&mut s, "review_begin", json!({})).0);
        assert!(call(&mut s, "review_begin", json!({})).0, "one at a time");
        let (bad, text) = call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":1,"x1":2,"y1":2,"text":"Added"}));
        assert!(!bad, "{text}");
        let (bad, text) = call(&mut s, "review_changes", json!({}));
        assert!(!bad, "{text}");
        let seen: Value = serde_json::from_str(&text).unwrap();
        assert_eq!((seen["added"].as_u64(), seen["removed"].as_u64()), (Some(1), Some(0)), "{text}");
        let (bad, text) = call(&mut s, "review_changes", json!({"page":0,"path":"before.svg"}));
        assert!(!bad && std::fs::read_to_string(dir.join("before.svg")).unwrap().starts_with("<svg"), "{text}");
        assert!(call(&mut s, "review_changes", json!({"page":0,"path":"../before.svg"})).0, "outside the root");
        let (bad, text) = call(&mut s, "review_reject", json!({}));
        assert!(!bad, "{text}");
        let shapes = |s: &mut Server| serde_json::from_str::<Value>(&call(s, "list_shapes", json!({})).1).map(|v| v.as_array().map_or(0, Vec::len)).unwrap_or(0);
        assert_eq!(shapes(&mut s), 0, "rejected: the page is empty again");
        assert!(call(&mut s, "review_accept", json!({})).0, "the review is over");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn review_accept_with_keep_keeps_only_the_chosen_differences() {
        let mut s = Server::new(std::env::temp_dir());
        call(&mut s, "new_drawing", json!({}));
        assert!(!call(&mut s, "review_begin", json!({})).0);
        let id = |t: &str| serde_json::from_str::<Value>(t).unwrap()["id"].as_str().unwrap().to_string();
        let (err, a) = call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":1,"x1":2,"y1":2,"text":"A"}));
        assert!(!err, "{a}");
        let a = id(&a);
        let (err, b) = call(&mut s, "draw_shape", json!({"kind":"ellipse","x0":3,"y0":1,"x1":4,"y1":2,"text":"B"}));
        assert!(!err, "{b}");
        let (err, text) = call(&mut s, "review_changes", json!({}));
        assert!(!err, "{text}");
        let changes: Value = serde_json::from_str(&text).unwrap();
        let diffs = changes["differences"].as_array().unwrap();
        assert_eq!(diffs.len(), 2, "{text}");
        let keep_index = diffs.iter().position(|d| d["id"].as_str() == Some(a.as_str())).expect("the difference of shape A");
        let (err, text) = call(&mut s, "review_accept", json!({"keep":[keep_index]}));
        assert!(!err && text.contains("kept 1 of 2"), "{text}");
        let shapes = |s: &mut Server| serde_json::from_str::<Value>(&call(s, "list_shapes", json!({})).1).unwrap_or(Value::Null);
        let after = shapes(&mut s);
        assert_eq!(after.as_array().unwrap().len(), 1, "only the chosen difference stays: {after}");
        assert_eq!(after[0]["id"].as_str(), Some(a.as_str()));
        assert!(call(&mut s, "review_accept", json!({})).0, "the review is over");
        assert!(!call(&mut s, "undo", json!({})).0);
        assert_eq!(shapes(&mut s).as_array().unwrap().len(), 2, "one undo brings the whole batch back");
        assert!(!call(&mut s, "undo", json!({})).0);
        assert_eq!(shapes(&mut s).as_array().unwrap().len(), 0, "a second undo goes back to Before");
        assert!(!call(&mut s, "review_begin", json!({})).0);
        assert!(!call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":1,"x1":2,"y1":2})).0);
        let (err, text) = call(&mut s, "review_accept", json!({"keep":[5]}));
        assert!(err && text.contains("out of range"), "{text}");
        assert!(!call(&mut s, "review_changes", json!({})).0, "a refused keep leaves the review going");
        assert!(call(&mut s, "review_accept", json!({"keep":"all"})).0, "keep must be a list of numbers");
        assert!(call(&mut s, "review_accept", json!({"keep":[-1]})).0, "a negative position is not a difference number");
        assert!(!call(&mut s, "review_accept", json!({"keep":[]})).0, "an empty keep is reject");
        assert!(call(&mut s, "review_changes", json!({})).0, "the review is over after keeping none");
    }

    #[test]
    fn import_table_previews_then_draws_below_the_root_only() {
        let dir = std::env::temp_dir().join(format!("lc-mcp-table-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("org.csv"), "id,name,boss\n1,\"Ada, CEO\",\n\n2,Bo,1\n3,Cy,1\n").unwrap();
        let mut s = Server::new(dir.clone());
        call(&mut s, "new_drawing", json!({}));
        let args = json!({"path":"org.csv","idColumn":1,"labelColumn":2,"parentColumn":3});
        let (bad, text) = call(&mut s, "import_table", json!({"path":"org.csv","idColumn":1,"labelColumn":2,"parentColumn":3,"preview":true}));
        assert!(!bad, "{text}");
        let seen: Value = serde_json::from_str(&text).unwrap();
        assert_eq!((seen["boxes"].as_u64(), seen["connectors"].as_u64()), (Some(3), Some(2)), "{text}");
        // the same columns by header name
        let (bad, by_name) = call(&mut s, "import_table", json!({"path":"org.csv","idColumn":"id","labelColumn":"name","parentColumn":"boss","preview":true}));
        assert!(!bad, "{by_name}");
        let seen_by_name: Value = serde_json::from_str(&by_name).unwrap();
        assert_eq!((seen_by_name["boxes"].as_u64(), seen_by_name["connectors"].as_u64()), (Some(3), Some(2)), "{by_name}");
        assert!(call(&mut s, "import_table", json!({"path":"org.csv","parentColumn":"manager","preview":true})).0, "an unknown header name is refused");
        let (bad, text) = call(&mut s, "import_table", args);
        assert!(!bad, "{text}");
        let made: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(made["shapes"].as_array().map(Vec::len), Some(3));
        assert!(call(&mut s, "import_table", json!({"path":"../org.csv"})).0, "outside the root");
        assert!(call(&mut s, "import_table", json!({})).0, "a table is required");
        assert!(call(&mut s, "import_table", json!({"path":"org.csv","csv":"a"})).0, "not both");
        assert!(call(&mut s, "import_table", json!({"csv":"a,b\n1,2","idColumn":0})).0, "columns count from 1");
        // an Excel workbook below the root serves the same table: its first visible worksheet, or the one named by sheet
        let rows = r#"<row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>1</v></c><c r="C1" t="s"><v>2</v></c></row><row r="2"><c r="A2"><v>1</v></c><c r="B2" t="s"><v>3</v></c></row><row r="3"><c r="A3"><v>2</v></c><c r="B3" t="s"><v>4</v></c><c r="C3"><v>1</v></c></row>"#;
        let other = r#"<row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>1</v></c></row><row r="2"><c r="A2" t="s"><v>3</v></c><c r="B2" t="s"><v>5</v></c></row>"#;
        let bytes = craft_xlsx::testing::workbook(&[("Org", rows), ("Owners", other)], &["id", "name", "boss", "Ada", "Bo", "Ann"]).unwrap();
        std::fs::write(dir.join("org.xlsx"), &bytes).unwrap();
        let (bad, text) = call(&mut s, "import_table", json!({"path":"org.xlsx","idColumn":"id","labelColumn":"name","parentColumn":"boss","preview":true}));
        assert!(!bad, "{text}");
        let seen: Value = serde_json::from_str(&text).unwrap();
        assert_eq!((seen["boxes"].as_u64(), seen["connectors"].as_u64()), (Some(2), Some(1)), "the workbook's Org sheet: {text}");
        let (bad, text) = call(&mut s, "import_table", json!({"path":"org.xlsx","sheet":"owners","preview":true}));
        assert!(!bad, "{text}");
        let seen: Value = serde_json::from_str(&text).unwrap();
        assert_eq!((seen["boxes"].as_u64(), seen["columns"].as_array().map(Vec::len)), (Some(1), Some(2)), "the named Owners sheet: {text}");
        let (bad, text) = call(&mut s, "link_data", json!({"path":"org.xlsx","sheet":"Owners","keyColumn":"id"}));
        assert!(!bad, "{text}");
        assert!(call(&mut s, "import_table", json!({"path":"org.xlsx","sheet":"Missing","preview":true})).0, "an unknown sheet is refused");
        assert!(call(&mut s, "import_table", json!({"path":"org.csv","sheet":"Org","preview":true})).0, "sheet is for a workbook only");
        assert!(call(&mut s, "import_table", json!({"csv":"a,b\n1,2","sheet":"Org"})).0, "sheet is for a workbook only");
        assert!(call(&mut s, "import_table", json!({"path":"../org.xlsx"})).0, "workbook outside the root is refused");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn validate_package_checks_a_file_below_the_root_and_refuses_one_outside() {
        let root = std::env::temp_dir().join(format!("lcmcp-validate-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let mut s = Server::new(root.clone());
        assert!(!call(&mut s, "save", json!({"path":"good.vsdx"})).0);
        let whole = std::fs::read(root.join("good.vsdx")).unwrap();
        std::fs::write(root.join("cut.vsdx"), &whole[..whole.len() / 2]).unwrap();
        std::fs::write(root.join("empty.vssx"), []).unwrap();

        let good: Value = serde_json::from_str(&call(&mut s, "validate_package", json!({"path":"good.vsdx"})).1).unwrap();
        assert_eq!((good["opens"].clone(), good["errors"].clone()), (json!(true), json!(0)), "{good}");
        let cut: Value = serde_json::from_str(&call(&mut s, "validate_package", json!({"path":"cut.vsdx"})).1).unwrap();
        assert_eq!(cut["opens"], json!(false));
        assert!(cut["errors"].as_u64().unwrap() >= 1);
        let empty: Value = serde_json::from_str(&call(&mut s, "validate_package", json!({"path":"empty.vssx"})).1).unwrap();
        assert_eq!(empty["diagnostics"][0]["rule"], "zip-empty");
        // the file is only read
        assert_eq!(std::fs::read(root.join("good.vsdx")).unwrap(), whole);
        assert!(call(&mut s, "validate_package", json!({"path":"../good.vsdx"})).0, "outside the root");
        assert!(call(&mut s, "validate_package", json!({})).0, "a path is required");
        std::fs::remove_dir_all(&root).ok();
    }

    /// Open and Repair opens a repaired copy, leaves the file as it was, and reads only below the root.
    #[test]
    fn save_to_stencil_makes_a_stencil_adds_to_it_and_stays_below_the_root() {
        let root = std::env::temp_dir().join(format!("layoutcraft-mcp-stencil-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let mut s = Server::new(root.clone());
        assert!(!call(&mut s, "new_drawing", json!({})).0);
        let (err, text) = call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":1,"x1":3,"y1":2}));
        assert!(!err, "{text}");
        let id: Value = serde_json::from_str(&text).unwrap_or(Value::String(text.clone()));
        let id = id.get("id").map(id_text).unwrap_or_else(|| id_text(&id));
        for expected in ["Box", "Box.2"] {
            let (err, text) = call(&mut s, "save_to_stencil", json!({"path":"own.vssx","ids":[id],"name":"Box"}));
            assert!(!err, "{text}");
            assert_eq!(serde_json::from_str::<Value>(&text).unwrap()["name"], expected, "{text}");
        }
        let (err, text) = call(&mut s, "open_stencil", json!({"path":"own.vssx"}));
        assert!(!err && text.contains("Box.2"), "{text}");
        assert!(call(&mut s, "save_to_stencil", json!({"path":"../out.vssx","ids":[id]})).0, "outside the root");
        assert!(call(&mut s, "save_to_stencil", json!({"path":"own.vsdx","ids":[id]})).0, "not a stencil name");
        // a master of the file is renamed and the file saved
        let (_, listed) = call(&mut s, "save_to_stencil", json!({"path":"own.vssx","ids":[id],"name":"Third"}));
        let master = serde_json::from_str::<Value>(&listed).unwrap()["master"].clone();
        let (err, text) = call(&mut s, "edit_stencil", json!({"path":"own.vssx","change":"rename","master":master,"name":"Lid"}));
        assert!(!err && text.contains("Lid"), "{text}");
        let (_, text) = call(&mut s, "open_stencil", json!({"path":"own.vssx"}));
        assert!(text.contains("Lid") && !text.contains("Third"), "{text}");
        assert!(call(&mut s, "edit_stencil", json!({"path":"../own.vssx","change":"delete","master":"2"})).0, "outside the root");
        let (err, text) = call(&mut s, "edit_stencil", json!({"path":"own.vssx","change":"to_drawing","master":master,"drawing":"lid.vsdx"}));
        assert!(!err && root.join("lid.vsdx").exists(), "{text}");
        let before = std::fs::read(root.join("own.vssx")).unwrap();
        let (err, text) = call(&mut s, "edit_stencil", json!({"path":"own.vssx","change":"from_drawing","master":master,"drawing":"lid.vsdx"}));
        assert!(!err && std::fs::read(root.join("own.vssx")).unwrap() != before, "{text}");
        assert!(call(&mut s, "edit_stencil", json!({"path":"own.vssx","change":"to_drawing","master":master,"drawing":"../lid.vsdx"})).0, "outside the root");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn open_and_repair_opens_a_repaired_copy_and_leaves_the_file_alone() {
        let root = std::env::temp_dir().join(format!("lcmcp-repair-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let mut s = Server::new(root.clone());
        assert!(!call(&mut s, "save", json!({"path":"good.vsdx"})).0);
        // the same drawing without its [Content_Types].xml (a package Visio refuses)
        let package = layoutcraft_vsdx::Package::from_bytes(&std::fs::read(root.join("good.vsdx")).unwrap()).unwrap();
        let broken = layoutcraft_vsdx::writer::write_package_edit(&package, Default::default(), &["[Content_Types].xml".to_string()]).unwrap();
        std::fs::write(root.join("broken.vsdx"), &broken).unwrap();
        assert!(!call(&mut s, "new_drawing", json!({})).0);

        let (err, text) = call(&mut s, "open_and_repair", json!({"path":"broken.vsdx"}));
        assert!(!err, "{text}");
        let report: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(report["fixed"][0]["rule"], "repair-content-types-rebuilt");
        assert_eq!(report["remaining"]["errors"], json!(0));
        assert!(!call(&mut s, "list_pages", json!({})).0);
        assert_eq!(std::fs::read(root.join("broken.vsdx")).unwrap(), broken, "the file is not changed");
        assert!(call(&mut s, "open_and_repair", json!({"path":"../broken.vsdx"})).0, "outside the root");
        std::fs::write(root.join("junk.vsdx"), b"junk").unwrap();
        let (err, text) = call(&mut s, "open_and_repair", json!({"path":"junk.vsdx"}));
        assert!(err && text.contains("cannot be repaired"), "{text}");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn bpsim_import_tool_applies_rows_and_scenarios() {
        let dir = std::env::temp_dir().join(format!("lc-bpsim-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/public/bpmn/minimal-no-diagram.bpmn"), dir.join("in.bpmn")).unwrap();
        let mut s = Server::new(dir.clone());
        let (err, out) = call(&mut s, "import_bpmn", json!({"path":"in.bpmn"}));
        assert!(!err, "{out}");
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<BPSimData xmlns="http://www.bpsim.org/schemas/1.0">
  <Scenario id="sc" name="Imported" description="From MCP" seed="3">
    <ScenarioParameters baseTimeUnit="min"/>
    <ElementParameters elementRef="s"><ControlParameters><TriggerCount><NumericParameter value="2"/></TriggerCount></ControlParameters></ElementParameters>
    <ElementParameters elementRef="t"><TimeParameters><ProcessingTime><FloatingParameter value="5" timeUnit="min"/></ProcessingTime></TimeParameters></ElementParameters>
  </Scenario>
</BPSimData>"#;
        std::fs::write(dir.join("sim.bpsim"), xml).unwrap();
        let (err, out) = call(&mut s, "import_bpsim", json!({"path":"sim.bpsim"}));
        assert!(!err, "{out}");
        let summary: Value = serde_json::from_str(&out).unwrap();
        assert_eq!((summary["version"].as_str(), summary["rows"].as_u64()), (Some("BPSim 1.0"), Some(2)), "{summary}");
        assert_eq!(summary["elements"], json!(["s", "t"]), "{summary}");
        assert_eq!(summary["scenarios"], json!(["Imported (scn_1)"]), "{summary}");
        let (err, out) = call(&mut s, "simulate_page", json!({"level":"time"}));
        assert!(!err, "{out}");
        let run: Value = serde_json::from_str(&out).unwrap();
        assert_eq!((run["results"]["triggerTokens"].as_u64(), run["results"]["makespan"].as_f64()), (Some(2), Some(5.0)), "{run}");
        let (err, out) = call(&mut s, "get_bpmn_scenarios", json!({}));
        assert!(!err && out.contains("Imported") && out.contains("\"seed\": 3"), "{out}");
        assert!(call(&mut s, "import_bpsim", json!({"path":"../sim.bpsim"})).0, "outside the root is refused");
        std::fs::write(dir.join("sim.txt"), xml).unwrap();
        let (err, why) = call(&mut s, "import_bpsim", json!({"path":"sim.txt"}));
        assert!(err && why.contains(".bpsim or .xml"), "{why}");
        assert!(call(&mut s, "import_bpsim", json!({"path":"missing.bpsim"})).0);
        std::fs::remove_dir_all(&dir).ok();
    }
}
