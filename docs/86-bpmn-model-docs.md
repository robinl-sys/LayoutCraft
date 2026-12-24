# 86. Model-wide BPMN documentation (first slice)

Status: first slice built 2026-12-24 in the BPMN implementation loop (BP-60/BP-80). Scope, formats, selection and order, tests and
remaining work of the model-wide documentation exports. Built from the per-page documentation builders (`bpmn_documentation`, docs/80
and docs/84); no new renderer and no copied template, style or wording.

## What this slice adds

- **One interactive HTML document for the drawing (static site in one file):** `Engine::bpmn_model_documentation` returns the
  model-wide HTML with:
  - a process list across the selected pages, each entry linking to its page section (`#page-1`, `#page-2`, ...);
  - a search box that filters the process list and the element table rows by text (names, types, lanes, documentation, performers,
    attribute values), with a count of elements shown;
  - an element table per page with anchors (`#page-1-el-Task_Check-1`, ...) so an element's documentation has a deep link; safe rich
    documentation is rendered by the existing subset and plain text is escaped;
  - inline diagrams (the page's SVG), notes per page, one glossary and print CSS; no external script, font or image is loaded.
- **One Word document for the drawing:** `Engine::bpmn_model_documentation_docx` writes a `.docx` with a section per selected page
  (processes, diagram picture, elements table, notes) and one glossary; the page order is kept and every page picture has its own
  relationship and media part.
- **One CSV and one Excel workbook for the drawing:** the elements tables of the selected pages in one table with a **Page** column
  first, then Name, Type, Pool / lane, Documentation, Performers when present, and the attribute columns; the existing per-page exports
  keep their columns.
- **Selection and order:** `pages: [1, 0]` selects and orders the pages; `None` means every page in drawing order. A page without BPMN
  shapes is left out; selecting a page twice, an unknown page, no page, or a drawing with no BPMN page is refused with a plain
  sentence. `title` sets the document title (default: the drawing's name or "Process documentation").
- **App and MCP:**
  - File > Export offers `Model documentation (HTML...)`, `Model elements (CSV...)`, `Model elements (Excel...)` and
    `Model documentation (Word...)`; the app exports all pages in drawing order.
  - MCP `export` gains formats `bpmn-model-doc` (interactive HTML), `bpmn-model-csv` (CSV), `bpmn-model-xlsx` and
    `bpmn-model-docx` (both need a path), with optional `pages` and `title`; with `path` the text is written below the root, without it
    it is returned. The tool count stays 134 (no new tool name).

## Tests

- `cargo test -p layoutcraft-engine --test bpmn_model_docs --offline`: selection and order, title escaping, process list links,
  search box and filter script, element anchors and deep links, safe rich documentation, performers and attribute columns, CSV and
  XLSX Page column and rows, Word sections/pictures in the chosen order, and refusals (empty selection, duplicate/unknown page, and a
  drawing without a BPMN page).
- `cargo test -p layoutcraft-mcp --offline`: the four formats through `export`, return text and path writing, refusals and the root
  check.
- `cargo test -p layoutcraft-app --bin layoutcraft-app --offline`: the Export pane lists the model-wide formats and the desktop export
  writes them.

## Limits / what remains of BP-60/BP-80

- **Not built yet:** a selection/order wizard window (the engine and MCP accept `pages`; the app exports every page in drawing order);
  user templates/styles beyond the built-in CSS; a separate PDF writer for model-wide documentation (the HTML has print CSS and can be
  printed to PDF in a browser); Wiki/SharePoint/cloud publishing; and a separate batch/command-line publisher (the app and MCP are the
  entry points; MCP has no folder/site writer because the HTML is one self-contained file).
- Search is a plain client-side substring filter over the rendered text; there is no indexed/full-text search or search across
  attribute definitions.
- The diagrams are inline SVG from the existing renderer; the Word pictures are 2x PNGs of each page. Word files were checked as
  packages in tests but not opened in Word; the HTML was not checked by eye in a release build, and nothing was compared with Bizagi
  Modeler or Visio.
- Model-wide publishing reads every selected page through `bpmn_documentation`, so a page with no BPMN shapes is skipped rather than
  represented by an empty section.

## Engine and app surface

- `rust/layoutcraft-engine/src/bpmn_model_docs.rs`: `BpmnModelDocumentation`, `Engine::bpmn_model_documentation`,
  `Engine::bpmn_model_documentation_docx`; HTML/CSS/JS is our own, safe text through `escape_html` / the documentation subset.
- `rust/layoutcraft-engine/src/bpmn.rs`: `ElementRow` carries the element id for the anchors; documentation internals opened to the
  model module (`pub(crate)`).
- `rust/layoutcraft-app/src/main.rs`: four Export pane entries (`html-model-doc`, `csv-model-doc`, `xlsx-model-doc`, `docx-model-doc`)
  and `desktop_export` branches; locale keys `export.format_*_model_doc` and `app.the_model_*` in English, German and Spanish.
- `rust/layoutcraft-mcp/src/lib.rs` and `tests/oracle/tools-list.json`: `export` formats, `pages` and `title` arguments, description.
