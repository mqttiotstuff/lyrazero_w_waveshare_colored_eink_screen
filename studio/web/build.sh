#!/bin/sh
# Build the web demonstration of the studio into site/, at the root of the project.
# To try it: python3 -m http.server -d site 8000
set -eu
HERE=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
STUDIO=$(CDPATH= cd -- "$HERE/.." && pwd)
SITE="$STUDIO/../site"
cd "$STUDIO"

# The tool must have exactly the version of the library.
WANTED=$(sed -n '/^name = "wasm-bindgen"$/{n;s/version = "\(.*\)"/\1/p;}' Cargo.lock)
FOUND=$(wasm-bindgen --version 2>/dev/null | cut -d' ' -f2 || true)
if [ "$FOUND" != "$WANTED" ]; then
	echo "wasm-bindgen $WANTED is needed, found: ${FOUND:-none}" >&2
	echo "run: cargo install wasm-bindgen-cli --version $WANTED --locked" >&2
	exit 1
fi

rustup target add wasm32-unknown-unknown
cargo build --release --locked --target wasm32-unknown-unknown

rm -rf "$SITE"
mkdir -p "$SITE"
wasm-bindgen --target web --no-typescript --remove-name-section \
	--out-dir "$SITE" target/wasm32-unknown-unknown/release/epd-studio.wasm
cp "$HERE/index.html" "$SITE/"
ls -l "$SITE"
