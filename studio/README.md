# E-Paper studio

Desktop application that prepares a picture for the Waveshare 7.3inch e-Paper (F).

The functional description is in [`FUNCTIONAL.md`](FUNCTIONAL.md). The colour model, its measurements and its history are in [`doc/eink-colour-model.md`](../doc/eink-colour-model.md). The studio answers two questions:

1. **Designed image.** See what a drawing such as [`screen_sw/assets/demo.png`](../screen_sw/assets/demo.png) will look like on the real panel, next to a photo of it if you have one.
2. **Photograph.** Find the dots that bring the panel closest to a picture, then write the PPM that can be sent to the screen.

The window groups those two jobs separately. Opening a file selects the workflow. Seven-colour artwork stays solid. Other pictures are fitted, toned and dithered.

The panel has seven inks: black, white, green, blue, red, yellow, orange. It reflects light, while the monitor emits it. The studio stores each ink as a reflectance, mixes dots as reflected light, and applies a light only to draw the preview. The exported **800 × 480 PPM** uses the driver colours, so [`screen_sw`](../screen_sw/README.md) can pack the image.

## Ink values

Dots are chosen with the L\*a\*b\* values of the panel datasheet. The "as photographed" view uses colours sampled from the panel photo, corrected for its uneven light. Both are in [`palettes/panel_feedback.json`](palettes/panel_feedback.json) and listed in [`FUNCTIONAL.md`](FUNCTIONAL.md).

To measure your own panel, write the calibration chart, display it, and photograph it in even light with the white balance locked:

```bash
cargo run --release -- chart calibration_800x480.ppm
```

## Build and run

On the PC:

```bash
cd studio
cargo run --release
```

Open a PNG, JPEG, BMP, PPM, WebP or GIF. Use the designed-image or photograph group, then **Export PPM for the panel**. The studio also writes a `.preview.png` next to the PPM, in the light chosen in the View group.

**Send to device** sends the same PPM to the [HTTP server of the board](../screen_sw/README.md#http-server). Set its address in the **Device** group, for example `http://192.168.0.50:8080/image`.

The device URL and the folder of the last opened picture are kept in `~/.config/epd-studio/settings.json`, or under `$XDG_CONFIG_HOME` if it is set.

Default photograph settings:

- Cover crop, resized in linear light
- Auto fit of shadow detail, gamma, contrast and saturation when the picture is opened
- Slight sharpen
- Stucki error diffusion in linear light, serpentine scan

## Web demonstration

The same window and the same picture code also run in a browser, as WebAssembly. Pictures stay in the browser.

```bash
./web/build.sh                          # writes site/ at the root of the project
python3 -m http.server -d ../site 8000  # then open http://localhost:8000
```

The script needs `wasm-bindgen`, in the version of `Cargo.lock`, and gives the command to install it. On GitHub, [`pages.yml`](../.github/workflows/pages.yml) builds and publishes the page at each change of the studio.

Differences with the desktop application:

- No **Send to device**: a page served over HTTPS may not call the board over plain HTTP. Export the PPM, then send it with `curl` or the desktop studio.
- Files are downloaded, and nothing is remembered between visits.
- There is one thread, so a photograph takes about 3 s.
- About 3 % of the dots can fall on a neighbouring pixel, because the mathematical functions round differently. On the picture checked, the score was the same.

## GUI test MCP

The studio embeds an MCP server for GUI tests: screenshot, activate named elements, and query status.

```bash
cargo build
./target/debug/epd-studio --mcp
```

Do not use plain `cargo run -- --mcp`; compile output on stdout breaks MCP. Cursor loads the server from [`.cursor/mcp.json`](../.cursor/mcp.json) after `cargo build` in `studio/`.

| Tool | Use |
| --- | --- |
| `gui_launch` | Start the studio if it is not running |
| `gui_status` | Running flag and UI snapshot, without opening the window |
| `gui_inspect` | Workflow, source, fit, tone, dither, light, closeness score, titles, status |
| `gui_elements` | Named controls and current values |
| `gui_activate` | Activate a named element, with a value when needed |
| `gui_view` | Screenshot of the studio window |
| `gui_open` | Load a picture by path |
| `gui_export` | Write the PPM by path |

The GUI debug socket is `$XDG_RUNTIME_DIR/epd-studio-gui.sock`, or `EPD_STUDIO_DEBUG_SOCK`.

## Command line

```bash
cargo run --release -- convert \
  --input picture.jpg \
  --ppm picture_800x480.ppm \
  --preview picture_800x480.preview.png \
  --auto-fit --view eye
```

`--mode auto` is the default. Use `--mode designed` or `--mode photograph` to force a workflow. `--view` accepts `photo`, `eye` or `beside-white`, and `--inks` accepts `datasheet` or `photo`.

## Show the PPM on the panel

The existing driver already accepts PPM:

```bash
adb push picture_800x480.ppm /root/epd-hat/image.ppm
adb shell '/root/epd-hat/epd-hat /root/epd-hat/image.ppm'
```

A full refresh takes about 35 s. Wait at least 180 s before the next refresh, and leave the panel asleep afterwards.
