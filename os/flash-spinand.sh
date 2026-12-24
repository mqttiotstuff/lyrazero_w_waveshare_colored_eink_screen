#!/bin/sh
# Flash the official Buildroot image to the Lyra Zero W SPI NAND.
# Run as root, with the board in Loader mode:
#   sudo ./flash-spinand.sh

set -eu

HERE=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
TOOL="$HERE/tools/upgrade_tool"
IMG="$HERE/Luckfox_Lyra_Zero_W_Flash_261020/update.img"

if [ "$(id -u)" -ne 0 ]; then
	echo "run as root: sudo $0" >&2
	exit 1
fi

if [ ! -x "$TOOL" ]; then
	echo "missing $TOOL" >&2
	exit 1
fi

if [ ! -f "$IMG" ]; then
	echo "missing $IMG" >&2
	exit 1
fi

echo "Rockchip devices:"
"$TOOL" ld

echo "Flashing $IMG"
"$TOOL" uf "$IMG"

echo "Flash finished. The board should reboot into Buildroot."
echo "Login: root / luckfox"
