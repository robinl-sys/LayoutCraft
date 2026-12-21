# 51. Libraries from craft-libs

craft-libs (https://github.com/storytold/craft-libs) is a Rust workspace of libraries shared by other apps, under MIT OR Apache-2.0
like LayoutCraft. Its 278 crates were reviewed on 2026-12-21 at commit `f3256fdffe03129819bd9356f5beb941d574d2d8` (the previous
review was on 2026-11-28 at `09c3736e7`, with 246 crates). The generated crate-list snapshot was the starting list; names, versions
and APIs were checked against the repository. A crate is only used after its own provenance has been checked against `AGENTS.md`
rules 14, 15 and 20, and it is vendored under `rust/vendor/` (the maintainers build offline), with a `PROVENANCE.md` beside it.
`rust/craft-libs.json` records the reviewed commit and what each vendored crate was copied from; see "Keeping craft-libs up to date"
below.

## Done

### Crash-safe saving: `craft-atomic` (2026-11-28)

Vendored in `rust/vendor/craft-atomic` (see its `PROVENANCE.md`). Before, every save was a plain `fs::write`: a crash, a full disk or a
power loss during a save left the user's drawing truncated. `atomic_write` writes a hidden file beside the target, flushes it and renames
it over the target, so the old file stays whole until the new one is complete; on Windows the rename is retried while a virus scanner or
indexer holds the file.

Used for: Save and Save As (`layoutcraft-app`), the MCP `save` and `export` tools (`layoutcraft-mcp`), the exports and CSV reports of the
app, and the app's own state files (`recent.txt`, `stencils.txt`, `appearance.txt`).

Behaviour that changes with it:

- A saved file is a new file: owner, group, ACLs, extended attributes, alternate data streams and hard links of the old file are not kept.
- A crash between the write and the rename leaves a `.<name>.<pid>-<n>.craft_tmp` file beside the drawing. The app removes such files
  once they are a day old (below).

Upstream has changed since (56 commits in `crates/atomic` up to `f3256fd`): the newer crate adds write locks and anchored/ACL-preserving
writes and needs `sha2` 0.10, which is not in the offline cache here. The vendored copy stays at `09c3736e7` until an update is taken
deliberately (`cargo xtask craft-libs --online` lists it as pinned before the reviewed commit).

### Removing left-over staging files (2026-11-28)

`layoutcraft-app/src/staging.rs`: when a drawing is opened, and for the settings folder at start, `craft_atomic::sweep_temp_files`
removes the staging files of that folder that are at least a day old, on a background thread. Other programs that use craft-atomic
name their staging files the same way, so theirs are removed too once that old; no save leaves its staging file untouched for a day.
Subfolders are not searched. The MCP server does not sweep its roots.

### Portable settings (2026-11-28, #93)

Not from craft-libs, but found in this review: the portable Windows zip wrote its state to `%APPDATA%\LayoutCraft` although its
README said it did not. A `portable.txt` beside the program now keeps the state in `LayoutCraftData` beside it
(`layoutcraft-app/src/settings.rs`, `docs/36-packaging.md`).

### Printing (2026-11-29)

Not from craft-libs: `craft-print` needs `craft-host`, which brings `craft-i18n` (ICU4X with its CLDR data, about 15 crates, most of them not
in the offline cache), and on Windows two git forks of `winprint.rs`. `layoutcraft-app/src/print.rs` does the small part directly:
File > Print (Ctrl+P) makes the PDF of File > Export and hands it to CUPS (`lp`, the printers from `lpstat`, a printer and the number of
copies) on Linux and macOS. Since 2026-12-16 Windows prints through the print spooler instead (each page as a picture up to 300 dpi,
with copies and header/footer; "Open as PDF" keeps the PDF route). No print job has yet been sent to a real printer
([48](48-features.md)). The 2026-12-21 review found the same dependencies in `craft-print`/`craft-host`; still not used.

### Hardened ZIP reading: `craft-zip` (2026-11-29, #98)

Vendored in `rust/vendor/craft-zip` (see its `PROVENANCE.md`). The package reader refuses an archive that declares more than 100,000
entries before its directory is indexed, refuses two entries with one name, and keeps each part within 256 MiB and all of them within
512 MiB while it reads (`tests/hostile_zip.rs`).

Upstream has changed since (8 commits in `crates/zip` up to `f3256fd`; the latest manifest asks for `zip` 9.8.2, not in the offline
cache here, which has 9.1.3). The vendored copy stays at `09c3736e7`; an update is a Todo below.

### TIFF previews (2026-11-29, #97)

Not from craft-libs: the `tiff` feature of the `image` crate already in use. TIFF pictures are served to the renderers as PNG
(`tests/tiff_pictures.rs`).

### DXF import: `craft-dxf` (2026-11-29)

Vendored in `rust/vendor/craft-dxf` with `rust/vendor/craft-codepage` (see their `PROVENANCE.md`; two functions of `craft-dxf`'s `paths`
module made public). `layoutcraft-engine/src/dxf_import.rs` turns the model space into a new drawing: craft-dxf reads the file and gives
each curve as a Bézier path; the import draws out block references and dimensions, takes colours and line weights from the entity, its
layer or its reference, converts the units, scales a drawing larger than 44 in down to fit, and makes a page layer per DXF layer. The
page is written in one go by the fresh writer, which now also writes a page's layers and the shapes' layer membership
(`tests/fresh_layers.rs`); 20,000 lines on 20 layers import in about 2 s. File > Open in the desktop app and the MCP `open` and
`compare_files` tools take `.dxf`; `docs/07-known-gaps.md` lists what is not imported. `encoding_rs` (the code pages of DXF files before
2007) came with it from crates.io.

`craft-codepage` has no upstream changes up to `f3256fd`. `craft-dxf` has 21 commits in `crates/dxf` up to `f3256fd` (ACIS region
outlines, MTEXT tokens and `paths` changes); the vendored copy stays at `09c3736e7` until those are reviewed and the two `pub` changes
re-applied (Todo).

### Excel workbooks: `craft-xlsx` and its four crates (2026-12-21)

Vendored at `f3256fd` in `rust/vendor/craft-xlsx` with `craft-opc` (the OPC ZIP package layer), `craft-xml` (bounded XML),
`craft-sheet` (cell references, values and error values) and `craft-drawingml` (DrawingML pieces `craft-xlsx` builds its model on);
each has its own `PROVENANCE.md` and the craft-libs MIT and Apache licence files. `craft-opc` uses the already-vendored `craft-zip`.
`chrono` 0.4.45 is the only new registry crate (`quick-xml` 0.41 was already in the lockfile); both are allowed and in the offline
cache. `chrono` is unmaintained (RUSTSEC-2026-0543, no known vulnerability); it is used only by `craft-drawingml`'s number-format
helper, and `rust/deny.toml` lists that advisory beside the existing ttf-parser ignore until craft-libs drops it or the chain is
updated.

`layoutcraft-engine/src/workbook.rs` turns an Excel workbook (`.xlsx`, `.xlsm`, `.xltx`, `.xltm`, `.xlsb`) into CSV text for the existing
table import and link data: `Engine::table_text_from_workbook(bytes, sheet)` reads the first visible worksheet, or the worksheet named
by `sheet` (without case), and gives each data row its cells with their column places, quoting text with commas, quotes or line breaks;
blank rows are skipped. Numbers show as plain numbers (`2`, `2.5`), booleans as TRUE/FALSE, error cells as their text. It is refused with
a message when the sheet is not a worksheet, the named sheet is missing, or the worksheet has more than 200 rows of data or 64 columns
(the table import limits), and the workbook's own package, XML and record limits (`craft-xlsx`) bound a hostile file.

Used by:

- File > "Diagram from a table..." and File > "Link data to shapes...": the typed `File` path and the **Choose file...** dialog take
  `.csv`, `.tsv`, `.txt`, `.xlsx`, `.xlsm`, `.xltx`, `.xltm` and `.xlsb`; an Excel workbook loads its first visible worksheet into the
  table text box, where its columns are chosen, previewed and drawn/linked as before (`layoutcraft-app/src/main.rs`,
  `table_file_text`).
- MCP `import_table` and `link_data`: `path` may be an Excel workbook below the root (`sheet` picks its worksheet); `csv` text is
  unchanged, and `sheet` with text or a non-workbook file is refused.

Limits: only saved cell values are read (no recalculation); number formats and date formats are not applied, so a date cell shows as its
Excel serial number; only one worksheet is loaded at a time; the old binary `.xls` format and `.ods` are not read yet (`craft-xls` and
`craft-ods` exist in craft-libs); the table windows still read the file on load with no live link or refresh. Tests: engine
`workbook::tests` (values, quoting, gaps, sheet choice by name/visible, row/column limits), MCP
`import_table_previews_then_draws_below_the_root_only` (workbook path, `sheet`, refusals) and app
`table_files_read_text_and_excel_workbooks` (CSV and workbook through `table_file_text`).

## Keeping craft-libs up to date

- `rust/craft-libs.json` is the record: the upstream repository, the date and commit last reviewed, and each vendored crate with its
  folder, upstream folder in craft-libs, the commit it was copied from and that commit's date.
- `cargo xtask craft-libs` (from `rust/`) checks offline that the record, the vendored folders, their `PROVENANCE.md` files and their
  `Cargo.toml` headers agree, and lists the crates pinned before the reviewed commit.
- `cargo xtask craft-libs --repo <craft-libs checkout>` (or `CRAFT_LIBS_DIR`) uses a local clone: it shows the upstream commits since
  the reviewed commit, the vendored crates whose upstream folder changed since the review, the crates added to craft-libs since the
  review, and how many upstream commits each older pinned crate is behind. `--online` does the same from a blobless clone cached in
  `rust/target/craft-libs-upstream`.
- `--check` exits 1 when there is something to review (upstream moved since the recorded review, or a vendored crate's upstream folder
  changed since it). The weekly workflow `.github/workflows/craft-libs.yml` runs `cargo xtask craft-libs --online --check`; a red run is
  the reminder to review and update. It does not run on pull requests and does not fail the build for an upstream change by itself.
- To update a crate: read the changes (`git -C <clone> log` / `diff`), copy its source into `rust/vendor/<crate>`, keep or redo any
  LayoutCraft changes noted in its `PROVENANCE.md`, write the new commit and date into `PROVENANCE.md`, the `Cargo.toml` header and
  `rust/craft-libs.json`, run `cargo test` for the crates that use it, then `cargo xtask notices` and `cargo xtask provenance`. Record
  the review (done, not used, Todo) in this note and update the reviewed commit in the manifest. `docs/68-release-checklist.md` asks
  for `cargo xtask craft-libs --online` before a release.

## What the 2026-12-21 review found

### New crates since 2026-11-28 (32)

The new crates are mostly for other Craft apps; these are the ones that touch drawing or LayoutCraft's gaps:

- `craft-pathops` (path algebra on `craft-geom`: curve-preserving booleans, Pathfinder, Shape Builder, Live Paint, offset, outline
  stroke, simplify) and `craft-trace` (raster to `craft-geom::PathData` image trace). LayoutCraft already has its own shape operations
  (`layoutcraft-vsdx/src/groupedit/shapeops.rs`) over its own geometry; replacing them or adding an image-trace feature is a larger
  project, not taken now.
- `craft-nest` (skyline nesting of shapes onto a sheet or roll): no LayoutCraft feature uses packing yet; not taken.
- `craft-tablet` (pen pressure, tilt, rotation and eraser on the platforms' tablet APIs, with an egui adapter): could improve pen input
  later, but its egui adapter needs craft-libs' patched egui and platform crates (`x11rb`, `wintab`, `win32`, AppKit); not taken.
- `craft-objects` (the Craft-to-Craft clipboard payload `application/x-craft-objects-v1`): LayoutCraft copies Visio shapes and its own
  picture format, not between Craft apps; not taken.
- `craft-agent` (an in-app chat window for a person's Claude Code/Codex/OpenCode run against an app's tools over loopback MCP): LayoutCraft
  already ships the MCP server and a help window that writes the client configuration; an in-app agent is a product decision, not
  taken.
- Other new crates: `craft-aaf`, `craft-aep`, `craft-affinity`, `craft-asr`, `craft-avid-media-composer`, `craft-crop-geom`,
  `craft-embroidery`, `craft-fill-blend`, `craft-font-cff2`, `craft-font-cmap`, `craft-font-color`, `craft-font-features`,
  `craft-font-info`, `craft-font-metrics`, `craft-font-os-fontconfig`, `craft-font-source`, `craft-insv`, `craft-machine`,
  `craft-material-source`, `craft-media-catalog`, `craft-naming`, `craft-nightly`, `craft-preview-policy`, `craft-prproj`,
  `craft-publish`, `craft-raster3d`, `craft-snappy`, `craft-theme-automation`, `craft-theme-cli` — media, fonts, themes and other
  apps' formats, not needed in LayoutCraft.

### Reviewed and not used now

- `craft-ui*`, `craft-theme*`, `craft-dialogs`, `craft-keymap`, `craft-menu`, `craft-draw`, `craft-review`, `craft-layers`,
  `craft-pages`, `craft-table`, `craft-color-ui` and the `ui` features of other crates: craft-libs patches egui to the storytold fork
  (`[patch.crates-io]`), while LayoutCraft uses eframe 0.38 from crates.io, and they bring a design system of their own. LayoutCraft's
  own UI covers these panels.
- `craft-host`, `craft-i18n`, `craft-settings`, `craft-proof` (spelling, grammar, hyphenation, Hunspell): need craft-host and its
  ICU4X/CLDR language data (and craft-i18n's catalogs), which are not in the offline cache; LayoutCraft has its own settings files,
  English spellcheck and message table. `craft-print`: same craft-host dependency plus the winprint git forks; printing is done
  directly (above).
- `craft-csv` (CSV/TSV/SYLK with encoding detection): LayoutCraft's `table_import` parser already handles the table formats and has
  hostile-input tests; `craft-csv` would add Windows-1252/UTF-16 decoding and SYLK. Left as a candidate for a small later change; CSV
  files that are not UTF-8 are still refused today.
- `craft-dwg`: contains MPL-2.0 code through acadrust (rule 20 asks for licences compatible with MIT OR Apache-2.0); not used.
  Embedded DWG import stays the small reader in `layoutcraft-vsdx/src/dwg/`.
- `craft-pdf` (reader, interpreter, raster, guarded writer): LayoutCraft's PDF writer is byte-exact checked against its PDF oracle and
  has print marks; replacing it is not planned. Reading PDFs into drawings is not a LayoutCraft feature.
- `craft-pptx`, `craft-ppt-binary`, `craft-docx`, `craft-wordmodel`, `craft-flow`, `craft-drawingml` as a writer: LayoutCraft writes
  its own minimal `.pptx` (pictures of pages) and has no Word editing; `craft-drawingml` is vendored only as a dependency of
  `craft-xlsx`. `craft-xls`/`craft-ods` (old binary Excel and OpenDocument spreadsheets) are candidates for the same table import if
  those formats are wanted.
- `craft-cfb`: LayoutCraft's legacy reader has its own small compound-file reader (`layoutcraft-vsdx/src/legacy/cfb.rs`) and hostile
  tests; no need to swap it yet.
- `craft-metafile` (EMF/WMF/EMF+ reader and writers): LayoutCraft has its own EMF/WMF/EMF+ converter
  (`layoutcraft-vsdx/src/emf.rs`), partly unverified (docs/07); craft-metafile is a candidate to compare against it later, not a
  drop-in replacement for the page model.
- `craft-svg` (sniff, SVGZ, guard, geometry paths, colours, writer): LayoutCraft loads SVG pictures through resvg 0.51 and extracts
  editable shapes with its own `svgart`; craft-svg's geometry reader is built on `craft-geom`/`craft-pathops` and, for the full tree,
  resvg 0.48. Not adopted now; a candidate for more faithful SVG import later.
- `craft-geom`, `craft-pathops`: LayoutCraft's own geometry and shape operations are in the vsdx/engine crates; a move to craft-geom
  would be a separate large refactor.
- `craft-sniff`, `craft-file-formats`, `craft-docpath`, `craft-jsonc`: file-type sniffing, document path checks and a JSON editor are
  not gaps here (LayoutCraft picks formats by extension, has no external file links, and uses `serde_json`).
- `craft-offcrypto`: password-protected packages are rare and unverified here; not used.
- `craft-stencilcraft-format`, `craft-stencilcraft-document`: another app's own file format, not Visio stencils.
- `craft-mcp-server`, `craft-ai*`: LayoutCraft's MCP server is its own crate inside the app; no AI provider layer is built in.

## Todo

- Update the older vendored copies when their upstream changes are wanted: `craft-atomic` (56 commits to `f3256fd`; needs `sha2`
  0.10 vendored/cached and review of the new API), `craft-dxf` (21 commits; ACIS region outlines and `paths` changes, re-apply the
  two `pub`s), `craft-zip` (8 commits; latest asks for `zip` 9.8.2, not in the offline cache). `cargo xtask craft-libs --online`
  lists them under "pinned before the reviewed commit".
- Optional next adoptions from the list above: `craft-csv` for non-UTF-8/SYLK tables, `craft-xls`/`craft-ods` for those workbook
  formats, `craft-metafile` for EMF+ comparison, `craft-svg`/`craft-pathops` for editable SVG and path operations.
