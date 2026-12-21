# Rules for `layoutcraft-engine`

The nearest `AGENTS.md` applies to this directory; the project rules in `../../AGENTS.md` still apply.

- This crate is the one API the desktop app, the browser build and the MCP server call. A behaviour shared by two hosts goes
  here, not in a host (rule 8).
- It compiles to `wasm32-unknown-unknown`: no `std::time::Instant` or other APIs that panic on that target, and no debug or timing
  code (rule 9). Timing lives in `examples/large_drawing_bench.rs`.
- Importers (`drawio_import.rs`, `mermaid.rs`, `dot.rs`, `graphml.rs`, `dxf_import.rs`, `table_import.rs`, `workbook.rs`) return
  typed errors, never panic on a file, and say what they left out. Damaged-input seeds live in the sweep tests under
  `tests/it/sweep.rs`; a new crash input goes there (rule 23).
- `src/layout.rs` (layered and tree layout) is deterministic for the same drawing and uses CRLF line endings; keep it that way
  when editing. `avoid_shapes` stays off by default until the Visio conformance sweep is run with it on
  (`docs/66-connector-reroute.md`); do not flip the default here alone.
- Tests: `cargo test -p layoutcraft-engine`. Integration tests are in `tests/`, grouped under `tests/it/`; `tests/oracle` is
  private and absent in a public clone.
