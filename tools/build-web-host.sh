#!/bin/sh
# Build the desktop app for the browser (docs/71-browser-host.md, stage 1) into web-host/ next to web-host/index.html.
# Needs the wasm32 target and the `wasm-bindgen` command line tool in the version the Cargo.lock names:
#   cargo install wasm-bindgen-cli --version 0.2.129 --locked
# `build-web-host.sh public` builds what the public repository builds (no private modules). Then: cargo xtask serve, and open
#   http://127.0.0.1:8137/web-host/index.html?open=../fixtures/public/sources/public-connectors.vsdx
cd "$(dirname "$0")/../rust" || exit 1
if [ "$1" = "public" ]; then export LAYOUTCRAFT_PUBLIC_BUILD=1; echo "PUBLIC build (no private modules)"; fi
TC="${CARGO_TOOLCHAIN-+stable-x86_64-pc-windows-gnu}"
# keep build paths out of the wasm, as build-web-wasm.sh does
winpath() { cygpath -w "$1" 2>/dev/null || printf '%s' "$1"; }
CARGO_DIR="$(winpath "${CARGO_HOME:-$HOME/.cargo}")"
REPO_DIR="$(winpath "$(cd .. && pwd)")"
US="$(printf '')"
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=${CARGO_DIR}=/cargo${US}--remap-path-prefix=${REPO_DIR}=/layoutcraft"
# shellcheck disable=SC2086 # TC and the flags are words on purpose
cargo $TC build -p layoutcraft-app --release --target wasm32-unknown-unknown ${CARGO_BUILD_FLAGS-} || exit 1
wasm-bindgen --target web --no-typescript --out-dir ../web-host target/wasm32-unknown-unknown/release/layoutcraft-app.wasm || exit 1
ls -l ../web-host/layoutcraft-app_bg.wasm | awk '{print "wasm size in bytes:", $5}'
