# craft-xml (vendored)

- What: `craft-xml`, bounded XML for hostile input: an owned element tree, streaming of repeated elements, a pull reader, escaping and a writer,
  without DTDs or entity expansion, built on `quick-xml`'s tokenizer.
- Source: craft-libs, https://github.com/storytold/craft-libs, folder `crates/xml`, commit `f3256fdffe03129819bd9356f5beb941d574d2d8` (2026-12-21).
  Copyright (c) 2026 ArtCraft Team and the craft-libs contributors.
- Licence: MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE` copied from the craft-libs root), the same as LayoutCraft.
- Origin as stated by craft-libs: replaces the small XML helper each Craft app carried.
- Changes: none to `src/` or `README.md`. `Cargo.toml` is rewritten: workspace-inherited fields written out, workspace lints not carried over,
  dev-dependencies and integration tests left out.
- Why vendored: dependency of `craft-xlsx` (through `craft-opc`), which LayoutCraft uses to read Excel workbooks (offline build, AGENTS.md).
- Updating: same steps as `craft-xlsx` (copy `crates/xml/src` and `README.md`, update the commit, run `cargo xtask notices`).
