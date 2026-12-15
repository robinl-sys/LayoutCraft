//! Builds a stencil from a folder of SVG sources (`stencils/src/<name>/`, see `stencils/README.md` and `docs/62-open-stencils.md`): one master
//! for each `.svg` file, named after the file. An `order.txt` in the folder gives the order of the masters (one name a line, `#` comments);
//! `@line NAME` and `@arrow-line NAME` make the one-dimensional line masters, which an SVG cannot describe. Without `order.txt` the files go in
//! the order of their names.
use crate::Engine;
use std::path::Path;

/// The package bytes of the stencil the folder `dir` describes, and notes about what an SVG left out (`file: note`).
pub fn build_stencil(dir: &Path) -> Result<(Vec<u8>, Vec<String>), String> {
    let mut entries: Vec<(String, Option<&'static str>)> = Vec::new();
    match std::fs::read_to_string(dir.join("order.txt")) {
        Ok(text) => {
            for line in text.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')) {
                if let Some(name) = line.strip_prefix("@line ") {
                    entries.push((name.trim().to_string(), Some("line")));
                } else if let Some(name) = line.strip_prefix("@arrow-line ") {
                    entries.push((name.trim().to_string(), Some("arrow-line")));
                } else {
                    entries.push((line.to_string(), None));
                }
            }
        }
        Err(_) => {
            let mut names: Vec<String> = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "svg")).filter_map(|p| p.file_stem().and_then(|s| s.to_str()).map(str::to_string)).collect();
            names.sort();
            entries.extend(names.into_iter().map(|name| (name, None)));
        }
    }
    let mut engine = Engine::new();
    // the line masters are drawn on a page of a scratch drawing
    engine.new_blank(11.0, 8.5, false, "Page-1")?;
    let index = serde_json::from_str::<serde_json::Value>(&engine.stencil_new()?).map_err(|e| e.to_string())?["index"].as_u64().ok_or("no stencil index")? as usize;
    let mut notes = Vec::new();
    for (name, kind) in &entries {
        match kind {
            None => {
                let file = dir.join(format!("{name}.svg"));
                let answer = engine.stencil_add_svg(index, &std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?, name).map_err(|e| format!("{}: {e}", file.display()))?;
                let left_out = serde_json::from_str::<serde_json::Value>(&answer).map_err(|e| e.to_string())?["notes"].clone();
                for note in left_out.as_array().into_iter().flatten().filter_map(|n| n.as_str()) {
                    notes.push(format!("{name}.svg: {note}"));
                }
            }
            Some(kind) => {
                // kind 6 of `Engine::draw` is the line; the arrow line has an arrow head at its end
                let id = engine.draw(0, 6, 1.0, 1.0, 2.5, 1.0)?;
                if *kind == "arrow-line" {
                    let patch = layoutcraft_vsdx::writer::ShapeCellPatch::new(&id).set("EndArrow", "4").set("EndArrowSize", "2");
                    let bytes = layoutcraft_vsdx::writer::patch_page_cells(engine.package.as_ref().ok_or("no document")?, 0, &[patch]).map_err(|e| e.to_string())?;
                    engine.adopt(bytes)?;
                }
                engine.stencil_add_master(index, 0, &[id], name)?;
            }
        }
    }
    Ok((engine.stencil_export(index)?, notes))
}
