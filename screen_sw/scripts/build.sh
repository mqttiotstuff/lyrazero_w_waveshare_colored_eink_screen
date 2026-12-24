#!/bin/sh
# Cross-compile the e-paper demo for the Lyra Zero W.
set -eu
HERE=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
ROOT=$(CDPATH= cd -- "$HERE/.." && pwd)
cd "$ROOT"

if ! docker image inspect lyra-zero-w-cross:local >/dev/null 2>&1; then
	"$HERE/build-image.sh"
fi

if ! command -v cross >/dev/null 2>&1; then
	echo "cross is not installed. Run: cargo install cross --locked" >&2
	exit 1
fi

rustup target add armv7-unknown-linux-gnueabihf
cross build --release --target armv7-unknown-linux-gnueabihf
echo "binary: $ROOT/target/armv7-unknown-linux-gnueabihf/release/epd-hat"
file "$ROOT/target/armv7-unknown-linux-gnueabihf/release/epd-hat"
