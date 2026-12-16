# 53. Package check (read-only)

Written 2026-12-07. `layoutcraft_vsdx::validate` looks at a `.vsdx` / `.vssx` package and says which part is wrong, without
opening or changing anything. It is the first step towards an Open and Repair command (a repair needs a diagnosis); nothing
repairs yet.

## What it checks (layer 1: the package)

| Rule | Severity | Fires when |
| --- | --- | --- |
| `zip-empty`, `zip-not-zip` | error | 0 bytes; no ZIP signature and no end record |
| `zip-unreadable` (+ `zip-directory-readable`, `zip-directory-warning`, `zip-directory-unreadable`, `zip-duplicate-name`) | error / info | the strict reader refuses the ZIP; what the central directory still lists is reported (lenient reader of `craft-zip`) |
| `opc-content-types-missing` | error | no `[Content_Types].xml` |
| `opc-part-without-content-type` | error | a part with neither a Default for its extension nor an Override |
| `opc-override-without-part` | warning | an Override names a part that is not there |
| `opc-package-rels-missing`, `opc-no-main-part` | error | no `_rels/.rels`, or none of its relationships names an existing document part |
| `opc-relationship-dangling`, `opc-relationship-id`, `opc-relationship-target` | error | an internal relationship points to a missing part, has a missing or repeated Id, or has an unusable target |
| `opc-rels-without-source`, `opc-rels-misplaced` | warning | a `.rels` part for a part that is not there, or outside a `_rels` folder |
| `xml-malformed`, `xml-not-utf8`, `xml-declaration-refused` | error | an XML part that does not parse, is not UTF-8, or has a DOCTYPE/ENTITY declaration (which the reader refuses) |
| `vsdx-not-a-drawing`, `vsdx-document-missing` | error | no `visio/` folder; no `visio/document.xml` |

Part names are compared without regard to case (OPC part names are case-insensitive). The report is ordered by part, rule and
message, so the same bytes always give the same list.

## Layers 2 and 3: the drawing's own elements (warnings)

Added 2026-12-16. Only parts that parse are looked at; all are warnings, because whether Visio refuses such a file was not measured.

| Rule | Fires when |
| --- | --- |
| `vsdx-root-element` | the root element of `document.xml`, `pages.xml`, `masters.xml`, a page or a master is not the one the format names (`VisioDocument`, `Pages`, `Masters`, `PageContents`, `MasterContents`) |
| `vsdx-entry-without-id` | a `Page` or `Master` entry has no `ID` |
| `vsdx-entry-without-rel` | the `Rel` of a `Page` or `Master` has no `r:id` (an entry with no `Rel` at all is no finding: Visio-saved stencils have pages and masters with no contents) |
| `vsdx-rel-unresolved` | the `r:id` names a relationship that the part's `.rels` does not declare |
| `vsdx-shape-without-id`, `vsdx-cell-without-name`, `vsdx-connect-incomplete` | a `Shape` without `ID`, a `Cell` without `N`, a `Connect` without `FromSheet` or `ToSheet` |
| `vsdx-duplicate-shape-id`, `vsdx-connect-dangling`, `vsdx-master-missing` | (layer 3, earlier) a repeated shape ID, a `Connect` to a shape that is not on the page, an instance of a master the drawing does not list |

Measured on this machine (2026-12-16): every third file of the private `examples/` tree (1,733 `.vsdx/.vssx/.vstx/.vsdm/.vssm/.vstm`
files). The first version of the rules also fired when a page or a master had no `Rel` (463 of 743 files in a first sweep, 2 of 1,733 for
masters alone: stencils that Visio saved hold such entries), so that case is not a finding. With the final rules none of the new rules
fired on any of the 1,733 files. Tests: `layoutcraft-vsdx/tests/validate.rs` (a package made by our writer, broken in one way each).

Not yet: formulas that parse, and Open and Repair applying fixes for these findings (repair only applies fixes that have evidence).

## Where it is

- `layoutcraft-vsdx/src/validate.rs`; tests in `layoutcraft-vsdx/tests/validate.rs` (packages made by our own writer and broken in one
  way each).
- `Engine::validate_package(bytes)` returns the report as JSON; a file in an old format (`.vsd`, `.vdx`, ...) is answered with an info
  line, because it is converted when opened.
- MCP tool `validate_package` (path below the root folder), wasm export `vl_validate_package` (no JavaScript caller yet: the web shell
  changes only for a proven shell bug, `AGENTS.md` rule 10), desktop File > Check a file....
- `Engine::stencil_open` refuses a damaged or non-stencil file in plain words (`not_a_drawing.rs`), not with the ZIP reader's words
  (Visio refuses the same files: "cannot open the file or a component in the file because it is corrupt"). A 0-byte stencil opens as a
  stencil without shapes (answer `empty: true`), because Visio does ([54](54-my-shapes.md)).

## Evidence

Public: ECMA-376 part 2 (Open Packaging Conventions) for content types, relationships and part names; the file format
documentation for the parts of a drawing. No Visio code or assets were used (rule 14).

Measured on this machine (2026-12-07): the check over 1,678 `.vsdx/.vssx/.vstx/.vsdm/.vssm/.vstm` files of the private `examples/` tree
(every second file of the sorted list): 1,672 gave no error. The 6 with errors: 3 fuzzer files (multi-volume, truncated directory, no
end record), one file that is not a ZIP, one hand-made `.vsdx` without `[Content_Types].xml`, and one without its `docProps/`
parts although `_rels/.rels` names them. No false positive was found. Whether Visio opens the last two was not tried.

## Limits

- The check says what the package breaks, not whether Visio would open it.
- A very large file is read whole.

## Related: repair, and the corpus sweep

Open and Repair (docs/55) runs this check on its result. On 5,037 Visio-saved files from the local corpus the check raised no error; drawing-level
findings (layer 3) are warnings only, because how Visio treats them has not been measured. A relationship to a part that is not there is a
warning, not an error: Visio opens such a file.