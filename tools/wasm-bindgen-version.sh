#!/bin/sh
# Prints the version of the `wasm-bindgen` library that rust/Cargo.lock pins. The `wasm-bindgen` command line tool that builds the browser
# app (tools/build-web-host.sh) must be the same version, or it refuses the module. CI installs the tool with this number:
#   cargo install wasm-bindgen-cli --locked --version "$(sh tools/wasm-bindgen-version.sh)"
sed -n '/^name = "wasm-bindgen"$/{n;s/^version = "\(.*\)"$/\1/p;q}' "$(dirname "$0")/../rust/Cargo.lock"
