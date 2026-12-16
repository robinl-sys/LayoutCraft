# 54. My Shapes folder and empty stencils

Written 2026-12-07.

## Measured in Visio (hidden instance of its own, Visio 16.0 build 14332, copies in a scratch folder)

| What | Result |
| --- | --- |
| `Application.MyShapesPath` | `Documents\My Shapes` of the user |
| `Documents.OpenEx` on a 0-byte `.vssx` | opens: `Type` 2 (stencil), 0 masters, no error |
| the same on a 0-byte `.vss` | the same |
| a `.vssx` cut in half | error: "Visio cannot open the file or a component in the file because it is corrupt." |
| a text file named `.vssx` | the same error |
| a healthy stencil | opens as `Type` 2 |

A real My Shapes folder on the measuring machine holds a 0-byte `Favorites.vssx` (what Visio keeps when nothing was favoured), a
`desktop.ini` and a folder `_private` with an icon only. Not measured: how Visio's own menu lists subfolders (listing one level down under
a heading is our choice, taken from how the folder is used, and has not been compared with Visio's menu).

## What LayoutCraft does

- `layoutcraft-app/src/myshapes.rs`: `scan` lists the stencils (`.vssx`, `.vssm`, `.vss`, `.vsx`) directly in the folder and one level
  down in each subfolder (a subfolder with no stencil is left out), by name without regard to case, never failing (a missing or unreadable
  folder is an empty list). Only names are read. At most 500 are listed and the rest are counted in the menu.
- More shapes > My Shapes shows the list: the stencils directly in the folder first, then each subfolder's name as a heading over its
  stencils. The folder is read when the menu is open (not again within two seconds), never at start-up. The folder is
  `Documents\My Shapes`, or the first line of `myshapes.txt` in the app's own settings folder (no dialog for it yet).
- A folder can hold a whole stencil set: Microsoft's built-in stencils alone are dozens of files, a metric and a US version of each
  (`ado`, `ado-m`, `ads`, `ads-m`, ...). Those files are in the user's folder, not in the product. The list is capped at 60% of the window (at most 420 px)
  and scrolls, so it stays on screen, and a search field above it narrows it by file name. This replaced the unbounded submenu of #290.
- Choosing a stencil opens it like Open stencil file...; one that is open already is shown, not opened again.
- An empty stencil opens (Visio does) and the pane says "This stencil has no shapes."
- The browser build has no folder access and has no My Shapes menu.

## Not done

- A dialog to choose another My Shapes folder (the Windows file dialogs of the app are hand-written and have no folder picker).
- Search in stencils that are not open (decide after using the menu).

## Added later

- Ctrl+click on a stencil in the list opens it without collapsing the one that is shown.
- Probe 2 (2026-12-07, hidden Visio instance): Visio opens a file with a relationship or Override to a part that is not there, and a page that is not
  well formed opens empty; a missing `[Content_Types].xml` or `_rels/.rels` is refused. See docs/55.

## Quick Shapes and metric / US variants (todo T2-06)

2026-12-16. Code: `layoutcraft-app/src/quick_shapes.rs`.

- **Quick Shapes.** Each time a master is put on a page the app counts it under the stencil's name and the master's name (not the numbers of one session) in `quick-shapes.txt` of the settings folder (the per-user folder, or the portable one; `docs/48`). The Shapes pane shows a "Quick Shapes" area above "Recently used": the six most placed masters of the stencils that are open, most placed first, ties in stencil order, masters nobody placed left out; with a search text the area is hidden as the recent list is. A master of a stencil that is not open is not offered. The file keeps the 300 most used masters.
- **Variants.** Visio's stencil files come in pairs in one folder, `NAME_U` (US units) and `NAME_M` (metric). Options > "Stencil pairs (US units and metric)" chooses "The file I choose" (the default: nothing changes), "US units when there is a pair" or "Metric when there is a pair", kept in `units-variant.txt`. Opening a stencil file that is the other half of a pair then opens the preferred half instead when that file exists beside it; the status line names the stencil that opened. A file that is not one of a pair, or has no partner, opens as chosen.
- **Tests.** Counting, round trip and the 300 limit, the order and the left-out masters, the pair swap (both ways, lower case, no partner, not a pair, no preference) in `quick_shapes.rs`; the area appears in the pane after placing and heads with the most placed (app test). A test run never reads or writes the user's own settings files.
- **Not built / not checked:** the pair is found by the `_U` / `_M` file name ending only, which is what the Visio stencil files use as far as the files seen show; it is not checked against a Visio install here, and stencils named otherwise are never paired. Quick Shapes are one list for all drawings, not per stencil, and not the AutoConnect mini toolbar's choice (`docs/43` row 5 still lists that).

