# Rules for `layoutcraft-mcp`

The nearest `AGENTS.md` applies to this directory; the project rules in `../../AGENTS.md` still apply.

- A tool calls the engine for behaviour and does not carry its own copy of an engine rule (rule 8). If a tool needs behaviour the
  engine lacks, add it to the engine first.
- File access MUST stay inside the roots the server was started with (rule 11). Refuse a path outside them with an error result;
  do not silently clamp it.
- The tool list is an oracle: `tests/oracle/tools-list.json` (single-line compact JSON), the tool count in `docs/32-mcp.md` and
  the list in `README.md` must change when a tool is added or removed. The tests check the list and the schemas.
- Errors are `isError` results that name the offending page, shape, path or column; a refused call changes nothing and adds no
  undo step (rule 7).
- Tests: `cargo test -p layoutcraft-mcp`.
