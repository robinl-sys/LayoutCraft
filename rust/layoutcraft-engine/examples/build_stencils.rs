//! Builds the stencils of the repository from their SVG sources: `cargo run --release --example build_stencils -- <source folder> <output folder>`.
//! Each folder under the source folder (`stencils/src/flowchart`) becomes one `.vssx` (`Flowchart.vssx`), one master per `.svg` file, named after the
//! file. The sources are our own drawings (`stencils/README.md`); nothing here reads a vendor's stencil.
use layoutcraft_engine::Engine;
use std::path::Path;

fn title(folder: &str) -> String {
    let mut chars = folder.chars();
    if folder.len() <= 3 { return folder.to_uppercase(); }
    chars.next().map(|first| first.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default()
}

fn json(text: &str) -> Result<serde_json::Value, String> {
    serde_json::from_str(text).map_err(|e| e.to_string())
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [source, output] = args.as_slice() else { return Err("usage: build_stencils <source folder> <output folder>".to_string()) };
    std::fs::create_dir_all(output).map_err(|e| e.to_string())?;
    let mut sets: Vec<_> = std::fs::read_dir(source).map_err(|e| e.to_string())?.filter_map(Result::ok).filter(|entry| entry.path().is_dir()).collect();
    sets.sort_by_key(|entry| entry.file_name());
    for set in sets {
        let folder = set.file_name().to_string_lossy().to_string();
        let mut engine = Engine::new();
        let index = json(&engine.stencil_new()?)?["index"].as_u64().ok_or("no stencil index")? as usize;
        let mut files: Vec<_> = std::fs::read_dir(set.path()).map_err(|e| e.to_string())?.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "svg")).collect();
        files.sort();
        for file in &files {
            let name = file.file_stem().and_then(|s| s.to_str()).ok_or("file name")?;
            let answer = engine.stencil_add_svg(index, &std::fs::read(file).map_err(|e| e.to_string())?, name).map_err(|e| format!("{}: {e}", file.display()))?;
            let notes = json(&answer)?["notes"].clone();
            if notes.as_array().is_some_and(|n| !n.is_empty()) {
                eprintln!("{}: {notes}", file.display());
            }
        }
        let bytes = engine.stencil_export(index)?;
        let target = Path::new(output).join(format!("{}.vssx", title(&folder)));
        std::fs::write(&target, bytes).map_err(|e| e.to_string())?;
        println!("{}: {} masters", target.display(), files.len());
    }
    Ok(())
}
