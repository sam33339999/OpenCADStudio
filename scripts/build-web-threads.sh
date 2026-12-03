#!/bin/sh
# Build the web bundle with wasm threads (rayon worker pool) into
# dist-threads/app. Needs: rustup toolchain install nightly --component
# rust-src --target wasm32-unknown-unknown, plus trunk and wasm-bindgen-cli.
#
# The result only runs multi-threaded on a cross-origin isolated page; serve
# it with scripts/serve-web-threads.py (GitHub Pages cannot send the headers).
set -eu
cd "$(dirname "$0")/.."
. scripts/web-threads-env.sh
# The worker hook runs `wasm-bindgen` from PATH, which must match the locked
# crate version exactly; prefer the copy Trunk downloaded for this version.
bindgen_version=$(sed -n '/name = "wasm-bindgen"/{n;s/version = "\(.*\)"/\1/p;q;}' Cargo.lock)
trunk_bindgen="${XDG_CACHE_HOME:-$HOME/.cache}/trunk/wasm-bindgen-$bindgen_version"
if [ -x "$trunk_bindgen/wasm-bindgen" ]; then
  PATH="$trunk_bindgen:$PATH"
  export PATH
fi
exec trunk build --locked --release --public-url /app/ --dist dist-threads/app --html-output index.html web-app.html "$@"
