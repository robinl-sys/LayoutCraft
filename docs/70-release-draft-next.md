# Draft notes for the next release (superseded: release 0.2.5 used the changelog section instead)

2026-12-16. This is the draft that step 2 of [the release checklist](68-release-checklist.md) asks for, written from `CHANGELOG.md` ("Not released yet", including
the part marked "On a branch, not merged yet", which is pull request 326) and from the notes of each change in `docs/48`, `52`, `53`, `54`, `69`.
**Nothing has been published, tagged or versioned.** The version number is the maintainers' choice (the last release is 0.2.0; the work since adds features,
so a minor version fits). Before publishing, a person checks every line against the merged pull requests (the checklist says to use their bodies, not titles).

## Highlights (for the top of the release)

- **Safer work:** AutoRecover keeps a copy of unsaved changes and offers it after a crash; the file itself is never overwritten.
- **Print properly:** headers and footers, and on Windows printing straight to a printer.
- **More ways in:** a diagram from a CSV table, Mermaid flowcharts (MCP), AutoCAD drawings, and draw.io and Excalidraw files that say what was left out.
- **Connectors you can pin** to the route you gave them, and a larger MCP toolbox for AI assistants.
- **Built-in stencils in the Shapes panel**, with a Quick Shapes area of the most placed shapes.

## New in the desktop app

- AutoRecover (Options: on or off, every 1 to 30 minutes). After a crash "Recovered drawings" lists the copies; Open makes an unsaved drawing, so Save asks for a name.
- Print: header and footer (left, centre, right; the title, the date, the page and the number of pages); on Windows the pages go to the printer you choose, "Open as PDF" stays.
- File > "Diagram from a table...": a box per CSV row, a connector from each row's parent; a preview shows what will be drawn and what is wrong in the table.
- File > "New from template...": `.vstx` templates from a folder you choose and the usual Office template folders; the new drawing is unsaved.
- Hover tips: a "Screen tip" field for a shape (stored as Visio stores it), shown when the pointer rests on the shape.
- Right-click a page tab: move or copy the selection to that page.
- Shapes pane: Quick Shapes; Options: US units or metric for stencil pairs.
- Names for screen readers on the shape search, layer name, icon-only ribbon buttons and the template window, with a test of the control names.

## New for AI assistants (MCP)

- `import_table` (a diagram from CSV text or a file) and `import_mermaid` (a flowchart on a new page); both report what they could not draw. 80 tools in all.

## Better fidelity and fixes

- The file check reports more problems as warnings (wrong root element, missing IDs, broken relationships, incomplete connections).
- Text with a coloured background on a plain shape, themes written with spaces or double quotes, and labels on drawings with several theme parts are drawn as Visio draws them.
- draw.io: the module, curly bracket and UML frame shapes are drawn as themselves.
- `shape_parts` and a Parts list in the inspector: recolour one part of a stencil shape.

## Known limits (say them in the notes)

- Windows printing sends each page as a picture (up to 300 dpi); no paper-size or tray choice, no cancel, and the window waits while a long drawing prints.
- The print preview does not show the header and footer.
- AutoRecover covers the one open drawing; the browser build has no AutoRecover.
- Mermaid: subgraph frames are drawn; no styles, no export; flowcharts only. CSV: columns are chosen by number; a tree or a grid only.
- Pages: dragging shapes onto a page tab, Ctrl+drag of a page edge and page links are not built.
- The browser shell is being replaced; its preferences are not extended (`docs/07`).
- Accessibility: keyboard-only creating and connecting of shapes, and a screen reader's view of the page, are open (issues 327, 328); the review covered the main screens only.
- The Windows builds are not signed until the code signing policy takes effect (`docs/50-code-signing-policy.md`).

## What was checked and what was not (copy into the release pull request)

Checked by tests on the branch (the crates of each change: engine, vsdx, render, mcp, wasm, app; the last full runs ended with exit 0). **Not run by an agent:** the full gate
with the private corpus and Visio on a maintainer's machine, `cargo xtask provenance`, `cargo xtask notices --check`, the public build, the wasm build, the oracle scripts, the
release workflow's dry run.
**Never tried on a real machine, so a person should try them before publishing:** printing to a real printer on Windows (a job to "Microsoft Print to PDF" is the safe first
test: two pages, a header and footer, look at the picture's place and size); AutoRecover after really ending the app from the task manager; the Diagram from a table window by
hand; stencil pairs (`_U` / `_M`) with the real Visio stencil files.

## Checklist status (agent column: only preparation; steps 4 to 7 are a person's)

| Step | State |
|---|---|
| 1 Collect what changed | draft above, from the changelog; needs a check against the pull request bodies |
| 2 Release notes | this draft; move "Not released yet" under the version and date when releasing |
| 3 Front page (README) | **not done**: recount the parity rows, the MCP tool count (80), the supported files, the download text |
| 4 Version and licence list | **not done**: version bump, `cargo xtask notices` |
| 5 Checks before tagging | **not done** (see above) |
| 6 Dry run | **not done** |
| 7 Tag and publish | a person |
