#!/bin/sh
# Download the hardware documents from their manufacturers.
# They are not stored in git, because they belong to Luckfox, Rockchip and Waveshare.
set -eu
HERE=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
LUCKFOX=https://github.com/LuckfoxTECH/Luckfox-Lyra-docs/raw/main
WAVESHARE=https://files.waveshare.com/upload
mkdir -p "$HERE/linux" "$HERE/epaper"

get() {
	echo "$2"
	curl -fsSL -A Mozilla/5.0 -o "$HERE/$2" "$1"
}

get "$LUCKFOX/Hardware/Schematic/Luckfox-Lyra-Zero-W.pdf" linux/Lyra-Zero-W_schematic.pdf
get "$LUCKFOX/Docs/datasheets/Rockchip-RK3506B-Datasheet.pdf" linux/RK3506B_datasheet.pdf
get "$WAVESHARE/d/db/7.3inch_e-Paper_%28F%29_Specification.pdf" epaper/panel_7in3_F_datasheet.pdf
get "$WAVESHARE/8/86/7.3inch_e-Paper_%28F%29_Application_Note_Reference.pdf" epaper/panel_7in3_F_application_note.pdf
get "$WAVESHARE/0/0c/7.3inch_e-Paper_HAT.pdf" epaper/hat_F_schematic.pdf
