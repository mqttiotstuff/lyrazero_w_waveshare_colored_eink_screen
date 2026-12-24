#!/bin/sh
# Check that SPI0 and the HAT GPIO lines are available.

set -eu

HERE=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
# shellcheck disable=SC1091
. "$HERE/hat-pins.env"

status=0

echo "SPI device: $HAT_SPI_DEV"
if [ -e "$HAT_SPI_DEV" ]; then
	ls -l "$HAT_SPI_DEV"
else
	echo "missing $HAT_SPI_DEV"
	status=1
fi

echo
echo "SPI nodes:"
ls -l /dev/spidev* 2>/dev/null || echo "no /dev/spidev*"

echo
if command -v luckfox-config >/dev/null 2>&1; then
	echo "luckfox-config show:"
	luckfox-config show || true
else
	echo "luckfox-config not installed"
fi

echo
echo "HAT GPIO:"
for gpio in "$HAT_RST_GPIO" "$HAT_DC_GPIO" "$HAT_BUSY_GPIO"; do
	if [ -d "/sys/class/gpio/gpio$gpio" ]; then
		dir=$(cat "/sys/class/gpio/gpio$gpio/direction")
		val=$(cat "/sys/class/gpio/gpio$gpio/value")
		echo "  gpio$gpio direction=$dir value=$val"
	else
		echo "  gpio$gpio not exported"
	fi
done

echo
echo "Expected mapping:"
echo "  CLK  RM_IO$HAT_CLK_RM_IO   header pin $HAT_CLK_HEADER_PIN"
echo "  MOSI RM_IO$HAT_MOSI_RM_IO  header pin $HAT_MOSI_HEADER_PIN"
echo "  CS   RM_IO$HAT_CS_RM_IO    header pin $HAT_CS_HEADER_PIN"
echo "  RST  GPIO $HAT_RST_GPIO    header pin $HAT_RST_HEADER_PIN"
echo "  DC   GPIO $HAT_DC_GPIO     header pin $HAT_DC_HEADER_PIN"
echo "  BUSY GPIO $HAT_BUSY_GPIO   header pin $HAT_BUSY_HEADER_PIN"

exit "$status"
