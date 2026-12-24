#!/bin/sh
# Connect the board to a Wi-Fi network. The board must be on the USB cable.
# The board has 2.4 GHz only. The password is stored on the board, readable by root.
set -eu
ADB=${ADB:-adb}

$ADB get-state >/dev/null

printf 'Network name (2.4 GHz): '
IFS= read -r SSID
printf 'Password (not shown): '
if [ -t 0 ]; then
	trap 'stty echo' EXIT
	trap 'exit 1' INT TERM
	stty -echo
fi
IFS= read -r PASSWORD
if [ -t 0 ]; then
	stty echo
	trap - EXIT INT TERM
fi
echo

if [ -z "$SSID" ]; then
	echo "the network name is empty" >&2
	exit 1
fi
if [ "${#PASSWORD}" -lt 8 ] || [ "${#PASSWORD}" -gt 63 ]; then
	echo "a WPA password has 8 to 63 characters" >&2
	exit 1
fi

# The password goes through a pipe, so it never shows in a process list.
printf 'ctrl_interface=/var/run/wpa_supplicant\nap_scan=1\nupdate_config=1\n\nnetwork={\n\tssid="%s"\n\tscan_ssid=1\n\tpsk="%s"\n\tkey_mgmt=WPA-PSK\n}\n' \
	"$SSID" "$PASSWORD" |
	$ADB shell 'umask 077; cat > /etc/wpa_supplicant.conf.new && mv /etc/wpa_supplicant.conf.new /etc/wpa_supplicant.conf && sync'
unset PASSWORD

$ADB shell 'wpa_cli -i wlan0 reconfigure >/dev/null 2>&1 || ifup wlan0'

echo "connecting to $SSID"
tries=0
while [ "$tries" -lt 20 ]; do
	sleep 2
	tries=$((tries + 1))
	STATE=$($ADB shell 'wpa_cli -i wlan0 status' | tr -d '\r' | sed -n 's/^wpa_state=//p')
	ADDRESS=$($ADB shell "ip -4 -o addr show wlan0 | awk '{print \$4}' | cut -d/ -f1" | tr -d '\r')
	if [ "$STATE" = COMPLETED ] && [ -n "$ADDRESS" ]; then
		echo "connected, address $ADDRESS"
		echo "device URL for the studio: http://$ADDRESS:8080/image"
		exit 0
	fi
done

echo "not connected after 40 s, Wi-Fi state: ${STATE:-unknown}" >&2
echo "check the name and the password, and that the network is on 2.4 GHz with WPA2" >&2
exit 1
