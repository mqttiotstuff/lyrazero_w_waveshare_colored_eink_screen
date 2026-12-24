#!/bin/sh
# Copy the HAT device tree into a Luckfox Lyra SDK tree.
# Usage: ./apply-to-sdk.sh /path/to/Luckfox-Lyra-SDK

set -eu

if [ "$#" -ne 1 ]; then
	echo "usage: $0 /path/to/Luckfox-Lyra-SDK" >&2
	exit 1
fi

SDK=$1
HERE=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
BSP=$(CDPATH= cd -- "$HERE/.." && pwd)

DTS_DIR=""
for candidate in \
	"$SDK/kernel-6.1/arch/arm/boot/dts" \
	"$SDK/kernel/arch/arm/boot/dts"
do
	if [ -d "$candidate" ]; then
		DTS_DIR=$candidate
		break
	fi
done

if [ -z "$DTS_DIR" ]; then
	echo "cannot find kernel device tree directory in $SDK" >&2
	exit 1
fi

if [ ! -f "$DTS_DIR/rk3506b-luckfox-lyra-zero-w.dts" ]; then
	echo "missing $DTS_DIR/rk3506b-luckfox-lyra-zero-w.dts" >&2
	exit 1
fi

cp "$BSP/overlay/lyra-zero-w-epd-hat.dtsi" "$DTS_DIR/"

patch_board_dts() {
	src=$1
	if grep -q 'lyra-zero-w-epd-hat.dtsi' "$src"; then
		echo "$src already includes the HAT overlay"
		return
	fi
	cp -p "$src" "$src.bak"
	printf '\n#include "lyra-zero-w-epd-hat.dtsi"\n' >> "$src"
	echo "patched $src"
}

patch_board_dts "$DTS_DIR/rk3506b-luckfox-lyra-zero-w.dts"
if [ -f "$DTS_DIR/rk3506b-luckfox-lyra-zero-w-sd.dts" ]; then
	patch_board_dts "$DTS_DIR/rk3506b-luckfox-lyra-zero-w-sd.dts"
fi

echo
echo "Device tree files are in $DTS_DIR"
echo "Rebuild the kernel from the SDK root:"
echo "  ./build.sh kernel"
echo "Then flash boot.img, or rebuild the full image with ./build.sh"
