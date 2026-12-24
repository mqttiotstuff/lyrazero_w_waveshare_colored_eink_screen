# Datasheets

Documents used by this project. They belong to their manufacturers, so git does not store them. `./fetch.sh` downloads the PDF files into `linux/` and `epaper/`. The versions used are those of 2026-12-24. The wiring and dimensions used in the design are in the [project README](../README.md).

| Component | Role |
| --- | --- |
| Luckfox Lyra Zero W | Linux board |
| Rockchip RK3506B | Processor of the Zero W |
| Waveshare 7.3inch e-Paper HAT (F) | Driver board |
| Waveshare 7.3inch e-Paper (F) | 800 × 480, 7-colour panel |

## Linux board: `linux/`

| File | Content | Source |
| --- | --- | --- |
| `Lyra-Zero-W_schematic.pdf` | Schematic: 40-pin header, USB, DSI, Wi-Fi, microSD | [Luckfox GitHub](https://github.com/LuckfoxTECH/Luckfox-Lyra-docs/raw/main/Hardware/Schematic/Luckfox-Lyra-Zero-W.pdf) |
| Pinout drawing | 40-pin header, `RM_IO` names and GPIO numbers | [Luckfox wiki](https://wiki.luckfox.com/Luckfox-Lyra/Pinout/) |
| `RK3506B_datasheet.pdf` | Processor datasheet, revision 1.0. `RM_IO` functions are listed in this document | [Luckfox GitHub](https://github.com/LuckfoxTECH/Luckfox-Lyra-docs/raw/main/Docs/datasheets/Rockchip-RK3506B-Datasheet.pdf) |

The pinout drawing uses the same physical numbering as a Raspberry Pi: pin 1 is at the top left, next to the microSD slot. Power and ground match a Pi. Signal names do not.

## Display: `epaper/`

| File | Content | Source |
| --- | --- | --- |
| `panel_7in3_F_datasheet.pdf` | Panel specification, V1.0. Mechanical drawing on PDF page 5 | [Waveshare](https://files.waveshare.com/upload/d/db/7.3inch_e-Paper_%28F%29_Specification.pdf) |
| `panel_7in3_F_application_note.pdf` | Start sequence, pins and commands | [Waveshare](https://files.waveshare.com/upload/8/86/7.3inch_e-Paper_%28F%29_Application_Note_Reference.pdf) |
| Panel drawing | Panel outline and active area | [product page](https://www.waveshare.com/7.3inch-e-paper-hat-f.htm) |
| `hat_F_schematic.pdf` | Schematic of the HAT (F) | [Waveshare](https://files.waveshare.com/upload/0/0c/7.3inch_e-Paper_HAT.pdf) |
| HAT drawing | HAT and adapter board dimensions | [product page](https://www.waveshare.com/7.3inch-e-paper-hat-f.htm) |

| Item | Value |
| --- | --- |
| Refresh | about 35 s |
| Current at 3.3 V while refreshing | 43 mA typical, 60 mA maximum |
| Current peak at start | 123 mA typical, 174 mA maximum |
| Temperature in use | 15 to 35 °C, best between 17 and 31 °C |
| SPI | mode 0, 4-line when SPI Select is 0 |

Colour codes of the (F) panel, 4 bits per pixel, two pixels per byte, first pixel in the high half:

| Black | White | Green | Blue | Red | Yellow | Orange |
| --- | --- | --- | --- | --- | --- | --- |
| `0x0` | `0x1` | `0x2` | `0x3` | `0x4` | `0x5` | `0x6` |

These codes come from the Waveshare driver [`epd7in3f`](https://github.com/waveshareteam/e-Paper/blob/master/RaspberryPi_JetsonNano/python/lib/waveshare_epd/epd7in3f.py).
