# 86. Model-wide BPMN documentation

Status: six slices built 2026-12-24 in the BPMN implementation loop (BP-60/BP-80): the first slice covers the model-wide formats,
selection and order; the second slice adds the built-in classic style and the app page/title/style wizard; the third slice adds the
model-wide PDF writer; the fourth slice adds per-page element selection; the fifth slice adds the command-line batch publisher; the
sixth slice adds user-editable style files. Scope, formats, selection, styles, PDF layout, CLI, style files, tests and remaining work
of the model-wide documentation exports. Built from the per-page documentation builders (`bpmn_documentation`, docs/80 and docs/84); no new renderer and no copied
template, style or wording.

## What is built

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
- **Per-page element selection (fourth slice):** `BpmnModelDocOptions` carries `pages`, `title`, `style` and `elements`:
  `(page, ids)` pairs restricting that page's elements table to the listed BPMN element ids (flow nodes and sequence flows).
  `Engine::bpmn_model_documentation_with_options`, `bpmn_model_documentation_docx_with_options` and
  `bpmn_model_documentation_pdf_with_options` apply the filter to HTML, CSV, XLSX, Word and PDF; the existing methods keep their
  signatures and delegate with `default` style, all pages and every element. A page not listed in `elements` includes every element;
  an empty id list includes none (the page keeps its processes and diagram and says no rows are included). Rows keep the table's
  natural document order, not the order of the id list. `Engine::bpmn_model_documentation_elements(page)` lists the selectable
  elements (`id`, `name`, `kind`) for the UI. Unknown, blank or duplicate ids, a duplicate filter page, a filter page that is not
  among the selected pages, and a missing page are refused with plain sentences.
- **One PDF document for the drawing (third slice):** `Engine::bpmn_model_documentation_pdf` writes one PDF with an A4 cover page
  (title, intro note, process list with page names), then one section per selected page starting on a new page: its processes, a
  "Diagram" heading and an embedded 2x Flate-compressed RGB picture of the page, the elements table (repeating its header when a table
  continues on a new page, splitting a tall row by lines), and the page's notes, followed by one glossary and footer page numbers
  ("Page N of M") with the document title. `bpmn_model_documentation_pdf_with_style` adds the built-in styles: `default` uses
  Helvetica text and light grey rules/table headers; `classic` uses Times text, deep-blue headings and rules, warm paper and tinted
  table headers. Text uses the standard PDF fonts with WinAnsi encoding; characters outside Windows-1252 print as `?`.
- **Built-in styles (second slice):** `MODEL_DOC_STYLES = ["default", "classic"]`, used through
  `Engine::bpmn_model_documentation_with_style`, `Engine::bpmn_model_documentation_docx_with_style` and
  `Engine::bpmn_model_documentation_pdf_with_style` (the no-style methods use `default`). `classic` appends CSS overrides to the HTML (serif body text, deep-blue headings and rules, warmer paper, tinted table
  headers) and gives the Word Title/Heading 1/Heading 2 styles a Georgia typeface, deep-blue colour and slightly larger sizes; the
  content, selection rules and table columns are the same. An unknown or empty style is refused with a plain sentence.
- **App wizard (second and fourth slices):** File > Export shows a `Pages and title...` button and a summary line for the five
  model-wide formats and opens the model documentation window (`rust/layoutcraft-app/src/model_docs_ui.rs`): title text field,
  style choice (`Default` or `Classic (serif)`), the ordered list of pages to publish with Move up, Move down and Remove, an
  `Elements (chosen of total)` button per page, an All pages button, the list of other pages with Add, and Done. The Elements button
  expands a checklist of the page's flow nodes and sequence flows (name, type and id) with All elements, No elements and Hide
  elements; an unchecked element is left out of the elements tables of every format, while processes and the diagram stay. If any
  published page leaves elements out, the Export pane adds a note under the summary line. The wizard only holds choices and changes
  nothing in the drawing; the Export button passes the title, page order, style and element selections to the engine. Element
  choices reload when the drawing revision or page list changes, keeping unchecked ids that still exist and checking new elements
  and pages. If the drawing's pages change, the wizard keeps reordered and removed pages and adds only pages past the old end.
- **User-editable style files (sixth slice):** `BpmnModelDocStyle` and `BpmnModelDocStyle::parse_json` read a JSON style file and
  `BpmnModelDocOptions.custom_style` overrides the built-in `style`. The JSON object accepts optional `name` (1 to 80 characters,
  default "Custom"), `basedOn` (`default` or `classic`), `serif` (true or false) and the colours `paper`, `body`, `heading`, `muted`,
  `rule`, `grid` and `headFill` in `#rrggbb` form; missing fields come from the base style. Unknown fields, wrong types and bad colours
  (and a blank or overlong name) are refused with plain sentences, and a style constructed by hand is validated when used. The custom
  style changes the HTML CSS overrides (text family, paper/body/heading/link colours, table borders and header fill, target
  highlight), the Word Title/Heading 1/Heading 2 styles (Georgia when serif, the heading colour and larger serif headings) and the PDF
  theme (Times or Helvetica, paper, text, heading, muted, rule, grid and table-header colours); content, layout, selection and element
  rules stay the same. The app wizard has `Load style file...` (desktop file chooser; unavailable in the browser), adds the loaded
  style to the style choice as its name and offers `Use a built-in style`; a bad file keeps the current style and shows the reason.
  MCP `export` accepts `style` as `default`, `classic` or a style object, and `styleFile` as a path below the root (give one or the
  other); CLI `--publish-doc` accepts `--style-file <json>` (not together with `--style`).
- **Command-line batch publisher (fifth slice):** `layoutcraft-app --publish-doc <file>... --out <folder> [--format html|pdf|docx|csv|xlsx]
  [--style default|classic | --style-file <json>] [--title <text>]` publishes every input without opening a window. Inputs may be `.bpmn`, `.bpm` (read
  only), `.vsdx` or `.layoutcraft.json`; each is published with all pages and all elements to `<folder>/<name>.<ext>` (the output
  folder is created when missing), and `<folder>/publish.log` gets a tab-separated `OK` or `ERROR` line per input plus a `Summary: N
  published, M failed` line. One failing file (unreadable, bad extension, malformed model or export refusal) does not stop the others;
  two inputs that would write the same output file in one run fail the second. Exit codes: 0 all published, 1 one or more files
  failed, 2 usage or output folder error. `--format` accepts lower or upper case; `--out=...` and `--title=...` forms are accepted
  too. The engine surface is `BpmnModelDocFormat` (parse, name, extension) and
  `Engine::bpmn_model_documentation_export(format, options)` returning bytes, included page count and extension; the app's
  `desktop_export_model` calls the same method.
- **App and MCP:**
  - File > Export offers `Model documentation (HTML...)`, `Model elements (CSV...)`, `Model elements (Excel...)`,
    `Model documentation (Word...)` and `Model documentation (PDF...)`; without opening the wizard the app exports all pages in drawing
    order, with the default style.
  - MCP `export` gains formats `bpmn-model-doc` (interactive HTML), `bpmn-model-csv` (CSV), `bpmn-model-xlsx` and
    `bpmn-model-docx` (both need a path), plus `bpmn-model-pdf` (needs a path), with optional `pages`, `title`, `style` (`default`,
    `classic` or a style object; default `default`), `styleFile` (a style JSON file below the root) and `elements` (a list of
    `{page, ids}` objects, at most one per page); with `path` the text is written below the root, without it it is returned. The tool
    count stays 134 (no new tool name).

## Tests

- `cargo test -p layoutcraft-engine --test bpmn_model_docs --offline`: selection and order, title escaping, process list links,
  search box and filter script, element anchors and deep links, safe rich documentation, performers and attribute columns, CSV and
  XLSX Page column and rows, Word sections/pictures in the chosen order, the classic style in HTML and Word (Georgia and `12355B`),
  default Word without Georgia, unknown-style refusals, PDF cover/sections/images/tables/glossary/page numbers/style fonts, a
  long table that paginates with a repeated header, per-page element selection across HTML, CSV, XLSX, Word and PDF (including an
  empty selection), element choice listing, user style JSON parsing and validation (basedOn, defaults, unknown fields, bad types and
  colours), custom styles across HTML, Word and PDF (serif and sans, heading colour, paper), and refusals for bad selections (empty
  selection, duplicate/unknown page, bad element ids or pages, and a drawing without a BPMN page).
- `cargo test -p layoutcraft-engine --offline --lib pdf::tests`: an embedded image on a vector PDF page writes its XObject, resources
  and xref offsets; the existing vector and picture page tests still pass.
- `cargo test -p layoutcraft-mcp --offline`: the formats through `export`, return text and path writing, `style: "classic"` in
  HTML, Word and PDF, a style object and `styleFile` below the root, bad style fields/colours, files outside the root, giving style
  and styleFile together, unknown/non-text style refusals, other refusals and the root check.
- `cargo test -p layoutcraft-app --offline`: the Export pane lists the model-wide formats (including PDF), the desktop export writes
  them, the wizard choices (custom title, selected page order, classic style, custom style and an element filter) reach
  `desktop_export_model`, an unknown style is refused, the wizard window is drawn on the Export page, and its unit tests cover
  loading, removed pages, template fallback, unchecked elements and loading/clearing a user style. The CLI unit tests cover argument
  parsing, style files and output stems; the `publish_doc` integration tests run the app binary with good, broken, styled and PDF
  inputs and check outputs, `publish.log`, exit codes and usage errors.

## Limits / what remains of BP-60/BP-80

- **Not built:** Word `.dot`/`.docx` template files, logos or watermarks (the user style file is our own JSON palette and serif
  choice, not a Word template); Wiki/SharePoint/cloud publishing (out of scope unless the maintainer asks). The batch publisher
  writes one file per input into the output folder, not a web site folder tree; it always publishes all pages and all elements with
  one style and optional title for the whole run, has no saved preferences and overwrites `publish.log` each run (no timestamps).
- Element selection filters the elements tables only; the diagram picture, the process list and the page notes stay complete, and
  rows keep their table order rather than the id list's order. The element checklist is per selected page; a page's unchecked ids
  are kept while the drawing's revision and page list stay the same.
- The classic and custom Word styles change only the Title/Heading 1/Heading 2 paragraph styles, not body or table runs; the classic
  and custom HTML styles are CSS overrides on top of the default stylesheet, not a separate layout template system. A custom style has
  no logo, watermark, page size, margins or column changes. The PDF is a plain document with no bookmarks, internal links, search or
  tagged structure; its text uses the standard PDF fonts (WinAnsi; a custom serif style maps to Times, a sans style to Helvetica) and
  its diagram pictures are 2x RGB images, not vector drawings.
- Search is a plain client-side substring filter over the rendered text; there is no indexed/full-text search or search across
  attribute definitions.
- The diagrams are inline SVG from the existing renderer; the Word pictures are 2x PNGs of each page and the PDF pictures are 2x
  Flate-compressed RGB images. Word files were checked as packages in tests but not opened in Word; the PDF was not opened in a PDF
  viewer and the HTML and wizard were not checked by eye in a release build, and nothing was compared with Bizagi Modeler or Visio.
- Model-wide publishing reads every selected page through `bpmn_documentation`, so a page with no BPMN shapes is skipped rather than
  represented by an empty section.

## Engine and app surface

- `rust/layoutcraft-engine/src/bpmn_model_docs.rs`: `BpmnModelDocumentation`, `BpmnModelDocOptions`, `BpmnModelDocStyle`,
  `BpmnModelDocElement`, `BpmnModelDocFormat`, `BpmnModelDocExport`, `MODEL_DOC_STYLES`, `Engine::bpmn_model_documentation`,
  `Engine::bpmn_model_documentation_with_style`,
  `Engine::bpmn_model_documentation_with_options`, `Engine::bpmn_model_documentation_docx`,
  `Engine::bpmn_model_documentation_docx_with_style`, `Engine::bpmn_model_documentation_docx_with_options`,
  `Engine::bpmn_model_documentation_pdf`, `Engine::bpmn_model_documentation_pdf_with_style`,
  `Engine::bpmn_model_documentation_pdf_with_options`, `Engine::bpmn_model_documentation_elements`,
  `Engine::bpmn_model_documentation_export`; HTML/CSS/JS is our own, safe text through `escape_html` / the documentation subset.
- `rust/layoutcraft-engine/src/bpmn_model_pdf.rs`: the PDF layout (cover, per-page sections, diagram pictures, table wrapping and
  pagination, glossary, footer); `rust/layoutcraft-engine/src/svgpdf.rs` (`PdfImage`, `text_codes_lossy`) and `pdf.rs` (vector pages
  can carry embedded Flate RGB images) support it.
- `rust/layoutcraft-engine/src/bpmn.rs`: `ElementRow` carries the element id for the anchors; documentation internals opened to the
  model module (`pub(crate)`).
- `rust/layoutcraft-app/src/main.rs`, `model_docs_ui.rs` and `cli_publish.rs`: five Export pane entries (`html-model-doc`,
  `csv-model-doc`, `xlsx-model-doc`, `docx-model-doc`, `pdf-model-doc`), `desktop_export_model`, the page/title/style/element wizard
  with user style loading (`file_dialog::open_style`), and the `--publish-doc` batch mode with `--style-file`; locale keys
  `export.format_*_model_doc`, `app.the_model_*`, `modeldocs.*` and the style file dialog texts in English, German and Spanish;
  `tests/publish_doc.rs` drives the batch mode through the app binary.
- `rust/layoutcraft-mcp/src/lib.rs` and `tests/oracle/tools-list.json`: `export` formats (`bpmn-model-pdf` included), `pages`,
  `title`, `style` and `elements` arguments, description.
