#!/usr/bin/env bash
# The browser build as a .zip of static files (docs/36-packaging.md): the app (layoutcraft-app built for wasm32, docs/71-browser-host.md) as the page
# web-host/index.html, the loader and module wasm-bindgen makes of it, built from the public sources. Writes $LC_DIST/LayoutCraft-<version>-web.zip.
#   tools/packaging/web/package.sh              (LC_SKIP_WASM_BUILD=1 reuses the files already in web-host/)
# Needs the Rust target wasm32-unknown-unknown and the wasm-bindgen command line tool in the version of rust/Cargo.lock (tools/build-web-host.sh checks).
set -euo pipefail
# shellcheck source=tools/packaging/lib.sh
. "$(dirname "${BASH_SOURCE[0]}")/../lib.sh"

version="$(lc_version)"
base="LayoutCraft-$version-web"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

if [ "${LC_SKIP_WASM_BUILD:-}" != 1 ]; then
  # "public": exactly what the public repository builds (no private modules). CARGO_TOOLCHAIN empty: the toolchain of the runner, not the
  # maintainers' pinned one. The script also remaps the build paths out of the file.
  (cd "$LC_ROOT" && CARGO_TOOLCHAIN='' CARGO_BUILD_FLAGS='--locked' sh tools/build-web-host.sh public)
fi
wasm="$LC_ROOT/web-host/layoutcraft-app_bg.wasm"
loader="$LC_ROOT/web-host/layoutcraft-app.js"
[ -s "$wasm" ] || lc_die "$wasm is missing or empty"
[ -s "$loader" ] || lc_die "$loader is missing or empty"
[ "$(head -c 4 "$wasm" | od -An -c | tr -d ' ')" = '\0asm' ] || lc_die "$wasm is not a WebAssembly module"
# the file is published: it must not carry the builder's home folder (the build remaps those paths, docs/71)
if grep -aq -e "/home/" -e "/Users/" -e 'C:\\Users' "$wasm"; then
  lc_die "the module mentions a home folder: check the path remap of tools/build-web-host.sh"
fi

dir="$work/$base"
mkdir -p "$dir"
cp "$LC_ROOT/web-host/index.html" "$dir/index.html"
cp "$loader" "$dir/layoutcraft-app.js"
cp "$wasm" "$dir/layoutcraft-app_bg.wasm"
lc_stage_docs "$dir"
cat > "$dir/README-web.txt" << EOF
LayoutCraft $version (browser build)

Serve this folder with any static web server and open it in a current browser.
The page loads layoutcraft-app_bg.wasm, which browsers only do over http(s): opening the file from the disk (file://) does not work.
  for example:  python3 -m http.server 8080   then open http://localhost:8080/
Add ?open=<address of a .vsdx file on the same server> to open a drawing when the page starts.

THIRD-PARTY-NOTICES.txt lists the Rust libraries inside layoutcraft-app_bg.wasm with their licences. PROVENANCE.md states what the project's provenance rules allow and what this package does not contain. LICENSE-MIT and
LICENSE-APACHE: LayoutCraft is available under either licence.
EOF
lc_archive zip "$LC_DIST/$base.zip" "$dir"
ls -l "$LC_DIST/$base.zip"
