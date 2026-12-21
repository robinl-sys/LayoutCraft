# craft-xlsx (vendored)

- What: `craft-xlsx`, the part layer of Excel workbooks: `.xlsx`, `.xlsm`, `.xltx`, `.xltm` (SpreadsheetML in an OPC package) and `.xlsb`, read part by part
  (workbook, shared strings, styles, streamed worksheet rows) with limits on the package, the XML and the binary records.
- Source: craft-libs, https://github.com/storytold/craft-libs, folder `crates/xlsx`, commit `f3256fdffe03129819bd9356f5beb941d574d2d8` (2026-12-21).
  Copyright (c) 2026 ArtCraft Team and the craft-libs contributors.
- Licence: MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE` copied from the craft-libs root), the same as LayoutCraft.
- Origin as stated by craft-libs: written from the published ECMA-376 Part 1 (SpreadsheetML) and [MS-XLSB] specifications and observed files.
- Changes: one comment line in `src/lib.rs` reworded (the origin sentence) to meet the repository's public wording rules; the README is not copied. Otherwise `src/` is unchanged. `Cargo.toml` is rewritten: the workspace-inherited fields are written out, the workspace lints are not
  carried over, the dev-dependencies and integration tests are left out, and the `test-support` feature (the small workbook writer used by
  LayoutCraft's test) is kept without its test-only dependencies. The three sibling crates it uses are vendored beside it (`craft-opc`,
  `craft-xml`, `craft-sheet`, `craft-drawingml`).
- Why vendored: LayoutCraft reads spreadsheets for File > Diagram from a table and Link data to shapes (the `.xlsx` gap in docs/51-craft-libs.md
  and docs/48-features.md); the maintainers build offline (AGENTS.md), so the crate is a path dependency in `rust/vendor/`.
- Updating: `cargo xtask craft-libs --repo <craft-libs checkout>` says when the folder changed; copy `crates/xlsx/src` and `README.md`, update the
  commit above and in `Cargo.toml`, and run `cargo xtask notices`.
