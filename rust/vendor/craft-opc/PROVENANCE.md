# craft-opc (vendored)

- What: `craft-opc`, Open Packaging Conventions (ECMA-376 Part 2): bounded reads of the ZIP container of DOCX, XLSX and PPTX files, part names,
  relationships, content types and a deterministic package writer.
- Source: craft-libs, https://github.com/storytold/craft-libs, folder `crates/opc`, commit `f3256fdffe03129819bd9356f5beb941d574d2d8` (2026-12-21).
  Copyright (c) 2026 ArtCraft Team and the craft-libs contributors.
- Licence: MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE` copied from the craft-libs root), the same as LayoutCraft.
- Origin as stated by craft-libs: the package layer shared by the Craft document format crates (WordCraft, GridCraft, DeckCraft).
- Changes: none to `src/` or `README.md`. `Cargo.toml` is rewritten: workspace-inherited fields written out, workspace lints not carried over,
  integration tests left out, the dev-dependency `craft-zip` with `test-support` kept for the unit tests; `craft-zip` and `craft-xml` point at
  the vendored copies beside it.
- Why vendored: dependency of `craft-xlsx`, which LayoutCraft uses to read Excel workbooks (offline build, AGENTS.md).
- Updating: same steps as `craft-xlsx` (copy `crates/opc/src` and `README.md`, update the commit, run `cargo xtask notices`).
