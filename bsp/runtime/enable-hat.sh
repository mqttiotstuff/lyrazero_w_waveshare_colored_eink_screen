#!/bin/sh
# Enable SPI0 and the GPIO lines used by the Waveshare e-Paper HAT.
# Run as root on the Lyra Zero W.

set -eu

HERE=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
CFG_SRC="$HERE/luckfox.cfg"
CFG_DST=/etc/luckfox.cfg

if [ "$(id -u)" -ne 0 ]; then
	echo "run as root" >&2
	exit 1
fi

if [ ! -f "$CFG_SRC" ]; then
	echo "missing $CFG_SRC" >&2
	exit 1
fi

if [ -f "$CFG_DST" ]; then
	cp -p "$CFG_DST" "$CFG_DST.bak"
	echo "saved $CFG_DST.bak"
fi

# Keep unrelated keys already present on the board, then apply the HAT SPI keys.
if [ -f "$CFG_DST" ]; then
	grep -v -E '^(SPI0_STATUS|SPI0_SPEED|SPI0_SCLK_RM_IO|SPI0_MOSI_RM_IO|SPI0_MISO_RM_IO|SPI0_CS_RM_IO)=' "$CFG_DST" > "$CFG_DST.tmp" || true
else
	: > "$CFG_DST.tmp"
fi
cat "$CFG_SRC" >> "$CFG_DST.tmp"
mv "$CFG_DST.tmp" "$CFG_DST"
echo "wrote $CFG_DST"

if command -v luckfox-config >/dev/null 2>&1; then
	# Editing /etc/luckfox.cfg is not enough: SPI must be enabled through the CLI.
	luckfox-config spi enable 0 --sclk 8 --mosi 6 --miso 7 --cs 10 --speed 4000000
else
	echo "luckfox-config not found: reboot so the boot scripts can load $CFG_DST" >&2
fi

# RST, DC and BUSY stay GPIO. Export them if sysfs is available.
export_gpio() {
	gpio=$1
	dir=$2
	if [ ! -d "/sys/class/gpio/gpio$gpio" ]; then
		echo "$gpio" > /sys/class/gpio/export 2>/dev/null || true
	fi
	if [ -d "/sys/class/gpio/gpio$gpio" ]; then
		echo "$dir" > "/sys/class/gpio/gpio$gpio/direction"
	fi
}

if [ -d /sys/class/gpio ]; then
	export_gpio 3 out
	export_gpio 11 out
	export_gpio 12 in
	echo 1 > /sys/class/gpio/gpio3/value 2>/dev/null || true
	echo "GPIO 3 RST output high, GPIO 11 DC output, GPIO 12 BUSY input"
fi

echo
"$HERE/check-hat.sh"
