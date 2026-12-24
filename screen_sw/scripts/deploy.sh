#!/bin/sh
# Install the e-paper HTTP server on the board over ADB and start it.
# With --demo, also show the demo picture on the panel.
set -eu
HERE=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
ROOT=$(CDPATH= cd -- "$HERE/.." && pwd)
BIN="$ROOT/target/armv7-unknown-linux-gnueabihf/release/epd-hat"
IMG="$ROOT/assets/demo.png"
SERVICE=/etc/init.d/S99zepdhat
ADB=${ADB:-adb}

if [ ! -x "$BIN" ]; then
	echo "missing $BIN, run scripts/build.sh first" >&2
	exit 1
fi

$ADB wait-for-device
# A running program cannot be overwritten.
$ADB shell "mkdir -p /root/epd-hat; if [ -x $SERVICE ]; then $SERVICE stop; sleep 1; fi"
$ADB push "$BIN" /root/epd-hat/epd-hat
$ADB push "$IMG" /root/epd-hat/demo.png
$ADB push "$ROOT/service/S99zepdhat" "$SERVICE"
$ADB shell "chmod 755 /root/epd-hat/epd-hat $SERVICE && sync && $SERVICE start"

if [ "${1:-}" = "--demo" ]; then
	echo "showing the demo, refresh takes about 35 s"
	$ADB shell 'sleep 1; wget -q -O - -T 180 --post-file=/root/epd-hat/demo.png http://127.0.0.1:8080/image'
fi

ADDRESS=$($ADB shell "ip -4 -o addr show wlan0 | awk '{print \$4}' | cut -d/ -f1" | tr -d '\r')
if [ -n "$ADDRESS" ]; then
	echo "device URL for the studio: http://$ADDRESS:8080/image"
else
	echo "the board is not on Wi-Fi yet, run scripts/wifi.sh"
fi
