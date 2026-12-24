# Lyra Zero W and Waveshare 7.3" e-Paper HAT (F)

This project connects a **Luckfox Lyra Zero W** to a **Waveshare 7.3inch e-Paper HAT (F)** and drives the colour panel from Linux.

**[Try the studio in your browser](https://mqttiotstuff.github.io/lyrazero_w_waveshare_colored_eink_screen/)**: drop a picture, and see how seven inks can show it.

[![The studio in a browser: a photograph and its seven-ink version](doc/images/web_demo.png)](https://mqttiotstuff.github.io/lyrazero_w_waveshare_colored_eink_screen/)

The HAT uses the same 40-pin positions as a Raspberry Pi. Power and ground sit on those positions on the Zero W. The signal pins do **not**: the RK3506B uses Rockchip Matrix IO (`RM_IO`), so SPI, reset, data/command and busy must be assigned in software. The Waveshare Raspberry Pi demo cannot run unchanged.

The pin tables below come from the Luckfox Lyra Zero W schematic and the Waveshare HAT (F) documents. They are listed in [`datasheets/`](datasheets/README.md). The first image is drawn by the Rust program in [`screen_sw/`](screen_sw/README.md).

## Hardware

| Item | Role |
| --- | --- |
| Luckfox Lyra Zero W | Linux board: image, Wi-Fi, SPI master |
| Waveshare 7.3inch e-Paper HAT (F) | Driver board for the panel |
| 7.3inch e-Paper (F) | 800 × 480, 7 colours |
| 2 × 20 pin header, 2.54 mm | Needed if the Zero W header pads are empty |
| 8-wire cable sold with the HAT | Alternative to stacking the HAT |
| USB-C cable and 5 V supply, 2 A recommended | Power, flashing, USB network |

### Lyra Zero W

| Item | Value |
| --- | --- |
| Processor | Rockchip RK3506B, 3 × Cortex-A7 at 1.2 GHz, 1 × Cortex-M0 |
| Memory | 512 MB DDR3L |
| Storage | 256 MB SPI NAND, plus a microSD slot |
| Wireless | 2.4 GHz Wi-Fi 6, Bluetooth 5.2 / BLE |
| Display | 2-lane MIPI DSI. This project uses the SPI HAT, not DSI |
| USB | USB-C **PWR & OTG** for power, flashing and ADB. USB-C HOST and a 4-pin USB HOST header |
| GPIO | 40-pin header, 28 `RM_IO` lines, 3.3 V logic |
| Size | 65 × 30 mm, Raspberry Pi Zero outline |
| System | Official Buildroot image |
| Login | `root` / `luckfox` |
| USB network | Board `192.168.123.100`, PC `192.168.123.99` |

The 40-pin header is often shipped as empty pads. Solder a header before stacking the HAT, or use the 8-wire cable. Pin 1 is at the microSD end of the header. Both USB-C ports sit on the long edge opposite the GPIO header.

Pins 2 and 4 are `P5V` / `VSYS`. Power the board through **PWR & OTG**. Use the 3.3 V pins for the HAT.

Default console UART is on pins 8 (`RM_IO22`) and 10 (`RM_IO23`). Leave those pins free.

The [Luckfox pinout page](https://wiki.luckfox.com/Luckfox-Lyra/Pinout/) has a drawing of the header.

## USB connection to the laptop

Plug the laptop into the USB-C port marked **PWR & OTG**. That port powers the board, flashes it, and gives ADB and USB networking. The second USB-C port is **HOST**: it is for USB devices, not for the laptop.

Both USB-C ports sit on the long edge opposite the 40-pin header, so they stay reachable when the HAT is stacked.

Use a USB cable that carries **data**. A charge-only cable can power the board and still hide ADB and the USB network.

| Item | Value |
| --- | --- |
| Board port | USB-C **PWR & OTG** |
| Cable | USB-C to USB-C, or USB-A to USB-C, with data lines |
| Buildroot login | `root` / `luckfox` |
| Board USB address | `192.168.123.100` |
| Laptop USB address | `192.168.123.99` |

1. Connect **PWR & OTG** to the laptop and wait for the board to boot. The user LED blinks once Linux is running.
2. On the laptop, check that the board is seen:

```bash
adb devices
```

3. Open a shell:

```bash
adb shell
```

4. For SSH or file copy, give the laptop USB network adapter the address `192.168.123.99`, then:

```bash
ping 192.168.123.100
ssh root@192.168.123.100
scp file root@192.168.123.100:/root/
```

On Windows the adapter is named **Remote NDIS**. Luckfox asks to turn the firewall off while setting that address. On Linux the adapter is often `usb0` or `enx…`.

If ADB does not list the board, try another data cable, then another USB port on the laptop.

To flash, hold **BOOT** while plugging **PWR & OTG**, then use RKDevTool. Details are in the [Luckfox preparation guide](https://wiki.luckfox.com/Luckfox-Lyra/Getting-Started/overview/). The Linux flash files and commands are in [`os/`](os/README.md).

A USB-to-TTL adapter can also log in on header pins 8 (TX), 10 (RX) and 6 (GND), at **1500000** baud, 8N1. Use a 3.3 V adapter. Leave those pins free while the HAT is in use, unless the serial cable is needed.

### Panel and HAT (F)

| Item | Value |
| --- | --- |
| Resolution | 800 × 480 |
| Colours | Black, white, green, blue, red, yellow, orange |
| Active area | 160.0 × 96.0 mm |
| Glass outline | 170.2 × 111.2 × 0.91 mm |
| HAT outline | 65.0 × 30.5 mm |
| Interface | SPI mode 0, 4-wire when **SPI Select** is **0** |
| Refresh | about 35 s, full refresh only |
| Current at 3.3 V | 43 mA typical, 60 mA maximum while refreshing; 174 mA peak at start |
| Temperature | 15 to 35 °C, best between 17 and 31 °C |

Colour codes, 4 bits per pixel, two pixels per byte, first pixel in the high half:

| Black | White | Green | Blue | Red | Yellow | Orange |
| --- | --- | --- | --- | --- | --- | --- |
| `0x0` | `0x1` | `0x2` | `0x3` | `0x4` | `0x5` | `0x6` |

One full image is 800 × 480 / 2 = **192 000 bytes**.

## Connection

Use **3.3 V** for supply and signals. Set the HAT **SPI Select** switch to **0** (4-line SPI).

The HAT follows the Raspberry Pi physical pins. On the Zero W those pins are:

| HAT | Header pin | Zero W | Linux GPIO | Role |
| --- | --- | --- | --- | --- |
| VCC | 1 | 3.3 V | | Supply |
| GND | 6 | GND | | Ground |
| DIN | 19 | `RM_IO6`, GPIO0_A6 | 6 | SPI MOSI |
| CLK | 23 | `RM_IO8`, GPIO0_B0 | 8 | SPI clock |
| CS | 24 | `RM_IO10`, GPIO0_B2 | 10 | Chip select, active low |
| DC | 22 | `RM_IO11`, GPIO0_B3 | 11 | Low = command, high = data |
| RST | 11 | `RM_IO3`, GPIO0_A3 | 3 | Reset, active low |
| BUSY | 18 | `RM_IO12`, GPIO0_B4 | 12 | Busy |

GPIO numbers follow `bank × 32 + group × 8 + X`, with A = 0, B = 1, C = 2, D = 3.

The 8-pin cable uses the same names: `VCC`, `GND`, `DIN`, `CLK`, `CS`, `DC`, `RST`, `BUSY`. Check `VCC` and `GND` before power-up.

Two ways to connect:

1. **Stack the HAT** on a soldered 40-pin header. Align pin 1 of both boards.
2. **Use the 8-wire cable** from the HAT to the pins in the table. This works even if the Zero W header is not soldered, with Dupont wires on the pads or on a temporary header.

Matrix IO can place SPI on these pins. That is why the physical positions can stay the same as on a Raspberry Pi, even though the GPIO names differ.

## Zero W 40-pin header

Power and ground match a Raspberry Pi. Signal names do not.

| Pin | Function | Pin | Function |
| --- | --- | --- | --- |
| 1 | 3.3 V | 2 | 5 V / VSYS |
| 3 | `RM_IO0`, GPIO0_A0 | 4 | 5 V / VSYS |
| 5 | `RM_IO1`, GPIO0_A1 | 6 | GND |
| 7 | `RM_IO2`, GPIO0_A2 | 8 | `RM_IO22`, GPIO0_C6, console TX |
| 9 | GND | 10 | `RM_IO23`, GPIO0_C7, console RX |
| 11 | `RM_IO3`, GPIO0_A3, **RST** | 12 | `RM_IO14`, GPIO0_B6 |
| 13 | `RM_IO4`, GPIO0_A4 | 14 | GND |
| 15 | `RM_IO5`, GPIO0_A5 | 16 | `RM_IO13`, GPIO0_B5 |
| 17 | 3.3 V | 18 | `RM_IO12`, GPIO0_B4, **BUSY** |
| 19 | `RM_IO6`, GPIO0_A6, **DIN** | 20 | GND |
| 21 | `RM_IO7`, GPIO0_A7 | 22 | `RM_IO11`, GPIO0_B3, **DC** |
| 23 | `RM_IO8`, GPIO0_B0, **CLK** | 24 | `RM_IO10`, GPIO0_B2, **CS** |
| 25 | GND | 26 | `RM_IO9`, GPIO0_B1 |
| 27 | `RM_IO24`, GPIO1_B1 | 28 | `RM_IO31`, GPIO1_D3 |
| 29 | `RM_IO25`, GPIO1_B2 | 30 | GND |
| 31 | `RM_IO26`, GPIO1_B3 | 32 | `RM_IO30`, GPIO1_D2 |
| 33 | `RM_IO27`, GPIO1_C2 | 34 | GND |
| 35 | `RM_IO16`, GPIO0_C0 | 36 | `RM_IO29`, GPIO1_D1 |
| 37 | `RM_IO28`, GPIO1_C3 | 38 | `RM_IO17`, GPIO0_C1 |
| 39 | GND | 40 | `RM_IO18`, GPIO0_C2 |

`RM_IO15`, `RM_IO19`, `RM_IO20` and `RM_IO21` are not brought out to this header.

## BSP

The board support files are in [`bsp/`](bsp/README.md). They enable SPI0 on the HAT pins and keep RST, DC and BUSY as GPIO.

On a running board, copy `bsp/runtime/` and run `./enable-hat.sh`. To rebuild the kernel, unpack the Luckfox SDK and run `bsp/sdk/apply-to-sdk.sh`.

## First bring-up

1. Flash the official Buildroot image and log in over USB. See [USB connection to the laptop](#usb-connection-to-the-laptop).
2. Connect the HAT with power off. Confirm 3.3 V on pin 1, GND on pin 6, SPI Select on **0**.
3. Power the board from **PWR & OTG**.
4. Enable SPI0 on the HAT pins with `luckfox-config`:

```text
luckfox-config
Advanced Options → SPI → SPI0 → Enable
SCLK  = 8     (pin 23, CLK)
MOSI  = 6     (pin 19, DIN)
MISO  = 7     (pin 21, unused by the HAT, needed if the tool asks for it)
CS    = 10    (pin 24, CS)
Speed = 4000000
```

The wiki example that maps SPI to `RM_IO24`…`RM_IO27` uses pins 27, 29, 31 and 33. Those pins do **not** reach the HAT.

5. Check the result:

```bash
luckfox-config show
ls /dev/spidev*
```

SPI should appear as `/dev/spidev0.0` when CS is driven by the controller.

6. Keep `RST`, `DC` and `BUSY` as GPIO on Linux numbers **3**, **11** and **12**.
7. Run a driver ported to these pins. Start with a clear to white, then a 7-colour test image.

## Software

The official Waveshare code is written for Raspberry Pi GPIO numbers (`RST` 17, `DC` 25, `CS` 8, `BUSY` 24) and for `gpiozero` / BCM. On the Zero W those numbers point at the wrong pins, and `gpiozero` is not the board library.

Pictures for the panel are prepared in [`studio/`](studio/README.md). The desktop application has two jobs, described in [`studio/FUNCTIONAL.md`](studio/FUNCTIONAL.md): preview how a designed image will look on the panel, and find the 800 × 480 PPM that brings the panel closest to another picture. GUI tests use the embedded MCP server `epd-studio --mcp`. The colour model, its measurements and its history are in [`doc/eink-colour-model.md`](doc/eink-colour-model.md).

The first driver is the Rust program in [`screen_sw/`](screen_sw/README.md). It uses:

- SPI mode 0 on `/dev/spidev0.0`, about 4 MHz, as in `epd7in3f`
- GPIO for `RST`, `DC` and `BUSY` on Linux numbers 3, 11 and 12
- The Waveshare init, image transfer and sleep sequence for the (F) panel
- Sleep after every refresh

It is cross-compiled with `cross` and the custom Docker image `lyra-zero-w-cross:local`.

The same program runs an HTTP server at boot, so the studio can send pictures over Wi-Fi. `screen_sw/scripts/wifi.sh` connects the board. See [`screen_sw/`](screen_sw/README.md#http-server). Luckfox uses the external antenna by default. GPIO 55 high selects the onboard antenna.

## Panel rules

- A full refresh takes about 35 s. The panel flickers during that refresh.
- Wait at least 180 s between refreshes, and refresh at least once every 24 h.
- Put the panel to sleep after each refresh. Leaving it powered damages it.
- After sleep, initialise the panel again before sending a new image.
- Work between 15 and 35 °C. Cold panels can show wrong colours.
- Clear the screen before long storage, and store the panel face up.
- Do not fold the flat cable towards the front of the glass, and do not fold it repeatedly.
- The glass is fragile. Do not press on it.

## Checks before the first picture

- Header soldered, or 8-wire cable seated on the right pins
- Pin 1 of the HAT on pin 1 of the Zero W if stacked
- SPI Select on **0**
- 3.3 V and GND measured on the HAT
- SPI0 assigned to `RM_IO8`, `RM_IO6`, `RM_IO10`
- Driver using GPIO 3, 11 and 12
- Panel put to sleep after the test

## Picture frame

The panel and the boards fit in a 13 × 18 cm picture frame, the **Inspire Milo** (200 × 150 mm outside, about 30 mm deep). **The frame is built and working** since 24 December 2026. The plan is in [`physical_support/`](physical_support/README.md), with drawings to scale.

**Before:** the projection made by Claude Opus from photos of the parts, before the build.

![Projection: the panel in the frame, made from photos of the parts](physical_support/images/mockup_front.jpg)

**After:** the real frame, built and working.

![The finished frame, showing a picture](physical_support/images/built_front.jpg)

It is the simplest version: it keeps the original MDF back of the frame and needs no 3D print.

![The back of the finished frame, with the boards and the USB-C cable](physical_support/images/built_back.jpg)

*Some fixings and hanging parts are still missing, but the frame works well.*

- Open the mat from 140 × 90 to **159 × 95 mm**, so that it shows the picture and hides the borders of the panel.
- Remove the leg and the hangers, and cut a 30 × 9 mm notch in the back for the orange cable.
- Tape the panel on the front with thin double-sided tape. No liquid glue and no hot glue.
- Fix the boards with **plastic screws glued on the MDF with Araldite** (epoxy). Nothing goes through the board towards the panel. The plan used two glued wood strips and short screws instead, which is also possible.
- The HAT connector sticks out by 6 to 7 mm. Pads of 8 mm on the corners of the frame make up for it.

| To make | File |
| --- | --- |
| Original back, steps | [`physical_support/`](physical_support/README.md#simplest-reuse-the-original-back) |
| Original back, template 1:1 on A4 | [`plan_reuse_back_A4.svg`](physical_support/images/plan_reuse_back_A4.svg) |
| Closed back, 3D printed or wooden, and desk cradle | [`eink_frame_drawings.pdf`](physical_support/cad/drawings/eink_frame_drawings.pdf), [3D model](physical_support/cad/eink_frame.scad) |

**See the 3D model in the browser**, nothing to install: [original back, exploded](https://ochafik.com/openscad2/#H4sIAAAAAAAC/3VPPU/EMAz9L2E9NdIxIDojZnaEIpO614ikCbbT0qv633F7YkCIzX5f9ltNAYLEpl0NeAkTvoAMpjUWw/jheuWwYQ+dORnOlTyq9HVV13+qSlGJQaRway3B3FyCDPW9MpLPo+Aojc/Jpk+RkIWl9r2NC8EVKbvZzTAhD0DofI6ZsHPHDfaEONoEYbRlWDh4iI5rKZnE6uU/n2xvJzMBHc2mgLM+xSGViA6/SswdquRkegSpdJRSvTIa95wpgZyfdsd0Mb/h+wOWuJtvsauJsOQq+5Q0V/lUo4Td2AXJZNoeIuNNj7oKVd18ZckpXH8QDTwaq/+uf+wezt5s2zcoRRgBoAEAAA==), [printed back, exploded](https://ochafik.com/openscad2/#H4sIAAAAAAAC/3VPPU/DQAz9L2atelIZEJkRMztCkbk4zYm7ONi+hDbqf8dNxYAQm/2+7LfChIJFoVkBo6WZXtAGaCBQGj/a3jnaa8QOdqBcJZJLX1d3/aeqkp0YzCZtQhBc9sdkQ32vShJ5NBptH7mE8mmW2NRq34d8EjyTcLu0C86kAwq1kTMLde12Q6MQjaFgGsM0nDRFzK3WaWKx4Jf/fHJ528GMsjWbEy3+FH1NmTtybgc9oVXZ2rjQGc95ZilohyeX6nyE3/D9Blu+mm95K2Q8cbXrVDzX+VKzpauxS8YCTY9Z6aYnX02qb7GqcUnnH8QDt6ruv+sfu4dDhMvlG1Bg/I6ZAQAA), or [all the views](physical_support/README.md#see-the-model-online). The first display takes up to a minute.

[![The parts of the frame, exploded](physical_support/images/simple_exploded.png)](https://ochafik.com/openscad2/#H4sIAAAAAAAC/3VPPU/EMAz9L2E9NdIxIDojZnaEIpO614ikCbbT0qv633F7YkCIzX5f9ltNAYLEpl0NeAkTvoAMpjUWw/jheuWwYQ+dORnOlTyq9HVV13+qSlGJQaRway3B3FyCDPW9MpLPo+Aojc/Jpk+RkIWl9r2NC8EVKbvZzTAhD0DofI6ZsHPHDfaEONoEYbRlWDh4iI5rKZnE6uU/n2xvJzMBHc2mgLM+xSGViA6/SswdquRkegSpdJRSvTIa95wpgZyfdsd0Mb/h+wOWuJtvsauJsOQq+5Q0V/lUo4Td2AXJZNoeIuNNj7oKVd18ZckpXH8QDTwaq/+uf+wezt5s2zcoRRgBoAEAAA==)

The depths were estimated from photos. Measure the frame before printing the closed back.

## Status

| Step | State |
| --- | --- |
| Hardware choice | Done: Zero W and HAT (F) |
| Pin mapping from the schematics | Done |
| Header soldered, HAT connected | Done |
| BSP and HAT pin configuration | Done, in [`bsp/`](bsp/README.md) |
| SPI enabled on the HAT pins | Done: `/dev/spidev0.0` |
| Driver ported and first image shown | Done, in [`screen_sw/`](screen_sw/README.md) |
| Desktop dithering studio | Done, in [`studio/`](studio/README.md) |
| HTTP server on the board, sending from the studio | Done, tested over USB |
| Wi-Fi | Done, with `screen_sw/scripts/wifi.sh` |
| Studio in a browser | Done, in [`studio/web/`](studio/README.md#web-demonstration) |
| Sleep after refresh confirmed | Done: the demo sends deep sleep after refresh |
| Picture frame | Done: built and working, plan in [`physical_support/`](physical_support/README.md) |

## References

The hardware documents are listed in [`datasheets/`](datasheets/README.md), with a script that downloads them.

- [Luckfox Lyra Zero W](https://www.luckfox.com/Luckfox-Lyra-Zero-W)
- [Luckfox Lyra Zero W wiki](https://wiki.luckfox.com/Luckfox-Lyra-Zero-W/)
- [Luckfox login over USB, ADB and SSH](https://wiki.luckfox.com/Luckfox-Lyra/Login)
- [Luckfox preparation and USB flashing](https://wiki.luckfox.com/Luckfox-Lyra/Getting-Started/overview/)
- [Luckfox pinout](https://wiki.luckfox.com/Luckfox-Lyra/Pinout/)
- [luckfox-config, including SPI](https://wiki.luckfox.com/Luckfox-Lyra/luckfox-config/)
- [Lyra Zero W schematic, PDF](https://github.com/LuckfoxTECH/Luckfox-Lyra-docs/raw/main/Hardware/Schematic/Luckfox-Lyra-Zero-W.pdf)
- [Luckfox Lyra documents](https://github.com/LuckfoxTECH/Luckfox-Lyra-docs)
- [Zero W Wi-Fi and Bluetooth](https://wiki.luckfox.com/Luckfox-Lyra/Luckfox-Lyra-Zero-W/WIFI-BT/)
- [7.3inch e-Paper HAT (F) manual](https://www.waveshare.com/wiki/7.3inch_e-Paper_HAT_(F)_Manual)
- [7.3inch e-Paper HAT (F) product page](https://www.waveshare.com/7.3inch-e-paper-hat-f.htm)
- [HAT (F) schematic, PDF](https://files.waveshare.com/upload/0/0c/7.3inch_e-Paper_HAT.pdf)
- [Panel (F) datasheet, PDF](https://files.waveshare.com/upload/d/db/7.3inch_e-Paper_%28F%29_Specification.pdf)
- [Panel (F) application note, PDF](https://files.waveshare.com/upload/8/86/7.3inch_e-Paper_%28F%29_Application_Note_Reference.pdf)
- [Waveshare e-Paper demo code, `epd7in3f`](https://github.com/waveshareteam/e-Paper)

## Licence

The project is under the [MIT licence](LICENSE), with these exceptions:

- `bsp/vendor/` and `bsp/overlay/` hold device trees from Rockchip, Luckfox and Armbian, or derived from them. They are under GPL-2.0+ or MIT, as written in each file. `bsp/kernel/` holds the Luckfox kernel configuration, under the licence of the Linux kernel, GPL-2.0.
- The photographs in `doc/images/compare_*.png`, `doc/images/web_demo.png` and `studio/web/samples/` are under CC BY-SA 4.0. Their authors are listed in [`doc/images/CREDITS.md`](doc/images/CREDITS.md) and [`studio/web/samples/CREDITS.md`](studio/web/samples/CREDITS.md).
