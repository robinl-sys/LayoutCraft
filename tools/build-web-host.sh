#!/bin/sh
# Build the app for the browser (docs/71-browser-host.md) into web-host/ next to web-host/index.html: layoutcraft-app for wasm32, then the
# loader and module that wasm-bindgen makes of it (web-host/layoutcraft-app.js and layoutcraft-app_bg.wasm; both are build output, not tracked).
# Needs the wasm32 target and the `wasm-bindgen` command line tool in the version the Cargo.lock names (the script checks):
#   cargo install wasm-bindgen-cli --locked --version "$(sh tools/wasm-bindgen-version.sh)"
# `build-web-host.sh public` builds what the public repository builds (no private modules); use it for anything that gets published.
# CARGO_TOOLCHAIN: the maintainers' Windows machine pins one (cargo +stable-x86_64-pc-windows-gnu); elsewhere set it empty. CARGO_BUILD_FLAGS:
# extra cargo options (the release workflow passes --locked). Then: cargo xtask serve, and open
#   http://127.0.0.1:8137/web-host/index.html?open=../fixtures/public/sources/public-connectors.vsdx
here="$(cd "$(dirname "$0")" && pwd)"
want="$(sh "$here/wasm-bindgen-version.sh")"
have="$(wasm-bindgen --version 2>/dev/null | awk '{print $2}')"
if [ "$have" != "$want" ]; then
  echo "wasm-bindgen $want is needed (found: ${have:-none}). Install it:  cargo install wasm-bindgen-cli --locked --version $want" >&2
  exit 1
fi
cd "$here/../rust" || exit 1
if [ "$1" = "public" ]; then export LAYOUTCRAFT_PUBLIC_BUILD=1; echo "PUBLIC build (no private modules)"; fi
TC="${CARGO_TOOLCHAIN-+stable-x86_64-pc-windows-gnu}"
# Keep the maintainer's build paths (home folder, user name) out of the wasm: rustc embeds source paths of dependencies in panic and debug strings.
# CARGO_ENCODED_RUSTFLAGS (separator 0x1f) so a path with spaces survives; cygpath gives the Windows spelling rustc sees under Git Bash.
winpath() { cygpath -w "$1" 2>/dev/null || printf '%s' "$1"; }
CARGO_DIR="$(winpath "${CARGO_HOME:-$HOME/.cargo}")"
REPO_DIR="$(winpath "$(cd .. && pwd)")"
US="$(printf '\037')"
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=${CARGO_DIR}=/cargo${US}--remap-path-prefix=${REPO_DIR}=/layoutcraft"
# shellcheck disable=SC2086 # TC and the flags are words on purpose
cargo $TC build -p layoutcraft-app --release --target wasm32-unknown-unknown ${CARGO_BUILD_FLAGS-} || exit 1
wasm-bindgen --target web --no-typescript --out-dir ../web-host target/wasm32-unknown-unknown/release/layoutcraft-app.wasm || exit 1
ls -l ../web-host/layoutcraft-app_bg.wasm | awk '{print "wasm size in bytes:", $5}'
