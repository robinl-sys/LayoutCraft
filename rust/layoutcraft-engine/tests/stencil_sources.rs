//! The stencils the product ships (`stencils/built/*.vssx`) are what the SVG sources in `stencils/src` build: change a source, build again
//! (`cargo run --release --example build_stencils -- ../stencils/src ../stencils/built` from `rust/`) and commit both.
use layoutcraft_engine::stencil_build::build_stencil;
use std::path::Path;

#[test]
fn every_shipped_stencil_is_what_its_sources_build() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../stencils");
    let mut checked = 0;
    for entry in std::fs::read_dir(root.join("src")).unwrap().filter_map(Result::ok).filter(|entry| entry.path().is_dir()) {
        let folder = entry.file_name().to_string_lossy().to_string();
        let title = if folder.len() <= 3 { folder.to_uppercase() } else { folder[..1].to_uppercase() + &folder[1..] };
        let (built, notes) = build_stencil(&entry.path()).unwrap_or_else(|e| panic!("{folder}: {e}"));
        assert!(notes.is_empty(), "{folder}: a source loses something: {notes:?}");
        let shipped = std::fs::read(root.join("built").join(format!("{title}.vssx"))).unwrap_or_else(|e| panic!("{title}.vssx is not built: {e}"));
        assert!(built == shipped, "{title}.vssx is not what stencils/src/{folder} builds: build the stencils again");
        checked += 1;
    }
    assert!(checked >= 5, "{checked} stencils checked");
}
