# craft-sheet (vendored)

- What: `craft-sheet`, spreadsheet vocabulary shared by the spreadsheet format crates: cell positions and A1 text, cell values and error values,
  sheet-name quoting, Excel's built-in number formats and indexed colour palette. No dependencies.
- Source: craft-libs, https://github.com/storytold/craft-libs, folder `crates/sheet`, commit `f3256fdffe03129819bd9356f5beb941d574d2d8` (2026-12-21).
  Copyright (c) 2026 ArtCraft Team and the craft-libs contributors.
- Licence: MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE` copied from the craft-libs root), the same as LayoutCraft.
- Origin as stated by craft-libs: shared by `craft-xls`, `craft-xlsx` and `craft-ods`.
- Changes: none to `src/` or `README.md`. `Cargo.toml` is rewritten: workspace-inherited fields written out, workspace lints and
  dev-dependencies left out.
- Why vendored: dependency of `craft-xlsx`, which LayoutCraft uses to read Excel workbooks (offline build, AGENTS.md).
- Updating: same steps as `craft-xlsx` (copy `crates/sheet/src` and `README.md`, update the commit, run `cargo xtask notices`).
