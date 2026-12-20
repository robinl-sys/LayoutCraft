#!/bin/sh
# Write the generated public large-drawing fixtures (our own writer, no third-party file) and time the everyday steps on them.
# usage: tools/bench-large-drawings.sh [fixture-dir] [sizes...]
# The fixture directory defaults to rust/target/large-fixtures; the files are build output, not committed (the generator is the source).
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
out=${1:-$root/rust/target/large-fixtures}
if [ $# -gt 0 ]; then shift; fi
cd "$root/rust"
if [ $# -gt 0 ]; then
  cargo run --release -p layoutcraft-engine --example large_drawing_bench -- --write "$out" "$@"
  cargo run --release -p layoutcraft-engine --example large_drawing_bench -- --runs 3 "$@"
else
  cargo run --release -p layoutcraft-engine --example large_drawing_bench -- --write "$out" 100 500 2000
  cargo run --release -p layoutcraft-engine --example large_drawing_bench -- --runs 3 100 500 2000
fi
