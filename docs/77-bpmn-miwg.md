# 77. BPMN MIWG reference files: pass, partial and fail

Status: results of `cargo xtask bpmn-miwg` run on 2026-12-24 over the local reference set. Scope: the 22 files of the BPMN Model Interchange
Working Group test suite (tests A.1.0 to A.4.1, B.1.0, B.2.0 and C.1.0 to C.10.0), each read, drawn as a page, rendered as a PNG, checked
and written back. Passing here is **not** a claim of BPMN 2.0 conformance (docs/72-bpmn.md). Limits: the reference files are third-party
data (CC BY 3.0) and are not committed (AGENTS.md rule 17), so the table holds only test ids, counts and verdicts; the runner is not part
of CI, since CI has no copy of the reference files.

## What the runner does

`cargo xtask bpmn-miwg [--dir <path>] [--write <file>]` (from `rust/`, code in `rust/xtask/src/bpmn_miwg.rs`) reads every `.bpmn` file of
the folder (default `.cache/miwg-bpmn`) and for each one:

1. reads it with `layoutcraft_bpmn::read` and draws it on a new engine page with `Engine::import_bpmn` (BPMN stencil masters, Shape Data
   rows, connections routed again);
2. renders the page as a PNG at 1x with `Engine::png` and checks the PNG signature;
3. runs the process checks with `Engine::check_bpmn`;
4. writes the page back with `Engine::export_bpmn` and reads the written text again;
5. compares the flow node ids of the source file with those of the written file, flow nodes inside expanded sub-processes included. A
   multi-page file is imported as one page per diagram; exporting one page keeps every other page's elements in the written model as
   undrawn content (only the exported page's diagram is written), see [85](85-bpmn-multipage.md).

## Verdicts and tolerance

- **pass** — the file is drawn, the PNG is rendered, the written file reads back with every flow node present, no new flow node, no
  dangling reference, no import note of something not drawn beyond the connections being routed again, and content kept as written is
  only listed in its own column. Process-check findings are listed in their own column and do not decide the verdict: the reference
  files are not all meant to satisfy a process-modelling rule set, and the checks are our own rules (`layoutcraft-bpmn/src/check.rs`).
- **partial** — the round trip works and writes a readable file with no dangling reference, but some flow nodes are not in the written
  file, or the import reported something it could not draw beyond the re-routed connections (diagram shapes or edges with no notation,
  or a linked import file that could not be read). The note that a multi-page file was split onto its own pages is informational and is
  not counted as a loss note.
- **fail** — the source or the written file cannot be read, the import or export failed, no PNG was drawn, the written file has a dangling
  reference, or flow nodes appear that the source file does not have.

The tolerance is the same as the test `bpmn_miwg.rs`: a flow node is compared by its BPMN id; a connection's route is not compared, because
every connection is routed again and the import says so; extension and unknown content is kept as written and counted, not compared here;
the PNG is checked to be a PNG, not compared pixel by pixel. The table lists counts only: no reference file, shape id or element id is
copied into this repository. The stricter integration test `the_reference_files_are_drawn_and_written_back_without_losing_an_element`
(run when `.cache/miwg-bpmn` exists) treats a lost flow node as a failure; since 2026-12-24 it passes over the local reference set (no
flow node is lost; the partial files have loss notes only).

## Results (2026-12-24)

| Test | Verdict | Shapes | Connections | Flow nodes (file -> written) | Lost | Loss notes | Kept as written | Check findings | PNG bytes |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| A.1.0 | pass | 7 | 4 | 5 -> 5 | 0 | 0 | 0 | 0 | 6066 |
| A.2.0 | pass | 12 | 9 | 8 -> 8 | 0 | 0 | 0 | 3 | 12027 |
| A.2.1 | pass | 12 | 11 | 8 -> 8 | 0 | 0 | 3 | 2 | 15760 |
| A.3.0 | pass | 15 | 8 | 10 -> 10 | 0 | 0 | 0 | 0 | 21606 |
| A.4.0 | pass | 32 | 15 | 17 -> 17 | 0 | 0 | 0 | 2 | 31107 |
| A.4.1 | pass | 36 | 15 | 17 -> 17 | 0 | 0 | 2 | 0 | 29904 |
| B.1.0 | partial | 53 | 29 | 29 -> 29 | 0 | 1 | 0 | 4 | 69586 |
| B.2.0 | partial | 152 | 87 | 94 -> 94 | 0 | 1 | 0 | 10 | 224603 |
| C.1.0 | pass | 41 | 25 | 21 -> 21 | 0 | 0 | 5 | 0 | 55434 |
| C.1.1 | partial | 21 | 13 | 10 -> 10 | 0 | 1 | 5 | 0 | 29996 |
| C.10.0 | partial | 63 | 39 | 20 -> 20 | 0 | 1 | 7 | 4 | 13735 |
| C.2.0 | pass | 49 | 30 | 29 -> 29 | 0 | 0 | 0 | 9 | 70303 |
| C.3.0 | pass | 22 | 15 | 14 -> 14 | 0 | 0 | 4 | 6 | 36193 |
| C.4.0 | pass | 83 | 54 | 40 -> 40 | 0 | 0 | 3 | 4 | 95007 |
| C.5.0 | pass | 74 | 65 | 37 -> 37 | 0 | 0 | 3 | 12 | 137421 |
| C.6.0 | pass | 61 | 36 | 40 -> 40 | 0 | 0 | 3 | 8 | 98386 |
| C.7.0 | pass | 30 | 17 | 11 -> 11 | 0 | 0 | 3 | 2 | 45809 |
| C.8.0 | partial | 36 | 22 | 18 -> 18 | 0 | 1 | 9 | 0 | 76717 |
| C.8.1 | partial | 38 | 22 | 18 -> 18 | 0 | 1 | 9 | 0 | 73907 |
| C.9.0 | partial | 39 | 21 | 25 -> 25 | 0 | 1 | 3 | 4 | 68564 |
| C.9.1 | pass | 18 | 7 | 10 -> 10 | 0 | 0 | 3 | 0 | 22259 |
| C.9.2 | partial | 34 | 12 | 20 -> 20 | 0 | 1 | 3 | 6 | 42977 |

22 file(s): 14 pass, 8 partial, 0 fail.

What was not clean:

- B.1.0 (partial): 1 import note(s) of something not drawn (1 diagram shape(s))
- B.2.0 (partial): 1 import note(s) of something not drawn (1 diagram shape(s))
- C.1.1 (partial): 1 import note(s) of something not drawn (1 other)
- C.10.0 (partial): 1 import note(s) of something not drawn (1 other)
- C.8.0 (partial): 1 import note(s) of something not drawn (1 other)
- C.8.1 (partial): 1 import note(s) of something not drawn (1 other)
- C.9.0 (partial): 1 import note(s) of something not drawn (1 other)
- C.9.2 (partial): 1 import note(s) of something not drawn (1 other)

## How to run

Put the reference `.bpmn` files in `.cache/miwg-bpmn` (or pass `--dir <path>`) and run from `rust/`:

    cargo run --offline --profile test -p xtask -- bpmn-miwg
    cargo run --offline --profile test -p xtask -- bpmn-miwg --write .cache/miwg-table.md

Use `--profile test` or `--release`: the default dev profile renders the PNGs unoptimised and takes several times longer.

The reference files are the BPMN MIWG test suite, CC BY 3.0, https://github.com/bpmn-miwg/bpmn-miwg-test-suite. No reference file or element
id is copied into this repository.
