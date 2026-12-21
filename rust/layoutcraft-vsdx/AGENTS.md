# Rules for `layoutcraft-vsdx`

The nearest `AGENTS.md` applies to this directory; the project rules in `../../AGENTS.md` still apply.

- This crate reads and writes `.vsdx`/`.vssx`/`.vstx` packages and converts old formats. When saving by patch, unknown package
  parts are kept. A new behaviour must rest on the evidence rule 14 allows and be recorded in `docs/`; where Visio is the
  reference it is measured, not guessed (rule 26).
- Connector routing: `src/router.rs` routes automatic connectors, `src/groupedit.rs` (`keep_stored_route`) keeps a stored route
  when `ConFixedCode` is 2 or 3, and `src/routeedit.rs` moves pinned segments. `avoid_shapes` stays off by default until the
  private `route_sweep` conformance gate is run with it on (`docs/66-connector-reroute.md`).
- No Microsoft code, stencil geometry, icons or wording (rules 14-16, 19). Public fixtures are our own writer's output.
- Tests: `cargo test -p layoutcraft-vsdx`. Integration tests are in `tests/` and `tests/it/`. `tests/it/hostile.rs` and
  `tests/hostile_zip.rs` are the damaged-package sweeps; add a new crash input there. Tests that need `test/corpus` compile only
  with `cfg(private_fixtures)` (rule 24).
