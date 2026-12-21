# Rules for `layoutcraft-app`

The nearest `AGENTS.md` applies to this directory; the project rules in `../../AGENTS.md` still apply.

- The app is a host: it calls `layoutcraft-engine` and draws. A behaviour the MCP server or the browser build also needs belongs
  in the engine, not here (rule 8).
- Desktop and browser are the same crate. A platform difference goes through `src/host.rs` or a `#[cfg(target_arch = "wasm32")]`
  branch that tells the user when something cannot work (rule 7, `docs/71-browser-host.md`). Do not add hand-written JavaScript
  to `web-host/` (rule 10).
- `src/main.rs` contains NUL bytes: edit it with a byte-safe tool (for example a Python script that opens the file in binary or
  with `newline=""`), never with an editor that rewrites the file.
- A new ribbon command changes the expected lists in `src/ribbon.rs` (`is_built` and the desktop-only and built command lists)
  and usually `src/ribbon-web.json`; say so in the pull request.
- App-only changes need a release build and a manual look at the app in addition to the tests (rule 27).
- Tests: `cargo test -p layoutcraft-app`. Most of them drive the app through its frame test driver; filter by test name while
  iterating, and run the whole crate before handing the change over.
