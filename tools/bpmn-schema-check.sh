#!/bin/sh
# Writes the BPMN files our writer produces (the public fixtures, and the reference files in .cache/miwg-bpmn when present) and validates
# them against the schemas of the standard. The schemas are third-party files kept locally (examples/standards/bpmn/schema, docs/72-bpmn.md);
# without them there is nothing to check against. Needs a JDK (java 11 or later). Run from anywhere.
set -eu
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
XSD="${BPMN_XSD:-$ROOT/examples/standards/bpmn/schema/BPMN20.xsd}"
[ -f "$XSD" ] || { echo "The schema $XSD is not there (see docs/72-bpmn.md)."; exit 2; }
OUT="$(mktemp -d)"
trap 'rm -rf "$OUT"' EXIT
(cd "$ROOT/rust" && LAYOUTCRAFT_BPMN_DUMP="$OUT" cargo test --offline --release -p layoutcraft-bpmn --test roundtrip >/dev/null)
(cd "$ROOT/rust" && LAYOUTCRAFT_BPMN_DUMP="$OUT" cargo test --offline --release -p layoutcraft-engine --test bpmn_imports --test bpmn_data >/dev/null)
# the pages of the reference files written back by the engine (about two and a half minutes; only with the reference files)
if [ -d "$ROOT/.cache/miwg-bpmn" ]; then
  # a failing reference test must not stop the validation of what was written; it still fails this script
  (cd "$ROOT/rust" && LAYOUTCRAFT_BPMN_DUMP="$OUT" cargo test --offline --release --no-fail-fast -p layoutcraft-engine --test bpmn_miwg --test bpmn_pages >/dev/null) || failed=1
fi
java "$ROOT/tools/bpmn-schema-check/Validate.java" "$XSD" "$OUT"/*.bpmn
[ -z "${failed:-}" ] || { echo "The reference tests failed (see above)."; exit 1; }
