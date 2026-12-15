//! Builds the stencils of the repository from their SVG sources: `cargo run --release --example build_stencils -- <source folder> <output folder>`.
//! Each folder under the source folder (`stencils/src/flowchart`) becomes one `.vssx` (`Flowchart.vssx`), one master per `.svg` file, named after the
//! file (`layoutcraft_engine::stencil_build`). The sources are our own drawings (`stencils/README.md`); nothing here reads a vendor's stencil.
use layoutcraft_engine::stencil_build::build_stencil;
use std::path::Path;

fn title(folder: &str) -> String {
    if folder.len() <= 3 {
        return folder.to_uppercase();
    }
    let mut chars = folder.chars();
    chars.next().map(|first| first.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default()
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [source, output] = args.as_slice() else { return Err("usage: build_stencils <source folder> <output folder>".to_string()) };
    std::fs::create_dir_all(output).map_err(|e| e.to_string())?;
    let mut sets: Vec<_> = std::fs::read_dir(source).map_err(|e| e.to_string())?.filter_map(Result::ok).filter(|entry| entry.path().is_dir()).collect();
    sets.sort_by_key(|entry| entry.file_name());
    for set in sets {
        let folder = set.file_name().to_string_lossy().to_string();
        let (bytes, notes) = build_stencil(&set.path())?;
        for note in notes {
            eprintln!("{folder}: {note}");
        }
        let target = Path::new(output).join(format!("{}.vssx", title(&folder)));
        std::fs::write(&target, bytes).map_err(|e| e.to_string())?;
        println!("{}", target.display());
    }
    Ok(())
}
