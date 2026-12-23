# 77. BPMN MIWG reference files: pass, partial and fail

Status: results of `cargo xtask bpmn-miwg` run on 2026-12-21 over the local reference set. Scope: the 22 files of the BPMN Model Interchange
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
5. compares the flow node ids of the source file with those of the written file, flow nodes inside expanded sub-processes included.

## Verdicts and tolerance

- **pass** — the file is drawn, the PNG is rendered, the written file reads back with every flow node present, no new flow node, no
  dangling reference, no import note of something not drawn beyond the connections being routed again, and content kept as written is
  only listed in its own column. Process-check findings are listed in their own column and do not decide the verdict: the reference
  files are not all meant to satisfy a process-modelling rule set, and the checks are our own rules (`layoutcraft-bpmn/src/check.rs`).
- **partial** — the round trip works and writes a readable file with no dangling reference, but some flow nodes are not in the written
  file, or the import reported something it could not draw beyond the re-routed connections (diagram shapes or edges with no notation).
- **fail** — the source or the written file cannot be read, the import or export failed, no PNG was drawn, the written file has a dangling
  reference, or flow nodes appear that the source file does not have.

The tolerance is the same as the test `bpmn_miwg.rs`: a flow node is compared by its BPMN id; a connection's route is not compared, because
every connection is routed again and the import says so; extension and unknown content is kept as written and counted, not compared here;
the PNG is checked to be a PNG, not compared pixel by pixel. The table lists counts only: no reference file, shape id or element id is
copied into this repository. The stricter integration test `the_reference_files_are_drawn_and_written_back_without_losing_an_element`
(run when `.cache/miwg-bpmn` exists) treats a lost flow node as a failure and so still fails on the partial cases until they are fixed.

## Results (2026-12-21)

| Test | Verdict | Shapes | Connections | Flow nodes (file -> written) | Lost | Loss notes | Kept as written | Check findings | PNG bytes |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| A.1.0 | pass | 7 | 4 | 5 -> 5 | 0 | 0 | 0 | 0 | 6066 |
| A.2.0 | pass | 12 | 9 | 8 -> 8 | 0 | 0 | 0 | 3 | 12027 |
| A.2.1 | pass | 12 | 11 | 8 -> 8 | 0 | 0 | 3 | 2 | 15400 |
| A.3.0 | pass | 15 | 8 | 10 -> 10 | 0 | 0 | 0 | 0 | 21606 |
| A.4.0 | pass | 32 | 15 | 17 -> 17 | 0 | 0 | 0 | 0 | 31107 |
| A.4.1 | pass | 36 | 15 | 17 -> 17 | 0 | 0 | 2 | 0 | 29904 |
| B.1.0 | partial | 53 | 27 | 29 -> 29 | 0 | 3 | 0 | 4 | 68781 |
| B.2.0 | partial | 152 | 86 | 94 -> 94 | 0 | 2 | 0 | 8 | 224277 |
| C.1.0 | pass | 41 | 25 | 21 -> 21 | 0 | 0 | 5 | 0 | 54629 |
| C.1.1 | partial | 21 | 10 | 10 -> 10 | 0 | 3 | 5 | 0 | 28576 |
| C.10.0 | partial | 51 | 23 | 20 -> 4 | 16 | 24 | 13 | 0 | 8445 |
| C.2.0 | pass | 49 | 30 | 29 -> 29 | 0 | 0 | 0 | 8 | 70303 |
| C.3.0 | pass | 22 | 15 | 14 -> 14 | 0 | 0 | 4 | 6 | 36038 |
| C.4.0 | partial | 83 | 42 | 40 -> 23 | 17 | 13 | 7 | 2 | 93657 |
| C.5.0 | partial | 74 | 40 | 37 -> 31 | 6 | 27 | 3 | 10 | 125563 |
| C.6.0 | partial | 57 | 34 | 40 -> 40 | 0 | 4 | 5 | 8 | 95246 |
| C.7.0 | partial | 26 | 12 | 11 -> 11 | 0 | 7 | 5 | 2 | 39527 |
| C.8.0 | partial | 26 | 16 | 18 -> 18 | 0 | 11 | 14 | 0 | 63205 |
| C.8.1 | partial | 28 | 16 | 18 -> 18 | 0 | 11 | 14 | 0 | 65383 |
| C.9.0 | pass | 39 | 21 | 25 -> 25 | 0 | 0 | 3 | 4 | 67665 |
| C.9.1 | pass | 18 | 7 | 10 -> 10 | 0 | 0 | 3 | 0 | 22259 |
| C.9.2 | pass | 34 | 12 | 20 -> 20 | 0 | 0 | 3 | 6 | 42750 |

22 file(s): 12 pass, 10 partial, 0 fail.

What was not clean:

- B.1.0 (partial): 3 import note(s) of something not drawn (1 diagram shape(s), 2 diagram edge(s))
- B.2.0 (partial): 2 import note(s) of something not drawn (1 diagram shape(s), 1 diagram edge(s))
- C.1.1 (partial): 3 import note(s) of something not drawn (3 diagram edge(s))
- C.10.0 (partial): 16 flow node(s) not in the written file; 24 import note(s) of something not drawn (6 diagram shape(s), 16 diagram edge(s), 2 other)
- C.4.0 (partial): 17 flow node(s) not in the written file; 13 import note(s) of something not drawn (12 diagram edge(s), 1 other)
- C.5.0 (partial): 6 flow node(s) not in the written file; 27 import note(s) of something not drawn (25 diagram edge(s), 2 other)
- C.6.0 (partial): 4 import note(s) of something not drawn (2 diagram shape(s), 2 diagram edge(s))
- C.7.0 (partial): 7 import note(s) of something not drawn (2 diagram shape(s), 5 diagram edge(s))
- C.8.0 (partial): 11 import note(s) of something not drawn (5 diagram shape(s), 6 diagram edge(s))
- C.8.1 (partial): 11 import note(s) of something not drawn (5 diagram shape(s), 6 diagram edge(s))

## How to run

Put the reference `.bpmn` files in `.cache/miwg-bpmn` (or pass `--dir <path>`) and run from `rust/`:

    cargo run --offline --profile test -p xtask -- bpmn-miwg
    cargo run --offline --profile test -p xtask -- bpmn-miwg --write .cache/miwg-table.md

Use `--profile test` or `--release`: the default dev profile renders the PNGs unoptimised and takes several times longer.

The reference files are the BPMN MIWG test suite, CC BY 3.0, https://github.com/bpmn-miwg/bpmn-miwg-test-suite. No reference file or element
id is copied into this repository.
