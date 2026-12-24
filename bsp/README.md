# Lyra Zero W BSP for the Waveshare e-Paper HAT

Board support files that put SPI0 and the HAT control lines on the 40-pin header.

The official Luckfox SDK is **not** stored here. It is a multi-gigabyte archive on the [Luckfox download page](https://wiki.luckfox.com/Luckfox-Lyra/Download/). This folder keeps the Zero W board files, the HAT pinmux, and the runtime configuration.

The kernel already has `CONFIG_SPI=y`, `CONFIG_SPI_ROCKCHIP=y` and `CONFIG_SPI_SPIDEV=y` in `rk3506_luckfox_defconfig`. SPI0 is disabled in the default device tree, and its default pins are not the header pins used by the HAT.

## Header functions

| HAT | Header pin | `RM_IO` | Linux GPIO | Function |
| --- | --- | --- | --- | --- |
| VCC | 1 | | | 3.3 V |
| GND | 6 | | | Ground |
| DIN | 19 | 6 | 6 | SPI0 MOSI |
| CLK | 23 | 8 | 8 | SPI0 clock |
| CS | 24 | 10 | 10 | SPI0 CS0 |
| DC | 22 | 11 | 11 | GPIO, low = command |
| RST | 11 | 3 | 3 | GPIO, active low |
| BUSY | 18 | 12 | 12 | GPIO |

MISO is mapped to `RM_IO7` (pin 21). The HAT does not use it.

Leave pins 8 and 10 free: they are the Linux console.

## Layout

```text
vendor/     official Zero W device trees and the shared Lyra Ultra dtsi
kernel/     official Luckfox kernel defconfig
overlay/    HAT device tree and the Armbian SPI0 overlay used as reference
runtime/    files to copy onto a running Buildroot board
sdk/        script that patches an unpacked Luckfox SDK
```

## On a running board

Copy `runtime/` to the board, then:

```bash
chmod +x enable-hat.sh check-hat.sh
./enable-hat.sh
```

`enable-hat.sh` writes the SPI keys into `/etc/luckfox.cfg`, enables SPI0 with `luckfox-config spi enable`, and exports GPIO 3, 11 and 12. Editing `/etc/luckfox.cfg` and running `luckfox-config load` does not enable SPI on this image. Then:

```bash
ls /dev/spidev0.0
./check-hat.sh
```

The same SPI mapping can be set by hand in `luckfox-config`: Advanced Options → SPI → SPI0, with SCLK 8, MOSI 6, MISO 7, CS 10, speed 4000000.

Set the HAT **SPI Select** switch to **0**.

## In the Luckfox SDK

Unpack the SDK, then:

```bash
./sdk/apply-to-sdk.sh /path/to/Luckfox-Lyra-SDK
```

The script copies the overlay into the kernel device tree directory and appends

```dts
#include "lyra-zero-w-epd-hat.dtsi"
```

to the Zero W board DTS files. Rebuild with `./build.sh kernel` and flash `boot.img`.

The overlay enables SPI0 as `spidev` at 4 MHz and holds RST, DC and BUSY as GPIO.

## Sources

- Official Zero W DTS: Luckfox kernel 6.1, files `rk3506b-luckfox-lyra-zero-w.dts` and `rk3506b-luckfox-lyra-zero-w-sd.dts`
- SPI pin labels: `rk3506-pinctrl-rmio.dtsi` in the same kernel, for example `rm_io6_spi0_mosi`
- Armbian overlay `rockchip-luckfox-lyra-zero-w-spi0-1cs-spidev.dts`: same MOSI/MISO/CLK/CS mapping, tested as Raspberry Pi `spi0-1cs` compatible
- Runtime keys: `/etc/luckfox.cfg` as used by `luckfox-config`

SPI0 was enabled on the board with `luckfox-config spi enable 0 --sclk 8 --mosi 6 --miso 7 --cs 10 --speed 4000000`, which created `/dev/spidev0.0`.
