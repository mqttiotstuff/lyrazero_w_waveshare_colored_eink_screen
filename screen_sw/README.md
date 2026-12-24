# Screen software

Rust program that draws an image on the Waveshare 7.3inch e-Paper HAT (F) from a Luckfox Lyra Zero W. It shows one file, or runs an HTTP server that receives pictures.

The binary is cross-compiled with [`cross`](https://github.com/cross-rs/cross) and a custom Docker image for `armv7-unknown-linux-gnueabihf`.

## Pins used by the program

| Signal | Device |
| --- | --- |
| SPI | `/dev/spidev0.0`, mode 0, 4 MHz |
| RST | GPIO 3 |
| DC | GPIO 11 |
| BUSY | GPIO 12 |

Enable SPI0 on the board before running:

```bash
luckfox-config spi enable 0 --sclk 8 --mosi 6 --miso 7 --cs 10 --speed 4000000
```

Set the HAT **SPI Select** switch to **0**.

## Build

On the PC:

```bash
cargo install cross --locked
./scripts/build-image.sh
./scripts/build.sh
```

`scripts/build-image.sh` builds `lyra-zero-w-cross:local` from [`docker/Dockerfile`](docker/Dockerfile). `Cross.toml` tells `cross` to use that image.

The release binary is:

```text
target/armv7-unknown-linux-gnueabihf/release/epd-hat
```

## Install on the board

With the board on the USB cable:

```bash
./scripts/deploy.sh          # install and start the HTTP server
./scripts/deploy.sh --demo   # the same, then show the demo picture
./scripts/wifi.sh            # connect the board to Wi-Fi
```

If `adb` is not in the `PATH`, give its place: `ADB=~/Android/sdk/platform-tools/adb ./scripts/deploy.sh`.

`deploy.sh` copies the program to `/root/epd-hat/` and the service to `/etc/init.d/S99zepdhat`, so the server starts at each boot. The service also enables SPI0 if it is missing. Its log is `/var/log/epd-hat.log`, kept in memory.

`wifi.sh` asks for the network name and the password, writes `/etc/wpa_supplicant.conf` on the board, then prints the device URL. The board only has 2.4 GHz. The router chooses the address, so reserve one there if the URL must not change.

## HTTP server

`epd-hat serve [0.0.0.0:8080]` receives pictures from the network.

```bash
curl --data-binary @picture_800x480.ppm http://<board>:8080/image
curl http://<board>:8080/
```

`POST /image` takes the picture as the request body and answers once the panel has been refreshed, after about 35 s. `GET /` answers `ready`, `refreshing` or `resting, ready in N s`.

| Status | Meaning |
| --- | --- |
| 200 | The picture is on the panel |
| 400 | The body is not a readable picture |
| 409 | The panel is already refreshing |
| 413 | The picture is larger than 16 MB |
| 429 | Less than 180 s since the last refresh. `Retry-After` gives the seconds left |
| 500 | The panel failed. The answer gives the reason |

The server has no password: anyone on the network can change the picture. The stock image also accepts SSH with `root` / `luckfox`, and ADB on port 5555, over Wi-Fi.

## Show one picture without the server

```bash
adb push assets/demo.png /root/epd-hat/demo.png
adb shell '/etc/init.d/S99zepdhat stop; /root/epd-hat/epd-hat /root/epd-hat/demo.png; /etc/init.d/S99zepdhat start'
```

Stop the server first, because both would drive the panel. Without an argument the program looks for `assets/demo.png`. The panel sleeps after each refresh, even a failed one.

Any PNG, JPEG, BMP or PPM is accepted. Images that are not 800 × 480 are resized.
