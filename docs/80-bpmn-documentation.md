# 80. BPMN documentation and typed extended attributes

Status: BP-75 and BP-76 built in the engine, the desktop app, the MCP server and the documentation exports. Date: 2026-12-24. Scope:
authoring process and element documentation on a drawn BPMN page, typed extended attributes shared across element types, their storage in
the drawing and in `.bpmn`, and their input and output. It is not BPMN execution and makes no conformance claim. The analysis that led here
is in the private analysis workspace (not part of this repository).

## What this adds

- **Process and element documentation.** Process documentation is stored by process id in the document metadata part (see below);
  element documentation is the Shape Data row `BPMN_Documentation` on the element's shape or connector. Both can be written in the
  desktop app (Process > Documentation) and over MCP (`set_bpmn_documentation`), read by `Engine::bpmn_docs_page` / `get_bpmn_docs`, and
  merged into the `.bpmn` file as standard `<documentation>` elements. Imported documentation becomes the row when the file is drawn, so
  saving and reopening the `.vsdx` keeps it. Clearing writes an empty row or an empty process entry so documentation carried from an
  imported file does not come back on export.
- **A safe rich-text subset.** Documentation is plain text or the HTML subset: paragraphs, bullet and numbered lists, bold (`strong`/`b`),
  italic (`em`/`i`), underline (`u`) and links (`http`, `https`, `mailto`). The parser drops scripts, styles, images and unknown markup,
  refuses unsafe links when the text is written through the API, and keeps literal angle brackets in plain text (`node <doc>` stays text;
  a text with a recognised HTML tag is parsed as HTML). Stored values have no line breaks in Shape Data. Imported Bizagi HTML with
  colours, fonts and spans is accepted leniently for display; the subset we write back is the one above.
- **Engine API.** `Engine::bpmn_docs_page(page)` / `bpmn_docs_json(page)` list processes, BPMN elements as drawn, applicable attribute
  values and definitions. `set_bpmn_element_documentation`, `set_bpmn_process_documentation` and the batch `apply_bpmn_docs_edits`
  (documents and values in one undo step) write them. `define_bpmn_attribute`, `remove_bpmn_attribute`, `move_bpmn_attribute`,
  `set_bpmn_attribute_value`, `export_bpmn_attributes_xml` and `import_bpmn_attributes_xml` manage the typed attributes. Each write is
  one undo step; a refused call changes nothing and adds no undo step.
- **Typed extended attributes.** A definition has an id, a name, a description, a type, its type settings, a Shape Data row, and the
  element types it applies to. Types built: `text`, `longText` (the rich subset), `number` (with optional minimum and maximum), `date`
  (`YYYY-MM-DD`), `choice` and `multiChoice` (options), `url` (http/https/mailto), `file` (a path or link text) and `table` (columns of
  text, number, date or choice). Values are validated before writing and stored in Shape Data rows named by the definition
  (`BPMN_Attr_<id>` for a new attribute; an imported `.bpm` keeps its row name when it is a valid Shape Data name). Updating a
  definition is refused when an existing value would become invalid. Removing a definition removes its rows from every page as one undo
  step. Sharing is the `appliesTo` list: abstract groups `anyTask`, `anyActivity`, `anyEvent`, `anyGateway`, `anyFlow`, `anyData`,
  `anyArtifact`, `pool`, `lane`, `all` or concrete BPMN types (`task`, `userTask`, `sequenceFlow`, ...).
- **Attribute exchange.** `export_bpmn_attributes_xml` writes a small XML format of our own (`layoutcraftAttributes`, namespace
  `https://layoutcraft.invalid/bpmn/attributes`, one `<attribute>` per definition with options, columns and appliesTo) and
  `import_bpmn_attributes_xml` reads it: `append` adds definitions (a repeated name is refused; a repeated id or row gets a fresh one),
  otherwise the definitions are replaced. Existing value rows stay, and keep matching a definition that uses the same row. File
  dialogs in the app and MCP tools `export_bpmn_attributes` / `import_bpmn_attributes` (below the MCP root) expose both.
- **BPMN file interchange.** Export writes documentation as `<documentation>` and the definitions and values as extension elements in
  our own namespace `https://layoutcraft.invalid/bpmn/metadata` (prefix `lcd`): `AttributeDefinitions` on `definitions`, `AttributeValues`
  on each element. Other BPMN tools ignore them; LayoutCraft reads them back. On import, our extension and Bizagi's
  `BizagiExtensions` `BizagiExtendedAttributeDefinitions` / `BizagiExtendedAttributeValues` are read into the definitions and Shape Data
  rows, and those attribute extension nodes are stripped and rewritten in our namespace so a re-export does not keep a stale copy;
  other Bizagi extension content (for example `BizagiProperties`) is kept. `.bpm` import maps `Documentation/*.xml` definitions and
  `ExtendedAttributeValues.xml` values the same way; the existing Shape Data rows of imported `.bpm` files stay.
- **Process documentation exports.** `bpmn_documentation` HTML/DOCX/XLSX/CSV renders the documentation safely (HTML subset in the web
  page, plain text in the tables) and adds one column per attribute definition in definition order when there are definitions. The
  attribute columns are omitted when the drawing has no attributes, so the four-column table of earlier versions is unchanged.
- **Desktop window.** Process > Documentation (ribbon command **Documentation**, id `bpmnDocs`, Process > Verify, next to Check Process
  and Simulate) opens a window with two tabs. **Documentation** edits the selected process's documentation and the selected BPMN
  element's documentation with a rich editor (B/I/U, link, bullet/numbered list, selected-character count, character limit). **Attributes**
  lists, adds, removes, moves, exports and imports definitions; edits the selected definition (name, description, type, options, range,
  columns, appliesTo); and edits the typed values of the selected element (text, rich long text, number, date, choice combo, multiple
  check boxes, URL/file, table rows). Saving documentation calls the engine's batch edit once; saving values does too. The window
  labels are in English, German and Spanish (machine translations).
- **MCP tools: 134 in all (125 when this note was written; three more in [82](82-bpmn-properties.md), three in [83](83-bpmn-connections.md) and six in [84](84-bpmn-performers.md)).** `get_bpmn_docs`, `set_bpmn_documentation`, `define_bpmn_attribute`, `delete_bpmn_attribute`,
  `move_bpmn_attribute`, `set_bpmn_attribute_value`, `export_bpmn_attributes`, `import_bpmn_attributes`. All paths stay below the root;
  refused calls are `isError` results and change nothing.

## Storage

| Where | What |
| --- | --- |
| `BPMN_Documentation` Shape Data row (element shapes and connectors) | Element documentation: plain text or the HTML subset, one line. A cleared existing row keeps an empty value to override imported documentation. |
| `layoutcraft/bpmn-metadata.json` package part | Process documentation by process id and all attribute definitions. Carried in the model JSON as the top-level `bpmnMetadata` field (`Document.extra`). Written with a content-type override and a relationship from `_rels/.rels`. |
| `BPMN_Attr_<id>` Shape Data row (or an imported row) | One attribute value per applicable element, as text (table and multiple-choice values as JSON text). |
| `BPMN_ProcessId` Shape Data row (pool shape or first element of a process) | The process id an imported file used, so a saved and reopened drawing exports the same process id and keeps its process documentation attached. |

The metadata part is not a Visio part; Visio ignores the unknown relationship and part, and whether Visio keeps it when it re-saves a
drawing was not tried. LayoutCraft's patch writer keeps it. Undo, redo, save, model JSON and MCP all go through the package bytes, so the
part is part of every revision token and every undo step.

## Rules and limits

- **Rich text:** paragraphs, bullet and numbered lists, bold, italic, underline and http/https/mailto links. No tables, images, font
  families, sizes or colours in documentation; those in an imported file are shown as plain text and lost when the text is edited and
  saved in the app. Lists are per line; a line is a paragraph or one list item. Links are checked (safe schemes only).
- **Attributes:** `text`, `longText`, `number`, `date`, `choice`, `multiChoice`, `url`, `file`, `table`. Not built: the Image type,
  embedded file bytes, a relative-path switch for file links, per-element-type ordering (one order for all definitions), required flags
  and default values. A `file` value is stored as its path or link text and is not opened or checked for existence. Number, date,
  choice and table cells are validated; text lengths are capped (32,000 characters for documentation and long text, 4,000 for a
  table cell; 200 table rows, 30 columns, 200 options). A stored table value is a JSON array of row objects with the column names as
  keys sorted alphabetically, so the stored text does not depend on whether another crate in the build enables `serde_json`'s
  `preserve_order` feature (`layoutcraft-mcp` does); fixed 2026-12-25 after the workspace CI build caught column-order text.
- **Bizagi mapping:** imported `LongText`/`Text`/`Number`/`Date`/`Combo`/`Radio`/`MultipleSelection`/`URL`/`FileLinked`/`FileEmbedded`/
  `Table` map to the types above; `Image` and unknown types are skipped with a note and their Shape Data rows stay. A choice without
  options or a table without columns falls back to text/long text with a note. Bizagi's `ExportAsTable`, `Visible`, `Color` and
  modification metadata are not modelled; options/table-column XML was written from the manual and the public schema shape, and our
  corpus has only `LongText` and `FileEmbedded` examples, so complex Bizagi attribute XML is not verified against a real file.
- **`.bpmn` import/export:** `lcd` extension elements are ours and ignored by other tools. Bizagi extension attributes are rewritten in
  our namespace, not in Bizagi's; no claim of Bizagi compatibility is made. The `.bpm` writer stays absent (read-only import, as
  before).
- **Exports:** process documentation is still one page per call (HTML, DOCX, XLSX, CSV); model-wide publishing, a PDF writer, templates
  and an interactive web output are not built (docs/81 lists them for the loop). Office files were not opened in Word or Excel.
- **Not tried by hand:** the window was not opened by eye (no release build looked at); covered by an app frame test that drives the
  window state and the save buttons. The rich editor has unit tests for its text/HTML conversions and formatting ranges. Nothing was
  compared with Bizagi Modeler's results.
- **MCP:** the eight new tools are in `tests/oracle/tools-list.json` (134 tools today), `docs/32` and the README count.

## Tests

- `rust/layoutcraft-engine/src/bpmn_docs.rs`: unit tests for rich text (safe subset, stripping scripts and unsafe links, plain lists,
  storage without line breaks), attribute definitions/validation, XML exchange, selectors.
- `rust/layoutcraft-engine/tests/bpmn_docs.rs`: four integration tests on the public `order-process.bpmn` and `minimal.bpm` fixtures and an
  own-written Bizagi-style extension fixture: writing process and element documentation, export as BPMN, published HTML/CSV, undo, save and reopen,
  model JSON metadata; defining, sharing, validating, moving, exporting/importing and removing attributes, values in the documentation
  table and `.xlsx`, `.bpmn` extension round trip; reading Bizagi HTML documentation and extension attributes and rewriting them;
  mapping a `.bpm` custom attribute and its description into a typed definition and Shape Data value.
- `rust/layoutcraft-mcp/src/lib.rs`: `bpmn_documentation_and_typed_attributes_work_over_mcp` covers the eight tools, refusals and
  revisions.
- `rust/layoutcraft-app/src/main.rs`: `process_documentation_window_saves_docs_attributes_and_values_in_one_undo_step` opens the
  window, edits drafts, checks one-undo saves and undo. Rich editor unit tests cover formatting ranges, lists and HTML storage.

## Limits of this step

- The attribute schema manager is a plain list and form; there is no drag-and-drop ordering, no attribute copy between drawings apart
  from the XML exchange, and no preview of how an attribute column will look before exporting.
- The rich editor formats whole character selections with buttons; there is no keyboard shortcut table for it yet and no paste of rich
  HTML from other applications (pasted HTML is treated as text; use the link field).
- Process documentation is keyed by process id; when a process is deleted its entry stays in the metadata until the drawing is edited
  (it is harmless and not shown for another process). A process renamed in the drawing keeps its id, so its documentation follows.
- `write_fresh_document` writes the metadata part when `Document.extra` has `bpmnMetadata`, so `open_model_json` keeps the definitions
  and process documentation. Master definitions are still not in model JSON, as before; a BPMN page reopened from model JSON alone loses
  its masters and cannot be documented or exported as BPMN again until it is saved as `.vsdx`.
