# 32. MCP server (Model Context Protocol)

`layoutcraft-mcp` (crate `rust/layoutcraft-mcp`, see also [35](35-mcp-native.md)) lets an AI assistant (Claude Code, Claude Desktop, any MCP client) create and edit LayoutCraft drawings. It drives the same engine
(`layoutcraft-engine`) as the desktop app and the browser shell, so every format they handle works here too. No network, no shell: stdio only, one JSON-RPC 2.0 message per line
(protocol revisions 2025-06-18, 2025-03-26, 2024-11-05; spec: modelcontextprotocol.io). It serves the 144 tools below. Until the JavaScript editor was removed ([42](42-javascript-removal.md)) a Node server,
`mcp/server.mjs`, served the same tool list; it is gone, and so is the need for Node or for a built `layoutcraft.wasm`.

## Start

```
layoutcraft-mcp --root <folder>
layoutcraft-app --mcp --root <folder>     (the same server, inside the desktop program: no window opens)
```

Build it with `cargo build --release -p layoutcraft-mcp` in `rust/` (the program is `rust/target/release/layoutcraft-mcp`, `.exe` on Windows); no package ships it any more: `layoutcraft-app --mcp --root <folder>` is the same server (see "One program" below).
Files are read and written only below `<folder>` (default: the current directory); a path outside it is refused. The drawing lives in memory until `save`.
An assistant connected this way can change files below that folder, so choose it with care.

Client configuration (Claude Code `.mcp.json`, Claude Desktop `claude_desktop_config.json`):

```json
{ "mcpServers": { "layoutcraft": { "command": "C:/path/to/LayoutCraft/layoutcraft-mcp.exe", "args": ["--root", "C:/path/to/my/drawings"] } } }
```

The program is started by the client, not by the app. On Linux and macOS use the same configuration with the path of your
`layoutcraft-mcp` (no `.exe`). The desktop app's Help > AI assistant (MCP) window writes the configuration for you.

For Claude Code: `claude mcp add layoutcraft -- C:/path/to/LayoutCraft/layoutcraft-mcp.exe --root C:/path/to/my/drawings`.

## Units

Inches. The origin is the lower left corner of the page and y grows upward (the tools convert from the engine's pixels). Page indexes start at 0.

## Tools

|
| `review_begin`, `review_changes`, `review_accept`, `review_reject` | review a batch of edits: mark Before, list what was added, removed or changed (and the Before picture of a page), then keep the batch as one undo step, keep only chosen differences (`review_accept` with `keep`, 0-based positions in `differences`; shapes and connectors on existing pages, one undo brings the whole batch back), or put the drawing back ([52](52-desktop-todo.md)) |
| `reply_comment` | answer a comment: a comment on the same page and shape that names its parent (`parent` in `list_comments`); deleting a comment deletes its replies ([52](52-desktop-todo.md)) |
| `import_mermaid` | draw a Mermaid flowchart (text or a file below the root) on a new page as one undo step; returns {page, nodes, connectors, losses} ([48](48-features.md)) |
| `import_table` | draw a diagram from CSV text or a file below the root (a box per row, a connector from each row's parent; columns by number or header name; `preview` true only reports) as one undo step; a file may also be an Excel workbook (`.xlsx`, `.xlsm`, `.xltx`, `.xltm`, `.xlsb`; `sheet` picks a worksheet, default the first visible one) ([48](48-features.md)) |
| `validate_package` | check a Visio package below the root without opening it: ZIP, content types, relationships, XML; returns `{opens, errors, warnings, diagnostics}` in a fixed order ([53](53-package-check.md)) | Tool | What it does |
|---|---|
| `new_drawing` | empty drawing, `width`, `height` (inches), `metric`, `name` |
| `new_from_template` | a new drawing from a built-in template of our own: `template` one of `flowchart`, `org-chart`, `timeline`, `network`, `floor-plan`, `cross-functional`, `basic-electrical`, `bpmn`; `metric` true for A4 paper (otherwise US Letter) ([52](52-desktop-todo.md)) |
| `open` / `save` | `.vsdx`, `.drawio`, `.excalidraw`, `.dxf` (open; a `.dxf` becomes a new drawing and the answer says what was not imported; a `.vsdx` with Visio BPMN-stencil Shape Data is mapped to the BPMN stencil and the answer says how many shapes/connectors mapped and how many were left as they are, [91](91-visio-bpmn-mapping.md)) and `.vsdx` (save), below the root |
| `export` | `svg`, `png`, `dxf`, `excalidraw`, `mermaid`, `mermaid-sequence`, `mermaid-classes`, `dot`, `graphml`, `xpdl` (the current page as XPDL 2.2) or `bpsim1`/`bpsim2` (the current page's simulation parameters as BPSim 1.0 or 2.0 XML, one Scenario per named scenario; notes are engine-side), `bpmn-doc`/`bpmn-csv`/`bpmn-xlsx`/`bpmn-docx` (one page), `bpmn-model-doc` (model-wide interactive HTML with process list, search, anchors and deep links), `bpmn-model-csv`, `bpmn-model-xlsx`, `bpmn-model-docx` and `bpmn-model-pdf` (model-wide, optional `pages` list in order, `title`, `style` `default`/`classic` or a style object, `styleFile` JSON file below the root, and `elements` list of `{page, ids}` to restrict a page's elements table; see [86](86-bpmn-model-docs.md)), `drawio` (all pages), `pptx` (all pages as slides, needs a path), `share` (read-only HTML); with `path` it writes the file, without it returns the text (`png`, `pptx` and the model-wide xlsx/docx/pdf need a path; for `png`, `scale` 0.1 to 8 or `dpi` 48 to 600 — 96 = screen size, not both — and `transparent` true leaves the paper colour out) |
| `list_pages`, `list_shapes` | pages with sizes and shape counts; shapes with id, type, x, y, w, h, rotation, text, fill, line |
| `document_revision` | the drawing’s current revision token as `{revision}` (16 hex digits of its saved state); every tool takes an optional `expectedRevision`, and a call whose value is not the current revision is refused before it runs and changes nothing |
| `page_breaks` | where the printer cuts a page into sheets: `x` and `y` cut positions in inches from the lower left, `sheets` [across, down]; empty when one sheet holds it ([52](52-desktop-todo.md)) |
| `draw_shape` | `kind` rectangle / rounded / ellipse / diamond / triangle / textbox / line, corners `x0 y0 x1 y1`, optional `text` and `style` |
| `draw_path` | `kind` polyline / polygon / curve / arc through `points` (`bow` for an arc), optional `text` and `style` |
| `edit_points` | `action` list / move / insert / delete / bend on the points of a freeform shape |
| `fit_curve` | fit a smooth spline through the points of an open polyline or freeform shape (Home > Tools > Fit Curve); one undo step |
| `add_connector` | draw a connector from `from` to `to`; each end is glued to a shape (`id`, `side` 0 whole shape / 1 top / 2 right / 3 bottom / 4 left) or loose at a page position (`x`, `y` in inches) |
| `insert_shape_on_connector` | insert a new default-size shape (`kind` rectangle, rounded, ellipse, diamond, triangle or textbox) halfway along connector `connector`: the connector is split into two (glued ends stay glued, loose ends stay put, route style and line ends kept) in one undo step; returns the new shape id |
| `set_text`, `style_shapes`, `delete_shapes` | text, style (fill, line, weight, pattern, fontPt, fontFamily, textColor, bold, italic, underline, fillTrans, lineTrans, shadow, beginArrow, endArrow, lock: the position, size, turn and delete locks, which these tools do not check), delete |
| `move_shapes`, `rotate_shapes`, `flip_shapes` | move by (dx, dy) inches, rotate by degrees counter-clockwise, mirror |
| `align_shapes`, `distribute_shapes` | left / center / right / top / middle / bottom to the first shape; even spacing of three or more |
| `group_shapes`, `ungroup_shape`, `reorder_shapes` | group (returns the group id), ungroup, front / back / forward / backward |
| `list_connectors` | the connectors of a page and what they are glued to |
| `apply_quick_style` | give shapes one quick style of the Shape Styles gallery (`Plain`, `Soft fill`, `Blue accent`, `Green accent`, `Orange accent`, `Shadow`, `Dark`): fill, line, text colour and shadow together, one undo step |
| `set_connector_ends` | the line ends connectors made from now on get, for the session: `beginArrow` / `endArrow` 0-45, `beginSize` / `endSize` 0-6; not an edit; answers the ends in use |
| `set_avoid_shapes` | route connectors round the other shapes of the page when a move or resize routes them again: `avoid` true or false for the session (off by default; not an edit); without it, answers `{avoidShapes}` |
| `set_connector_route_style` | the route style connectors made from now on get, for the session: `style` `right-angle` (elbows, the default) or `straight` (a straight line that stays straight when a shape moves); not an edit; without it, answers `{routeStyle}` |
| `reverse_connector` | begin and end of a connector trade places, glue included; the line ends stay at their end of the line |
| `page_picture` | a picture of a page, or of a selection, as an MCP image (base64 PNG) with its size in pixels, so an assistant can look at the result of an edit; `scale` 0.1-4 pixels per 96th of an inch (default 1); `selection` lists shape or connector ids to draw just their box (with a 4 px margin) instead of the whole page; more than 3000 pixels on a side or 3 MB is refused with the reason |
| `shape_parts` | the painted parts of one stencil or master shape (a server symbol: body, front, lights), each with the id of the page-level shape that holds its paint, its fill and line colour, and whether it can be recoloured. Pass that id to `style_shapes` to recolour the part alone; the other parts and the other instances stay as they are. Parts without such a shape, and tint parts, are listed but not editable. The desktop app shows the same list in the inspector (Parts) |
| `set_connector_route` / `move_connector_segment` | keep (`keep`) or give back (`auto`) the routes of connectors (no `ids` = the page); move one segment of a route sideways by `offset` inches (docs/66) |
| `document_properties` | read the document properties and change the ones given (title, subject, creator, keywords, description, category, manager, company); one undo step |
| `insert_container`, `fit_container`, `container_settings`, `disband_container` | a container round shapes (returns its id); fit it round its members; read and change its margin (inches, 0-5), grow-as-needed and membership lock (one undo step for the changes of one call; answers the settings and the members); take it away and keep the members |
| `list_comments`, `add_comment`, `edit_comment`, `delete_comment` | the drawing's comments; add one to a page or a shape (author defaults to "AI assistant", the date is now in UTC; returns its id); `edit_comment` changes what is given of a comment — its text, its author and initials, `resolved` true/false (a resolved comment lists `resolved: true`) or `category` (a defined category name; `null` or empty clears it) — in one undo step; delete it; a tagged comment lists `category` |
| `comment_categories` | list the drawing's comment categories, or change them in one undo step: `add` a name, `rename` `{from, to}` (retags its comments), or `delete` a name (clears its tags); one action at a time; returns the categories in order ([88](88-comment-categories.md)) |
| `list_guides`, `add_guide`, `move_guide`, `delete_guide` | the ruler guides of a page; add a vertical guide at x or a horizontal one at y (inches; returns its id); move one; delete one |
| `change_shape` | replace a shape by an instance of a master of an open stencil (`stencil`) or of the drawing (`master` ID); glued connectors are routed again; returns the new id |
| `tidy_spacing` | straighten and evenly space two or more shapes in the rows and columns they roughly form (our own rule, not compared with another product); returns how many moved |
| `move_text_block` | move a shape's text block by (dx, dy) inches inside the shape; it keeps its size |
| `set_shape_name` | name a shape (Shape.Name); unique on the page (`.<shape id>` is added to a taken name); empty = automatic name; list_shapes shows `name` |
| `set_alt_text` | alt text of a shape (Shape > Alt Text); an empty text removes it; list_shapes shows `altText` |
| `set_hyperlinks`, `set_shape_data` | replace a shape's links (address, subAddress, description); write a Shape Data row |
| `add_page`, `rename_page`, `duplicate_page`, `delete_page`, `set_page_size` | pages (the last page stays) |
| `add_layer`, `list_layers`, `set_layer`, `assign_layer`, `delete_layer` | layers by name: rename, show / hide, print, lock, colour; put shapes on a layer or take them off |
| `simulate_page` | simulate the BPMN process the page shows from its `SIM_*` Shape Data rows, changing nothing: `level` `validation` (Level 1, default), `time` (Level 2), `resources` (Level 3 resource queues) or `calendars` (Level 4 resource calendars), `seed` (default 1), `maxSteps`, `maxTokens`, `maxTime` (simulated minutes), optional `scenario` (id or name, applying its overrides, level, seed and replications and returning the replication envelope) and `replications` (1 to 10000, seeds `seed + i`, runs and aggregate envelope); handles inclusive gateways (activation probabilities, activation-group joins), optional intermediate-event delays, exclusive event-based gateways, timer boundary events, top-level timer event sub-processes, `SIM_LoopCount` standard loops, message/signal/link event matching across pools with all page processes simulated together, and Level 3 resources from Performers (with configured count/fixed/hourly cost) via `SIM_Resource` (`;` required groups, `|` alternatives, `Name xN` quantity) or `BPMN_Performers` and `SIM_ActivityCost`; Level 4 applies each performer's optional `calendar` text (weekly/daily/monthly/yearly clauses and `Holidays`) anchored to the optional `SIM_StartDate` Shape Data row on a start event; Level 2/3/4 statistics include population `stdDev`, time results include `totalWait`, and resource rows include `availableTime`, `calendar`, `bottleneckRank` and served `activities` ([92](92-simulation-inclusive-gateway.md), [93](93-simulation-event-gateway-boundary.md), [94](94-simulation-event-subprocess-loop.md), [95](95-simulation-message-signal-link.md), [96](96-simulation-resources.md), [97](97-simulation-resource-costs.md), [98](98-simulation-resource-requirements.md), [99](99-simulation-statistics-bottlenecks.md), [100](100-simulation-calendars.md)), and returns `{level, seed, results, issues}` with the counts, time statistics or resource rows and findings that name the shape or connector; an error finding is a tool error naming its rule and shape ([79](79-simulation.md)) |
| `get_bpmn_properties` | the BPMN element properties of one selected shape or connection: element kind, current condition/default/timer/reference/call target and outgoing flows, transform choices, references and reusable targets in the page model; a non-BPMN shape returns `bpmn: false`; changes nothing ([82](82-bpmn-properties.md)) |
| `set_bpmn_properties` | change BPMN Shape Data and/or transform one BPMN element or sequence flow in one undo step: `properties` accepts `condition`, `default`, `defaultFlow`, `timer`, `timerKind`, `reference`, `callTarget`, `toTask`, `toSubProcess`, `toCallActivity`, `taskKind`, `subProcessKind`, `loop`, `eventPosition`, `eventSign`, `eventInterrupting`, `gatewayKind`; validated before writing; refused calls change nothing |
| `transform_bpmn_element` | apply one BPMN-aware transform to an element in one undo step: `action` (one of the transform names) and `value` (the choice); refused transforms change nothing; returns the properties with `changed` |
| `get_bpmn_performers` | the BPMN performers of a page: definitions (id, name, kind role or entity, description), the same definitions as `defaultResources` for simulation Level 3, processes with assigned performer ids and elements with `activity` and assigned performer ids ([84](84-bpmn-performers.md)) |
| `define_bpmn_performer` | add or update (with `id`) a performer definition: name (unique without case), kind role or entity, description, optional Level 3 resource settings `resourceCount` (whole number at least 1), `resourceFixedCost` and `resourceHourlyCost` (numbers 0 or more; empty/null clears) and Level 4 `calendar` (a named calendar definition's id/name or availability text such as `Mo-Fr 08:00-17:00`, with `Daily`, `Monthly`, `Yearly` and `Holidays` clauses; empty/null falls back to the default calendar); returns the stored definition; one undo step |
| `delete_bpmn_performer` | remove a performer definition by id or name, its process assignments and its activity rows on every page; one undo step |
| `move_bpmn_performer` | move a performer definition earlier or later in order (`delta`); one undo step |
| `set_bpmn_process_performers` | set a process's performer ids (`performers` list; empty clears); `process` optional for the first process; one undo step |
| `set_bpmn_element_performers` | set the performer ids of an activity shape (`shape`, `performers`; empty clears); a non-activity is refused; one undo step |
| `get_bpmn_calendars` | the model's named simulation calendar definitions (id, name, description, availability) and the default calendar id; changes nothing |
| `define_bpmn_calendar` | add or update (with `id`) a calendar definition: name (unique without case), availability text (weekly/daily/monthly/yearly clauses and holidays), optional description; one undo step; returns the stored definition |
| `delete_bpmn_calendar` | remove a calendar definition by id or name, clearing it as default and clearing performer calendar references that name it; one undo step |
| `set_bpmn_default_calendar` | set the default simulation calendar by id or name, or clear it with an empty string (performers with a blank calendar then use 24/7); one undo step |
| `get_bpmn_scenarios` | the model's named simulation scenarios (id, name, description, level, seed, replications, overrides); changes nothing |
| `define_bpmn_scenario` | add or update (with `id`) a scenario: name (unique without case), optional description, level, seed, replications (1 to 10000) and overrides (BPMN element id -> `SIM_*` row -> text); one undo step; returns the stored definition |
| `duplicate_bpmn_scenario` | copy a scenario by id or name under a new name (default `<name> copy`, numbered when taken), keeping description, level, seed, replications and overrides; one undo step |
| `delete_bpmn_scenario` | remove a named scenario by id or name; one undo step |
| `get_bpmn_docs` | the BPMN documentation and extended attributes of a page: processes, elements as drawn with their documentation and applicable attribute values, and the attribute definitions in order ([80](80-bpmn-documentation.md)) |
| `set_bpmn_documentation` | set or clear the documentation of one BPMN element (`shape`) or process (`process`: an id, or true for the first process), `format` plain or html (safe subset; unsafe links refused), empty clears; one undo step |
| `define_bpmn_attribute` | add or update (with `id`) a typed extended attribute definition: name, type, description, options, min, max, columns, appliesTo; a change that would invalidate a stored value is refused; one undo step; returns the stored definition |
| `delete_bpmn_attribute` | remove an attribute definition by id or name and its value rows from every page, one undo step |
| `move_bpmn_attribute` | move an attribute definition earlier or later in the definition order, one undo step |
| `set_bpmn_attribute_value` | set or clear a typed attribute value on a BPMN element (`shape`, `attribute`, `value`); validated against the definition; one undo step |
| `export_bpmn_attributes` | the attribute definitions as XML; with `path` below the root the file is written, without it the XML is returned |
| `import_bpmn_attributes` | import attribute definitions from XML below the root; `append` true (default) adds, false replaces; one undo step; returns `{added, replaced, attributes}` |
| `import_bpsim` | import a standalone BPSim 1.0/2.0 XML file (`.bpsim` or `.xml`) below the root into the open drawing's page: mapped rows become `SIM_*` Shape Data rows on matching shapes/connectors (one Scenario) or named scenarios with complete overrides (several Scenarios), avoiding existing ids/names; one undo step; returns `{page, pageName, version, rows, elements, scenarios, notes}` ([108](108-simulation-bpsim.md) to [112](112-simulation-bpsim-import-app-mcp.md)) |
| `import_bpmn` | draw `.bpmn`, `.bpm` (read-only) or plain `.xpdl` (XPDL 2.2, read-only) below the root on a NEW page as one undo step; returns `{page, pages, shapes, connectors, losses}` ([72](72-bpmn.md), [74](74-bizagi-bpm.md), [87](87-xpdl.md)) |
| `check_diagram` | problems on a page: loose connector ends, duplicate connectors, shapes nothing connects to, overlaps, shapes outside the page, and with `altText: true` shapes with neither text nor alt text; changes nothing ; `allPages: true` checks every page (each problem then has a page index); `csv: path` also writes the list as a CSV file (Page, Problem, Shape, Message, Fix) |
| `inventory` | the Report of the application: a row per shape (page, shape id, text, one column per Shape Data name; `columns` picks and orders them, `allPages`, optional `csv` file) |
| `find_shapes` | find shapes by a part of the text, alt text, name or Shape Data value (`query`), or by a Shape Data row (`dataName`, optional exact `dataValue`); one page or `allPages`; the rows of `list_shapes` plus the page index |
| `add_border`, `remove_border` | Design > Borders & Titles: a border (Frame, Double frame, Frame with title block, Title bar) as a background page beneath a page, and off again. The model shows the background as part of the page, so `list_shapes` then lists the border shapes too |
| `get_page` | one page in one answer: index, name, size, shape and connector counts, layers, the assigned background page |
| `background_pages`, `set_background_page`, `make_background_page`, `make_foreground_page` | background pages: list them and which each shown page has beneath it; assign one to a page or clear it; turn a page into a background page; turn a background page back into an ordinary page (returns its page index) — one undo step each |
| `compare_files` | compare two drawing files below the root (.vsdx, .drawio, .excalidraw, .dxf) without touching the open drawing: added / removed / changed, optional CSV file; ids of .drawio / .excalidraw / .dxf files shift when shapes are added or removed |
| `insert_picture` | a PNG / JPEG / GIF / BMP file below the root as a picture shape in the box (x0, y0)-(x1, y1) inches |
| `open_stencil`, `drop_master` | open a stencil (a .vssx / .vsdx below the root, or the built-in Basic shapes without a path) and drop one of its masters with its centre at (x, y) inches |
| `shape_operation` | union, combine, fragment, intersect, subtract, join, trim (the first shape is the one the others work on) |
| `list_themes`, `apply_theme` | the gallery (whatever the build has) and applying a theme to the drawing or one page |
| `undo`, `redo` | one change set |

Resources: `layoutcraft://page/<n>/svg` (the page picture) and `layoutcraft://model` (the drawing model as JSON).
Errors (bad input, a path outside the root, an unknown shape) come back as a tool result with `isError: true`, never as a crash.

## Test

`cargo test -p layoutcraft-mcp` (in `rust/`): the tool list is the checked-in `tests/oracle/tools-list.json` (edit it together with the tool it describes), every listed tool is implemented, drawing and listing work,
and a path outside the root is refused. The maintainers' harness (private repository) also starts the built program as a child process and talks to it over stdio (107 checks: handshake, tool list, a drawing with a
connector, styles, the exports, a save / open round trip for .vsdx and .drawio, themes, pages, undo / redo, resources, every refusal).

## Revision checks

`document_revision` returns a token of the drawing as it is now. Every tool also accepts an optional `expectedRevision` argument: when it is given and differs from the current token, the call is refused with an error naming both revisions and nothing is changed or added to the undo history. Edits, undo, redo, open and new drawings change the token; undoing an edit returns to the token before it. The token is the FNV-1a hash of the saved package bytes (`Engine::revision`), so two drawings with the same contents have the same token.

## Not yet

PDF export, a long-lived multi-document mode.

## Connecting a client from the application

* **Help > AI assistant (MCP)** in the desktop app (the native egui application, docs/17 and docs/34) opens a window with the configuration for a client: it fills in the path of the `layoutcraft-mcp` that sits next to the application (or you type the path), and you type the drawings folder, then copy the JSON block (Claude Desktop: Settings > Developer > Edit Config, then restart it) or the `claude mcp add` command (Claude Code). The server is started by the client, never by the application.
* The browser build is the same app, so it has the same window; there you type the path of the program. A web page cannot start the server.

## Callouts (2026-12-16)

`list_callouts`, `add_callout` (target, text, optional width and height in inches), `attach_callout` (callout, target) and `detach_callout` (callout) work on the callout relationship of `docs/45-containers.md`. Adding a callout (its rounded shape, text and attachment; engine `callout_add`), attaching and detaching are one undo step each.

`create_list` (ids, direction right, left, down or up): put shapes into a new list; the first stays, the rest follow with a 1.5 mm gap, the list is the box round them; one undo step.

`add_list_item` (list, item, optional index): add a page-level plain shape to an existing list at that place (0 = first; default the end): the items take their places again from the list's corner in its direction with the 1.5 mm gap, the others move on one place and the list grows; one undo step. Refuses a shape already in a list or container, inside a group, an index past the end, or a shape that is not a list.

`create_table` (left, top, rows, columns, optional cellWidth, cellHeight, header, cells): draw a table as a group of rectangles; one undo step.

`layout_page` (ids optional, direction down or right, spacing tight, normal or loose, `layout` layers or tree, `root` shape id for a tree, preview): automatic layout in layers along the connectors, or as a tree (org chart: each parent centred over its children, a chosen root turns the tree); containers and lists and what they hold are laid out as one unit; preview returns the moves, otherwise one undo step.

`link_data` (csv or path, keyColumn, matchField, overwrite, ids, sheet for an Excel workbook path): put the columns of a table into the Shape Data of the shapes whose text is the key; the shape records what the table wrote (`User.LCDataLink`) so a refresh updates an older table value (counted in `refreshed`) and keeps a value changed by hand (`keptHandTyped`) unless `overwrite`; one undo step.

`import_dot` (text or path, name): draw a Graphviz DOT graph on a new page, one undo step; what is not drawn is in `losses`.

`import_graphml` (text or path, name): draw a GraphML graph on a new page, one undo step; the text of the `label` or `name` data key labels a node or edge, a `shape` key picks the shape; what is not drawn (layout, colours, other data, ports, undirected arrows, nested graph frames, other vocabularies) is in `losses`.

`set_line_jumps` (code, style, factorX, factorY, all optional): read or set the line jump settings of a page; connectors get their hops again, one undo step.

`shape_tip` (shape, optional text, page): read or set the hover tip (screen tip) of a shape, kept in Visio's Comment cell; an empty text removes it; setting is one undo step; returns `{shape, tip}`.

`check_spelling` (optional page, optional extraWords, optional allPages): check the texts of a page, or of every page with `allPages: true`, with the engine's built-in English word list and return `[{owner, word, start, end, suggestions}]` (shape or text owner, word, byte range in the owner's text, up to 5 suggestions; every page then, each issue also has `page`); `extraWords` are accepted as spelled correctly; changes nothing.

## One program (2026-12-17, issue 332)

The desktop program is also the MCP server: `layoutcraft-app --mcp [--root <folder>]` runs `layoutcraft_mcp::serve_stdio` before any window or graphics
set-up and ends when stdin closes. The Windows release program is built as a window program (`windows_subsystem = "windows"`, not in debug builds or
tests), so starting it from the desktop no longer opens a console window; a client that starts it with `--mcp` still gets its pipes, because the standard
handles are inherited. Help > AI assistant writes the configuration for the running program with `--mcp`. `layoutcraft-mcp` stays a crate and a small
program of its own (it has no window toolkit, so a server or a CI job can build it alone). Test: `layoutcraft-app/tests/mcp_mode.rs`. The packages (Windows portable zip and MSI, Linux tar.gz, deb, rpm and AppImage, macOS app and disk image) hold the one program, and the release smoke check
(`tools/packaging/smoke-mcp.sh`) starts it with `--mcp`. The Windows packaging was checked on a real build; the Linux, macOS and MSI scripts and the release workflow were edited but not run
here (no such machine), so expect the first release run to show a slip.
