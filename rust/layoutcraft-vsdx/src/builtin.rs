//! The built-in stencil "Basic shapes": the shapes of the draw tools and a few flowchart blocks, as real masters. It is made from SVG files
//! (`stencils/src/basic/`, in the order of its `order.txt`) by `layoutcraft_engine::stencil_build` and kept as the stencil file
//! `stencils/built/Basic.vssx`, which is embedded here: the shell opens it like any stencil, so a master is copied into the drawing on its first
//! drop (`stencil::import_master`) and Visio shows the instances as instances of masters of the drawing. To change a shape, change its SVG and
//! build again (`stencils/README.md`); a test of the engine fails when the file is not what the sources build.
//! Evidence: check-builtin-in-visio.ps1 (drawings that use these masters are opened in Visio over COM) and the Visio check of 2026-12-15 in
//! `docs/62-open-stencils.md`.
use crate::{Package, Result};

/// The package bytes of the built-in stencil.
pub fn builtin_stencil() -> Result<Vec<u8>> {
    Ok(include_bytes!("../../../stencils/built/Basic.vssx").to_vec())
}

/// The names of the masters, in master-id order (id = position + 1).
pub fn builtin_names() -> Vec<String> {
    let Ok(package) = Package::from_bytes(include_bytes!("../../../stencils/built/Basic.vssx")) else { return Vec::new() };
    let Ok(list) = crate::stencil::master_list(&package) else { return Vec::new() };
    list.as_array().into_iter().flatten().filter_map(|master| master["name"].as_str().map(str::to_string)).collect()
}

/// The stencils that ship with the product, by the name the Shapes panel shows: "Basic shapes" and the sets of `stencils/src` (each a file of
/// `stencils/built`, embedded).
pub fn bundled_names() -> &'static [&'static str] {
    &["Basic shapes", "BPMN", "Callouts", "Flowchart", "General", "Network", "Org chart", "UML"]
}

/// The package bytes of the shipped stencil `name` (one of `bundled_names`).
pub fn bundled_stencil(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "Basic shapes" => include_bytes!("../../../stencils/built/Basic.vssx"),
        "BPMN" => include_bytes!("../../../stencils/built/BPMN.vssx"),
        "Callouts" => include_bytes!("../../../stencils/built/Callouts.vssx"),
        "Flowchart" => include_bytes!("../../../stencils/built/Flowchart.vssx"),
        "General" => include_bytes!("../../../stencils/built/General.vssx"),
        "Network" => include_bytes!("../../../stencils/built/Network.vssx"),
        "Org chart" => include_bytes!("../../../stencils/built/Org chart.vssx"),
        "UML" => include_bytes!("../../../stencils/built/UML.vssx"),
        _ => return None,
    })
}
