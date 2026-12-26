#!/bin/sh
# Builds BelViz for web pages into web/pkg. Needs the wasm32-unknown-unknown target, wasm-bindgen-cli of the version in
# Cargo.lock and, for a smaller file, wasm-opt (binaryen).
set -eu
cd "$(dirname "$0")/.."
target="${CARGO_TARGET_DIR:-$PWD/target}"
cargo build --release --locked -p belviz-web --target wasm32-unknown-unknown
"${WASM_BINDGEN:-wasm-bindgen}" --target web --no-typescript --out-dir web/pkg \
	"$target/wasm32-unknown-unknown/release/belviz_web.wasm"
if command -v "${WASM_OPT:-wasm-opt}" >/dev/null; then
	# Only what every browser with WebGPU has.
	"${WASM_OPT:-wasm-opt}" -O2 --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
		--enable-mutable-globals --enable-reference-types --enable-multivalue \
		web/pkg/belviz_web_bg.wasm -o web/pkg/small.wasm
	mv web/pkg/small.wasm web/pkg/belviz_web_bg.wasm
fi
cp web/belviz.js web/pkg/
rm -rf web/pkg/scenes web/pkg/party
cp -R presets/scenes presets/party web/pkg/
ls -l web/pkg
