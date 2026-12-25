<div align="center">

<img src="rust/resources/layoutcraft.svg" alt="" width="96" height="96">

# LayoutCraft

**LayoutCraft is a free, open-source diagram editor for Windows, macOS and Linux.**<br>
It is built for Visio compatibility and open formats: it opens current and older Visio drawings and stencils,
saves Visio-compatible `.vsdx`, and works with draw.io, Excalidraw and SVG.

[**Download**](https://github.com/taron-sys/LayoutCraft/releases) ·
[Features](docs/48-features.md) ·
[Roadmap](ROADMAP.md) ·
[Documentation](docs/README.md) ·
[Report a problem](https://github.com/taron-sys/LayoutCraft/issues)

</div>

<img width="2357" height="1580" alt="image" src="https://github.com/user-attachments/assets/1ed2cc51-5e62-40ae-9193-cf01a4198b57" />

*Example of stencil fidelity in LayoutCraft*

> **Early preview.** LayoutCraft is young. Some drawings will not look or behave exactly as they did in the program that made
> them, so keep a copy of important files. See [known gaps](docs/07-known-gaps.md).

## Why LayoutCraft

- **Visio compatibility, as close as the formats allow.** Open current Visio drawings and templates, and older `.vsd` and
  `.vdx` files (converted, with a note on what changed); save a Visio-compatible `.vsdx`. Open the stencils you already
  have — `.vssx`, and older `.vss` and `.vsx` files — so the stencil library you have built up comes with you.
- **Not only Visio.** SVG, draw.io and Excalidraw open and save beside Visio, so a drawing can move between tools instead
  of being tied to one format. That is the point of the cross-format work.
- **The aim.** To be the Visio alternative that has been missing: Visio-compatible editing and stencil use, with open
  formats at its side, on Windows, macOS and Linux. LayoutCraft is not there yet; the progress below and the
  [known gaps](docs/07-known-gaps.md) say what is still missing.

## How far along is it?

**Good enough for everyday diagrams. Not yet a full replacement.**

| | | |
| --- | --- | ---: |
| **On the way to version 1.0** | `██████████████░░░░░░` | 70 % |
| Opening your Visio drawings so they look right | `█████████████████░░░` | 85 % |
| Saving without losing what you did not change | `█████████████████░░░` | 85 % |
| Everyday commands in the desktop app | `██████████████████░░` | 91 % |
| All the commands you know from Visio | `██████████████░░░░░░` | 69 % |
| Older Visio files (`.vsd`, `.vdx`) | `████████████░░░░░░░░` | 60 % |
| Export (PDF, SVG, DXF, draw.io, Excalidraw, web page) | `█████████████████░░░` | 85 % |

<sub>Progress estimates from 20 December 2026; this is version 0.3.2. The two command rows are counted from the
[comparison table](docs/43-ui-parity.md) (a command that is only partly there counts half); the other rows are the maintainers'
estimates. What is still missing is listed under [known gaps](docs/07-known-gaps.md).</sub>

## What you can do with LayoutCraft

- **Open your Visio work:** current and older Visio drawings, templates and stencils, with their look as close as the
  formats allow.
- **Edit them:** draw shapes, connect them with lines that stay attached (while pulling a connector, the connection point it
  will land on is marked), add text, arrange pages and layers. Shapes and connectors can also be placed and connected with the keyboard.
- **Find your way and make it comfortable:** the File page keeps Options, Print, Document Properties and Export in one scrollable
  place; the ribbon is shorter by default with Small, Normal and Large sizes and a Simplified mode; command search lists recent
  commands; key tips reach ribbon commands and the File page from the keyboard and are read by screen readers; a shortcut editor
  in Options rebinds the tool, view, arrange and text keys; spell check underlines mistakes while you edit; empty pages and
  Help > What's New guide the first steps.
- **Bring your stencils:** place shapes from the built-in set, from `.vssx` stencils, from older `.vss` and `.vsx` stencil
  files, and from My Shapes — the wider your stencil library, the more of it you can use.
- **Work beyond Visio:** open and save draw.io and Excalidraw files (draw.io labels, containers and annotation stencils come in as
  themselves), and bring SVG in as a picture or as editable shapes.
- **BPMN and Bizagi:** open and export `.bpmn` process diagrams, map Visio BPMN-stencil drawings to BPMN shapes when they open, open Bizagi `.bpm` and plain XPDL 2.2 `.xpdl` files read-only, check process diagrams
  for common mistakes with Process > Check Process, and run a Level 1 validation or Level 2 time analysis of a BPMN process with
  Process > Simulate (results are estimates, not a guarantee; inclusive and event-based gateways, intermediate-event delays, timer boundary events, top-level timer event sub-processes, `SIM_LoopCount` standard loops, message/signal/link event matching across pools and Level 3 resource queueing, configurable capacity/costs, activity fixed costs, multiple resource requirements (AND/OR groups and quantities), statistics with standard deviation, total waiting, bottleneck ranking, per-resource result tabs, Level 4 resource calendars (weekly/daily/monthly/yearly availability, named calendar definitions with a default fallback, a `SIM_StartDate` start date/time, whole-day holidays, 24/7 default and the Process > Calendars editor) named scenarios with Shape Data overrides and replications, scenario tabs/override editor in Process > Simulate, a What-If Comparison window that marks changed cells, a read-only Simulate view that frames shapes with missing data on the diagram, Excel export of results, a pre-run Check Process gate and engine BPSim 1.0/2.0 XML read/write with `.bpm` BPSimData and scenario import, plus Export pane and MCP BPSim 1.0/2.0 `.bpsim` export and standalone BPSim import in Process > Simulate and MCP `import_bpsim`, BPSim performer capacity/cost settings and BPSim Scenario calendars and live runs with progress and Stop, are supported; [docs/79](docs/79-simulation.md), [docs/92](docs/92-simulation-inclusive-gateway.md), [docs/93](docs/93-simulation-event-gateway-boundary.md), [docs/94](docs/94-simulation-event-subprocess-loop.md), [docs/95](docs/95-simulation-message-signal-link.md), [docs/96](docs/96-simulation-resources.md), [docs/97](docs/97-simulation-resource-costs.md), [docs/98](docs/98-simulation-resource-requirements.md), [docs/99](docs/99-simulation-statistics-bottlenecks.md), [docs/100](docs/100-simulation-calendars.md), [docs/101](docs/101-simulation-calendar-recurrence.md), [docs/102](docs/102-simulation-calendar-definitions.md), [docs/103](docs/103-calendar-editor-window.md), [docs/104](docs/104-simulation-scenarios-replications.md), [docs/105](docs/105-what-if-comparison-window.md), [docs/106](docs/106-simulation-read-only-view.md), [docs/107](docs/107-simulation-export-precheck.md), [docs/108](docs/108-simulation-bpsim.md), [docs/109](docs/109-simulation-bpsim-scenarios.md), [docs/110](docs/110-simulation-bpsim-export-app-mcp.md), [docs/111](docs/111-simulation-bpsim-standalone-import.md), [docs/112](docs/112-simulation-bpsim-import-app-mcp.md), [docs/113](docs/113-simulation-bpsim-resource-settings.md), [docs/114](docs/114-simulation-bpsim-calendars.md), [docs/115](docs/115-simulation-live-progress.md)).
- **Check your work:** find loose connectors and overlapping shapes, compare two files, list the data on your shapes.
- **Share the result:** save as `.vsdx`, or export to PDF, PNG, SVG, DXF, draw.io, Excalidraw, a presentation (`.pptx`, one slide per page), a web page, or one read-only HTML file with page tabs and comments.
- **Bring data in:** a diagram from a CSV table, Mermaid flowcharts and Graphviz DOT and GraphML graphs (File > Open or an AI assistant), AutoCAD drawings, and your table's columns as shape data. Start from a built-in template of our own (flowchart, org chart, timeline, network, floor plan, cross-functional flowchart or basic electrical).
- **Work on several drawings at once:** open tabs, each with its own undo history, in the desktop app.
- **Work safely:** AutoRecover after a crash, version history of each save, an undo history list, and a review of what an assistant changed.
- **Large drawings:** edits stay quick on pages with thousands of shapes, and an assistant can build a drawing in a batch.
- **In the browser:** the same editor now runs in the browser as the desktop app compiled to WebAssembly (early: printing,
  checking a file, pictures and SVG files are not available there yet).
- **For screen readers:** the page, its shapes and connectors are exposed with their text, bounds and selected state (automated
  check; reading by a real screen reader is not yet verified).
- **Ask an AI assistant:** let an assistant that supports [MCP](https://modelcontextprotocol.io) create and change drawings for you.

Your files are opened and saved on your own computer. The editor does not upload your drawings.

## Download LayoutCraft

Get the latest build from the [**Releases page**](https://github.com/taron-sys/LayoutCraft/releases) (open **Assets** under
the newest version).

| Your system | Pick the file ending in |
| --- | --- |
| Windows (most PCs) | `windows-x64.msi` to install, or `windows-x64-portable.zip` to run without installing |
| Windows on ARM | `windows-arm64.msi` or `windows-arm64-portable.zip` |
| macOS (Apple silicon and Intel) | `macos-universal.dmg` |
| Debian, Ubuntu | `linux-x86_64.deb` |
| Fedora, openSUSE, RHEL | `linux-x86_64.rpm` |
| Other Linux | `x86_64.AppImage` or `linux-x86_64.tar.gz` |

For Linux on ARM, pick the matching `aarch64` file.

### The first start

The downloads are not code-signed yet, so your system will warn you:

- **Windows:** on "Windows protected your PC", choose **More info**, then **Run anyway**.
- **macOS:** Control-click (right-click) the app, choose **Open**, then confirm.
- **Linux:** an AppImage must be made executable first (`chmod +x` and the file name). Install `.deb` and `.rpm` files with your
  package manager. The AppImage can update itself with [AppImageUpdate](https://github.com/AppImageCommunity/AppImageUpdate) (from the release
  after 0.1.5).

## Supported files: Visio, draw.io, Excalidraw and SVG

| Format | Open | Save or export |
| --- | :---: | :---: |
| Visio drawings and templates (`.vsdx`, `.vstx`, `.vsdm`, `.vstm`) | Yes | `.vsdx` |
| Older Visio files, Visio 5 and later (`.vsd`, `.vss`, `.vst`, `.vdx` and their template forms) | Yes, converted | as `.vsdx` |
| Stencils: `.vssx`, and older `.vss` / `.vsx` (converted) | In the Shapes pane | `.vssx` |
| draw.io (`.drawio`), Excalidraw (`.excalidraw`) | Yes | Yes |
| SVG (`.svg`) | As a picture or as editable shapes | Yes |
| BPMN 2.0 process diagrams (`.bpmn`, `.bpm`, `.xpdl`) | Yes (`.bpm` read-only; `.xpdl` import and export) | `.bpmn`, `.xpdl` |
| Mermaid (`.mmd`, `.mermaid`), Graphviz DOT (`.dot`, `.gv`) and GraphML (`.graphml`) | Yes (as a new drawing) | |
| PDF, DXF, web page (`.html`), presentation (`.pptx`, one slide per page, pictures) | | Yes |

Converting an older file leaves some things behind, and the app tells you what to check. Visio 4 and earlier files cannot be
opened; Visio 5 files are read with limits (for example no formulas or shape data). [Details](docs/47-legacy-formats.md). BPMN support is in progress: not every element of a file is drawn or written back,
and `.bpm` files are read-only; plain XPDL 2.2 `.xpdl` files are imported and exported; drawings made with the Visio BPMN stencil map to BPMN shapes when opened ([docs/91](docs/91-visio-bpmn-mapping.md)). [Details](docs/72-bpmn.md).

## Frequently asked questions

### Is LayoutCraft free?
Yes. LayoutCraft is open source under the MIT OR Apache-2.0 licence; see [Licence](#licence).

### Can LayoutCraft open `.vsdx` files without Visio?
Yes. LayoutCraft opens current Visio drawings and templates (`.vsdx`, `.vstx`, `.vsdm`, `.vstm`) and converts older
`.vsd` and `.vdx` files. How closely a drawing looks depends on the features it uses; [known gaps](docs/07-known-gaps.md)
lists what is still missing.

### Can it open older `.vsd` and `.vdx` files?
Yes. They are converted to the current document model, with a note on what changed. Visio 5 and later files are converted;
Visio 4 and earlier cannot be opened. [Details](docs/47-legacy-formats.md).

### Can LayoutCraft open Visio stencils?
Yes. `.vssx` stencils open in the Shapes pane, and older `.vss` and `.vsx` stencils are converted. See the
[supported files](#supported-files-visio-drawio-excalidraw-and-svg) table.

### Does LayoutCraft run on Windows, macOS and Linux?
Yes. The desktop app runs on all three, and the app also builds for the browser (the same program compiled to WebAssembly; it is early:
see [the browser host note](docs/71-browser-host.md) for what works); [building](docs/49-building.md)
explains how. There is no hosted browser version yet.

### Can it save a Visio-compatible `.vsdx`?
Yes. Saving writes a Visio-compatible `.vsdx`. LayoutCraft aims to keep what you did not change; [how saving
works](docs/05-vsdx-save.md) and [known gaps](docs/07-known-gaps.md) describe the limits.

### Is LayoutCraft affiliated with Microsoft?
No. LayoutCraft is an independent open-source project. "Visio" and ".vsdx" are used only to say which file format it is
compatible with. Microsoft and Visio are trademarks of Microsoft Corporation.

## Use it with an AI assistant (MCP)

LayoutCraft includes a local server (the same program, started with `--mcp`, 144 tools) that lets an AI assistant (for example Claude) work with your drawings. In the app,
open **Help > AI assistant (MCP)** to get the settings to paste into your assistant. The assistant can only read and write files
in the folder you choose, so choose it with care. What the assistant reads
from your drawings is handled by that assistant's provider. [Setup guide](docs/32-mcp.md).

## Help and feedback

- Keyboard shortcuts: **Help > Keyboard shortcuts** in the app.
- Found a bug, or a file that looks wrong? [Open an issue](https://github.com/taron-sys/LayoutCraft/issues). Do not attach files
  that are private or that you may not share.
- Security problems: report them privately, as described in [SECURITY.md](SECURITY.md).

## For developers

LayoutCraft is written in Rust.

| | |
| --- | --- |
| [Building and testing](docs/49-building.md) | Build the app, the AI assistant server and the browser version |
| [Contributing](CONTRIBUTING.md) | Read this and [AGENTS.md](AGENTS.md) before you send a change |
| [Documentation](docs/README.md) | Architecture, file formats and design notes |
| [Provenance](PROVENANCE.md) | What the project claims about its sources |

## Licence

MIT OR Apache-2.0, at your option: [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE) (see also [LICENSE](LICENSE)).
Third-party components and their licences are listed in [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).

<sub>Microsoft and Visio are trademarks of Microsoft Corporation. LayoutCraft is not affiliated with or endorsed by Microsoft.
"Visio" and ".vsdx" are used only to say which file format LayoutCraft is compatible with.</sub>
