# craft-drawingml (vendored)

- What: `craft-drawingml`, the DrawingML that PPTX, DOCX and XLSX share: EMU units and shape transforms, colours and colour transforms, preset
  shape outlines, custom geometry with guide formulas and preset text warps.
- Source: craft-libs, https://github.com/storytold/craft-libs, folder `crates/drawingml`, commit `f3256fdffe03129819bd9356f5beb941d574d2d8` (2026-12-21).
  Copyright (c) 2026 ArtCraft Team and the craft-libs contributors.
- Licence: MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE` copied from the craft-libs root), the same as LayoutCraft.
- Origin as stated by craft-libs: from DeckCraft; takes `craft-xml` trees, packages stay with each format.
- Changes: one test line in `src/table.rs` reads `CRAFT_HOSTILE_DIVISOR` directly instead of through `craft_testkit::hostile::divisor()` (craft-testkit is not vendored);
  otherwise `src/` and `README.md` are unchanged. `Cargo.toml` is rewritten: workspace-inherited fields written out, workspace lints not carried over,
  integration tests left out, the dev-dependency `serde_json` kept for the unit tests, `craft-xml` points at the vendored copy beside it and `kurbo`
  is the crates.io release.
- Why vendored: `craft-xlsx` depends on it for drawings and charts; LayoutCraft needs `craft-xlsx` to read Excel workbooks (offline build,
  AGENTS.md).
- Updating: same steps as `craft-xlsx` (copy `crates/drawingml/src` and `README.md`, update the commit, run `cargo xtask notices`).
