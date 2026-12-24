# Operating system for the Lyra Zero W

Official Buildroot image for the onboard SPI NAND, downloaded from the Luckfox Google Drive on 2026-12-24.

Git stores only the script and the USB rule. Get the firmware and the flash tool from the [Luckfox download page](https://wiki.luckfox.com/Luckfox-Lyra/Download/), then put them here with the names below.

| File | Role |
| --- | --- |
| `Luckfox_Lyra_Zero_W_Flash_261020.zip` | Official package, dated 2026-10-20 |
| `Luckfox_Lyra_Zero_W_Flash_261020/update.img` | Firmware written to the board |
| `tools/upgrade_tool` | Rockchip Linux flash tool v2.17 |
| `flash-spinand.sh` | Flash `update.img` to SPI NAND |
| `88-rockusb.rules` | USB permission rule for Rockchip download mode |

SHA-256 of the zip:

```text
a21826851b672ae26ed06e8b6fb20f7c922e8e582a3af4f452b1a6a661d61de3
```

Use the **Flash** package for SPI NAND. The **MicroSD** package is a different image.

## Flash from this laptop

1. Plug the board into the laptop with the USB-C port marked **PWR & OTG**.
2. Put the board in Loader mode:
   - if Linux is running: `adb reboot loader`
   - or hold **BOOT**, press **RESET**, release **RESET**, then release **BOOT**
3. Check that the laptop sees the download gadget:

```bash
lsusb -d 2207:350f
```

4. Flash as root. The USB download device is owned by root, so a normal user cannot write it:

```bash
cd os
sudo ./flash-spinand.sh
```

5. Wait for `Upgrade firmware ok.` The board reboots. The user LED blinks. Login is `root` / `luckfox`.

The microSD slot must be empty when flashing SPI NAND, unless you intend to boot from the card.

## If the board is not detected

- Use a data cable, not a charge-only cable.
- Use **PWR & OTG**, not the HOST port.
- Hold **BOOT** while plugging the cable.
- If Loader mode never appears, use Maskrom recovery from the [Luckfox preparation guide](https://wiki.luckfox.com/Luckfox-Lyra/Getting-Started/overview/).
