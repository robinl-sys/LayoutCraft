# XPDL 2.2 fixtures (self-authored)

Small plain `.xpdl` files for the tests of the read-only XPDL 2.2 reader in `layoutcraft-bpmn/src/xpdl.rs` (`docs/87-xpdl.md`).

**Provenance:** `minimal.xpdl` was written by hand for this project on 2026-12-24 from the XPDL 2.2 element and attribute names
described in the format note and the paired public `.bpm` fixture, as one plain XML file with invented ids and names. It contains no
Bizagi template, sample, schema, text or other third-party content; no file of another tool was copied or converted. Licence: MIT OR
Apache-2.0, like the rest of the repository.

- `minimal.xpdl`: a hidden default pool and a visible pool with one lane; a start event, a user task and an end event; two transitions
  (one unconditional, one with a condition expression); task description HTML with an entity; inline extended attributes `Owner` (HTML)
  and `Anhang` (an absolute attachment path); and XPDL-only parts that are reported as not imported (`Performers`, `Deadline`,
  `SimulationInformation`, `Applications`, `TypeDeclarations`, `ExternalPackages`, `Participants`, `RuntimeProperties`).
