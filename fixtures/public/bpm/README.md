# Bizagi `.bpm` fixtures (self-authored)

Small `.bpm` files for the tests of the read-only reader in `layoutcraft-bpmn/src/bizagi.rs` (`docs/74-bizagi-bpm.md`).

**Provenance:** `minimal.bpm` was written by hand for this project on 2026-12-18 from the container and XPDL 2.2 element names described
in the format note, as two nested ZIP archives with fixed entry timestamps and an invented package id/name. It contains no Bizagi
template, sample, user profile or other third-party content; no file of another tool was copied or converted. Licence: MIT OR
Apache-2.0, like the rest of the repository.

- `minimal.bpm`: outer ZIP (`ModelInfo.xml`, `Documentation/…xml`, one `.diag` ZIP), inner ZIP with `Diagram.xml` (a hidden default pool
  and a visible pool, a start event, a user task, an end event, two sequence flows) and `ExtendedAttributeValues.xml` (a LongText custom
  attribute `Owner = Team & Co`). The task description carries an HTML fragment with an entity to test plain-text decoding.

The third-party Bizagi example used during development and the nine-file private corpus stay in the private validation tree
(`test/bizagi-bpm/`, never committed or published); see `docs/38-private-fixtures.md` and `docs/74-bizagi-bpm.md`.
